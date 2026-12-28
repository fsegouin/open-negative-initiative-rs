//! A photo's file read otherwise, by the Roll tab's camera matrix or source encoding: bare film gives another light there,
//! so the change shows at once and that light is read behind it, joining its step.

use super::*;
use crate::app::prepare::base_radius;
use oni_measure::scratch::base;
use oni_settings::PipelineSettings;
use std::collections::HashMap;

/// By photo, the read under way: its number, the later of two standing, and the settings its film's light was last known on.
#[derive(Default)]
pub(super) struct Rereads {
    asked: u64,
    under_way: HashMap<String, (u64, PipelineSettings)>,
}

/// What a read seeks: the light the film of the photo at `path` gives on `next`, known as `light` on `known`.
struct Sought {
    path: String,
    known: PipelineSettings,
    next: PipelineSettings,
    light: [f32; 3],
    stock: Option<String>,
    radius: f64,
}

impl Sought {
    fn light(&self) -> Option<[f32; 3]> {
        let on = |s: &PipelineSettings| film::film_start(s, self.stock.as_deref());
        let m = crate::measuring::measurer()?;
        let start = on(&self.next);
        let unit = m.base_found(&self.path, &on(&self.known), base::fractions(&self.known, self.light), self.radius)?.0;
        base::picked(&start, m.base(&self.path, &start, unit, self.radius)?)
    }
}

impl Rereads {
    /// Where the photo read `ask` was asked for lies now; none once a later read, or a hand turning back, took its place.
    fn asked_for(&self, ask: u64) -> Option<String> {
        self.under_way.iter().find(|(_, (asked, _))| *asked == ask).map(|(path, _)| path.clone())
    }

    /// Each photo followed where `moved` says it went.
    fn follow(&mut self, moved: &dyn Fn(&str) -> Option<String>) {
        self.under_way = self.under_way.drain().map(|(path, read)| (moved(&path).unwrap_or(path), read)).collect();
    }
}

impl Scratching {
    /// The film's light under read goes to each photo where `moved` says it went.
    pub(in crate::app) fn follow(&mut self, moved: &dyn Fn(&str) -> Option<String>) {
        self.rereads.follow(moved);
    }
}

impl Ctl {
    /// `change` on the open photo, the settings its file is read by. Where it holds a clear film or scratches, their light
    /// on the new reading is read off this thread, the step held open for it.
    pub(in crate::app) fn read_otherwise(self: &Rc<Self>, change: impl FnOnce(&mut PipelineSettings)) {
        let job = {
            let s = self.state.borrow();
            let (Some(path), before) = (s.open_path().map(str::to_string), s.store.settings().clone()) else { return };
            let known = s.scratching.rereads.under_way.get(&path).map_or_else(|| before.clone(), |(_, known)| known.clone());
            (path, before, known, s.roll_stock(), base_radius(&s))
        };
        let (path, before, known, stock, radius) = job;
        let mut next = before.clone();
        change(&mut next);
        let light = base::known(&known).filter(|_| known.clear_film.is_some() || known.scratches.iter().any(|one| !one.hair));
        let Some(light) = light.filter(|_| next.film_reading() != before.film_reading()) else {
            return self.write_settings(|s| *s = next);
        };
        let back = next.film_reading() == known.film_reading();
        next.clear_film = known.clear_film.filter(|_| back);
        self.state.borrow_mut().store.hold();
        self.write(Command::Write(Box::new(next.clone())));
        if back || self.state.borrow().store.settings() != &next {
            self.state.borrow_mut().scratching.rereads.under_way.remove(&path);
            return self.reading_recorded();
        }
        let ask = {
            let rereads = &mut self.state.borrow_mut().scratching.rereads;
            rereads.asked += 1;
            rereads.under_way.insert(path.clone(), (rereads.asked, known.clone()));
            rereads.asked
        };
        self.film_sought(ask, Sought { path, known, next, light, stock, radius });
    }

    /// The film's light sought off this thread for the read `ask`.
    fn film_sought(self: &Rc<Self>, ask: u64, sought: Sought) {
        std::thread::spawn(move || {
            // The step waits on this answer: a frame whose reading panics still records it, its film asked again.
            let light = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| sought.light())).ok().flatten();
            with_shell(move |c| c.film_reread(ask, sought, light));
        });
    }

    /// The film's light on the reading `sought` takes, laid on the photo as it stands and in the change's step where that is
    /// still under way; once recorded, or the photo left, in one of its own with the roll's frames read alike.
    fn film_reread(self: &Rc<Self>, ask: u64, sought: Sought, light: Option<[f32; 3]>) {
        let Some(path) = self.state.borrow().scratching.rereads.asked_for(ask) else { return };
        let (here, live) = {
            let s = self.state.borrow();
            (s.open_path() == Some(path.as_str()) && s.store.reading_under_way(), s.store.settings().clone())
        };
        if self.state.borrow().store.rewriting() || (!here && self.landing_held()) {
            return self.after_disk(move |c| c.film_reread(ask, sought, light));
        }
        // Its file moved before it was opened, the photo is read where it now lies.
        if light.is_none() && path != sought.path {
            return self.film_sought(ask, Sought { path, ..sought });
        }
        let read = PipelineSettings { clear_film: light, ..sought.next };
        self.state.borrow_mut().scratching.rereads.under_way.remove(&path);
        if here {
            if let Some(light) = live.clear_film_from(&read).filter(|_| live.film_reading() == read.film_reading()) {
                self.write(Command::Write(Box::new(base::followed(&live, light))));
            }
            self.reading_recorded();
        } else if read.clear_film.is_some() {
            let label = tr("Pick the Clear Film");
            self.gesture_as(label, std::slice::from_ref(&path), |store| store.lay_film_light(&path, &read, label, base::followed));
        }
        self.publish_dedust();
    }

    /// The hold a change of reading took lifted, a hand on another control keeping its own.
    fn reading_recorded(&self) {
        let mut s = self.state.borrow_mut();
        s.store.release();
        if s.hands.load(Ordering::Relaxed) > 0 {
            s.store.hold();
        }
    }
}
