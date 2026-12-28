//! The Hair side of Scratches: a click follows a hair along its curve, a further one carries it on to there, and what of
//! it blocks nearly all the light is told before its repair. It asks for no film base: a hair is read against its film.

use super::*;
use crate::render::Shared;
use oni_graph::Source;
use oni_measure::hair::evidence::Evidence;
use oni_measure::hair::repair::Unfit;
use oni_measure::hair::scan::Scan;
use oni_measure::hair::{self, At, curve, follow};
use oni_settings::PipelineSettings;
use std::sync::Weak;

/// What of a hair followed its repair cannot give back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Blocked {
    #[default]
    None,
    Part,
}

/// What a search is asked: where the click lies, the line standing on the canvas and the last click that found none, in
/// pixels of the scan, and the evidence a line must add up to to be shown.
struct Asked {
    click: At,
    line: Option<Vec<At>>,
    before: Option<At>,
    shown: f64,
}

/// What it answers.
#[derive(Debug, PartialEq)]
enum Answer {
    /// A line, and whether it is the one standing, carried on or followed anew.
    Line { path: Vec<At>, strength: f64, carried: bool },
    /// Nothing joins the click to the line standing, nor shows of its own there.
    Apart,
    Nothing,
}

/// The line a click asks for: on the one standing, that one followed anew; past it, it carried on; else a hair of its own
/// there, or between it and the click before.
fn answered(size: (usize, usize), asked: &Asked, read: oni_measure::hair::scan::Read) -> Result<Answer, String> {
    // One reading of the film serves every search the click asks.
    let mut e = Evidence::new(Scan::new(size, read));
    // A line two clicks were laid for is shown whatever the slider asks.
    let pointed = |path, carried| Answer::Line { path, strength: f64::INFINITY, carried };
    let mut on = false;
    if let Some(path) = &asked.line {
        on = path.iter().any(|p| (p.0 - asked.click.0).hypot(p.1 - asked.click.1) <= follow::SNAP);
        if let Some(path) = if on { None } else { follow::extended(&mut e, path, asked.click)? } {
            return Ok(pointed(path, true));
        }
    }
    let own = hair::followed(&mut e, asked.click, follow::asked(1.0))?;
    let shows = own.as_ref().is_some_and(|own| own.strength >= asked.shown);
    if let (false, Some(before)) = (shows, asked.before)
        && let Some(joined) = follow::joined(&mut e, before, asked.click)?
    {
        return Ok(pointed(joined.path, false));
    }
    Ok(match (own, &asked.line) {
        (Some(own), _) if shows => Answer::Line { path: own.path, strength: own.strength, carried: on },
        // Too faint there to be followed anew: the line the click lies on stands.
        (_, Some(path)) if on => pointed(path.clone(), true),
        (_, Some(_)) => Answer::Apart,
        (Some(own), None) => Answer::Line { path: own.path, strength: own.strength, carried: false },
        (None, None) => Answer::Nothing,
    })
}

/// The hair along `path`, as it is kept, with what its repair cannot give back, or why it can give nothing.
fn weighed(engine: &Shared, full: &Source, on: &PipelineSettings, path: &[At]) -> Result<Weighed, String> {
    let extent = full.extent();
    let size = (f64::from(extent.w), f64::from(extent.h));
    let hair = Scratch::hair(curve::resampled(path, Scratch::BEND).into_iter().map(|p| crate::heal::hair_kept(p, size)).collect());
    let Some(window) = crate::heal::repair_window(&hair, size) else { return Ok(Err(Unfit::Short)) };
    let pixels = crate::heal::repair_pixels(&hair, size, window, |at| engine.lock()?.repaired_region(full, on, at))?;
    Ok(crate::heal::hair_measured(&hair, size, window, &pixels).and_then(|repair| match repair.blocked {
        0.0 => Ok((hair, Blocked::None)),
        1.0.. => Err(Unfit::Wide),
        _ => Ok((hair, Blocked::Part)),
    }))
}

type Weighed = Result<(Scratch, Blocked), Unfit>;
type Landed = (Said, Option<(Scratch, f64, Blocked)>);

/// What a line of `strength` is told as once `weighed`: where it can give nothing back, a line `standing`, given as whether
/// this one is it `carried` on, stays as it was, and one fainter than the slider has `shown` is nothing found.
fn landed(strength: f64, standing: Option<bool>, shown: f64, weighed: Weighed) -> Landed {
    match weighed {
        Ok((hair, blocked)) => (Said::Found, Some((hair, strength, blocked))),
        Err(_) if standing == Some(true) => (Said::Stopped, None),
        Err(_) if standing == Some(false) => (Said::Other, None),
        Err(_) if strength < shown => (Said::Nothing, None),
        Err(Unfit::Short) => (Said::Short, None),
        Err(Unfit::Wide) => (Said::Blocked, None),
    }
}

impl Ctl {
    /// The side of the tool picked: what the other had found goes, and its clear film's pick with it.
    pub(super) fn scratch_kind_picked(self: &Rc<Self>, hair: bool) {
        {
            let t = &mut self.state.borrow_mut().scratching;
            if t.hair == hair {
                return;
            }
            t.leave();
            t.hair = hair;
        }
        self.publish_film_base();
        self.publish_dedust();
    }

    /// The click waiting in Hair, once the full resolution is there: searched off this thread, on the film as the repairs
    /// made so far leave it.
    pub(super) fn seek_hair(&self) {
        let (path, full, on, asked, ask) = {
            let mut s = self.state.borrow_mut();
            let Some((path, full)) = s.frame.as_ref().and_then(|f| Some((f.path.clone(), f.full.clone()?))) else { return };
            let Some(at) = s.scratching.asked.take() else { return };
            let e = full.extent();
            let size = (f64::from(e.w), f64::from(e.h));
            let pixel = |p: &Point| crate::heal::hair_pixel(p, size);
            let t = &s.scratching;
            let line = t.found().map(|one| curve::through(&one.path.iter().map(pixel).collect::<Vec<_>>()));
            let asked = Asked { click: pixel(&at), line, before: t.missed.as_ref().map(pixel), shown: follow::asked(t.sensitivity.into()) };
            let on = PipelineSettings { corrections: Vec::new(), ..s.store.settings().clone() };
            let held = Arc::new(());
            let wanted = Arc::downgrade(&held);
            (s.scratching.missed, s.scratching.seeking) = (Some(at), Some(held));
            (path, full, on, asked, (s.scratching.ask, wanted))
        };
        let (ask, wanted) = ask;
        let engine = self.engine.clone();
        std::thread::spawn(move || {
            let e = full.extent();
            let log = |p: &[f32; 4]| p[..3].iter().map(|v| v.max(1e-6).ln()).sum::<f32>() / 3.0;
            let read = |window: [usize; 4]| -> Result<Vec<f32>, String> {
                still(&wanted)?;
                if window[2] == 0 {
                    return Ok(Vec::new());
                }
                Ok(engine.lock()?.repaired_region(&full, &on, window.map(|v| v as u32))?.iter().map(log).collect())
            };
            let answer = answered((e.w as usize, e.h as usize), &asked, &read);
            let found = answer.and_then(|answer| match answer {
                Answer::Line { path, strength, carried } => {
                    still(&wanted)?;
                    Ok(landed(strength, asked.line.is_some().then_some(carried), asked.shown, weighed(&engine, &full, &on, &path)?))
                }
                Answer::Apart => Ok((Said::Apart, None)),
                Answer::Nothing => Ok((Said::Nothing, None)),
            });
            with_shell(move |ctl| ctl.hair_sought(&path, ask, found));
        });
    }

    fn hair_sought(self: &Rc<Self>, path: &str, ask: u64, found: Result<Landed, String>) {
        if !self.scratching() {
            return;
        }
        {
            let mut s = self.state.borrow_mut();
            if s.frame_for(path).is_none() {
                return;
            }
            s.scratching.land(ask, found);
        }
        self.publish_dedust();
    }
}

/// Whether the tool still waits on a search: an error once a click, a repair or another photo left it behind.
fn still(wanted: &Weak<()>) -> Result<(), String> {
    if wanted.strong_count() == 0 { Err("no longer asked".into()) } else { Ok(()) }
}

impl State {
    /// Whether a place in fractions of the scan lies on a repair of the side picked.
    pub(super) fn on_a_repair(&self, at: Point) -> bool {
        let hair = self.scratching.hair;
        self.store.settings().scratches.iter().filter(|one| one.hair == hair).any(|one| self.lies_on(at, one))
    }

    /// Whether a place in fractions of the scan lies on `one`, as near as a click may fall.
    pub(super) fn lies_on(&self, at: Point, one: &Scratch) -> bool {
        let Some(size) = self.negative().map(|n| n.full()) else { return false };
        let on = |p: &Point| (p.x * size.0, p.y * size.1);
        one.path.windows(2).any(|w| distance(on(&at), on(&w[0]), on(&w[1])) <= follow::SNAP)
    }
}

/// What is said once a hair is repaired, a part of it left as it was.
pub(super) fn left() -> &'static str {
    tr("The part that blocks nearly all the light is still there. Paint over it in De-dust.")
}

impl Scratching {
    /// What the search numbered `ask` found, unless another was asked since.
    fn land(&mut self, ask: u64, found: Result<Landed, String>) {
        if self.ask != ask {
            return;
        }
        match found {
            Ok((said, Some((hair, strength, blocked)))) => (self.said, self.followed, self.blocked) = (said, Some((hair, strength)), blocked),
            // The line standing stays where the click carries it no further.
            Ok((said @ (Said::Apart | Said::Stopped | Said::Other), None)) => self.said = said,
            Ok((said, None)) => (self.said, self.followed) = (said, None),
            Err(e) => {
                crate::timing::line(&format!("hair: the scan was not read: {e}"));
                (self.said, self.followed) = (Said::Unread, None);
            }
        }
        if self.found().is_some() {
            self.missed = None;
        }
    }

    /// Whether the hair just repaired, still so on this photo, was left a part no repair gives back.
    pub(super) fn left_on(&self, s: &PipelineSettings) -> bool {
        self.said == Said::Click && self.left.is_some_and(|id| s.scratches.iter().any(|one| one.id == id))
    }

    /// What the tool says in Hair.
    pub(super) fn hair_words(&self) -> &'static str {
        // What is said of the lines standing goes with them once the slider hides them.
        let said = match self.said {
            Said::Apart | Said::Stopped | Said::Other if self.found().is_none() => Said::Nothing,
            said => said,
        };
        match said {
            Said::Click => tr("Click a hair or a fine line on the photo."),
            Said::Reading => tr("Looking for a hair there…"),
            Said::Found if self.found().is_some() && self.blocked == Blocked::Part => tr("Part of this hair blocks nearly all the light. Repair leaves that part as it is: paint over it in De-dust."),
            Said::Found if self.found().is_some() => tr("Check that the lines follow a mark on the film, not a detail of the picture, then repair it. If it goes on, click further along it."),
            Said::Apart => tr("Nothing joins that point to the hair. Click closer to its end."),
            Said::Stopped => tr("No more of this hair can be given back from there, and the lines stay as they were. Repair what they hold, then paint over the rest in De-dust."),
            Said::Other => tr("The hair there is too short, too dense or too wide to repair: paint over it in De-dust. The lines stay on the one found before."),
            Said::Short => tr("This hair is too short to be measured. Paint over it in De-dust."),
            Said::Blocked => tr("This hair is too dense or too wide to see the film through. Paint over it in De-dust."),
            Said::Found | Said::Nothing if self.sensitivity < 1.0 => tr("No hair or line was found there. Click right on it, click a second point along it, or raise Sensitivity."),
            Said::Found | Said::Nothing => tr("No hair or line was found there, even at full Sensitivity. Click right on it, or click a second point along it."),
            Said::Already => tr("This hair is already repaired."),
            Said::Unread => tr("Hairs are looked for at full size, and this photo could not be read at that size."),
        }
    }
}

#[cfg(test)]
mod tests;
