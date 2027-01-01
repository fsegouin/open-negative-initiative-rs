//! A tile follows its photo's turns and flips as they are made, its render landing behind it.

use super::*;

impl Framed {
    /// `picture`, as its file shows it, turned as the tile stands.
    pub(super) fn shown(&self, picture: Image) -> Image {
        thumbnails::turned(&picture, &self.file, &self.tile).unwrap_or(picture)
    }
}

impl State {
    /// The framing `path` now stands in, then the one its last step left, as the history holds them.
    fn stepped_framing(&self, path: &str) -> Option<(Geometry, Geometry)> {
        let history = self.store.history();
        let of = |s: &oni_library::history::Settings| s.get(path).map(|s| s.geometry);
        let done = history.next_undo().and_then(|s| of(&s.after).zip(of(&s.before)));
        done.or_else(|| history.next_redo().and_then(|s| of(&s.before).zip(of(&s.after))))
    }

    /// The edit the photo stands on, which its tile was last asked under.
    pub(in crate::app) fn edit_shown(&self, path: &str) -> Option<u64> {
        let shown = self.store.history().shown(path);
        shown.standing.checked_sub(1).map(|at| shown.steps[at].mark)
    }

    /// Whether a render of the tile `key` names is queued or under way, which reads its photo later than one landing now.
    pub(in crate::app) fn redrawn_again(&self, key: &str) -> bool {
        let paint = self.painter.0.lock().expect("painter");
        paint.redraws.iter().map(|(p, _)| p).chain(&paint.drawing).any(|p| self.fingerprint(p) == Some(key))
    }

    /// The photos whose redraw is still to land.
    pub(in crate::app) fn tiles_waiting(&self) -> Vec<String> {
        let paint = self.painter.0.lock().expect("painter");
        paint.redraws.iter().map(|(p, _)| p.clone()).chain(paint.drawing.clone()).collect()
    }

    /// The tiles on disk older than their photos: the open one's as its file says, and the others `waiting` for a redraw.
    /// One whose original is away keeps its tile, as no launch could draw it again.
    pub(in crate::app) fn tiles_owed(&self, waiting: Vec<String>) -> Vec<String> {
        let open = self.open_path();
        let others = waiting.into_iter().filter(|p| Some(p.as_str()) != open);
        let owed = open.filter(|p| self.open_tile_owed(p)).map(str::to_string).into_iter().chain(others);
        owed.filter(|p| self.presence(p).is_present()).filter_map(|p| self.fingerprint(&p).map(str::to_string)).collect()
    }

    /// Whether the open photo's tile on disk shows other settings than its own; one that does not say what it shows, or
    /// whose photo takes no write, is told by the edits since its redraw.
    pub(in crate::app) fn open_tile_owed(&self, path: &str) -> bool {
        let kept = self.store.writable() && self.store.path() == Some(path);
        match self.fingerprint(path).filter(|_| kept).and_then(|key| thumbnails::depicted(&self.support, key)) {
            Some(held) => !thumbnails::current(&held, self.store.settings()),
            None => self.frame.as_ref().is_some_and(|f| self.edit_shown(path) != f.tile_edit),
        }
    }
}

impl Ctl {
    /// The open photo's tile turned as the photo stands, which every edit, undo and landing goes through.
    pub(in crate::app) fn turn_open_tile(&self) {
        let open = {
            let s = self.state.borrow();
            s.open_path().filter(|p| s.store.path() == Some(*p)).map(|p| (p.to_string(), s.store.settings().geometry))
        };
        if let Some((path, now)) = open {
            self.turn_tile(&path, now, now);
        }
    }

    /// The tiles of the photos a gesture or a step of the history wrote beside the open one.
    pub(in crate::app) fn turn_touched_tiles(&self, touched: &[String]) {
        let moved: Vec<(String, Geometry, Geometry)> = {
            let s = self.state.borrow();
            let beside = touched.iter().filter(|p| s.open_path() != Some(p.as_str()));
            beside.filter_map(|p| s.stepped_framing(p).map(|(now, from)| (p.clone(), from, now))).collect()
        };
        for (path, from, now) in moved {
            self.turn_tile(&path, from, now);
        }
    }

    /// The tile of `path` shown as `now` lays it; `from` is the framing it shows when none is known.
    fn turn_tile(&self, path: &str, from: Geometry, now: Geometry) {
        let key = {
            let mut guard = self.state.borrow_mut();
            let s = &mut *guard;
            let Some(key) = s.fingerprints.get(path).filter(|f| !f.starts_with(thumbnails::PENDING)) else { return };
            let known = s.framings.entry(key.clone()).or_insert(Framed { file: from, tile: from });
            let held = std::mem::replace(&mut known.tile, now);
            if held == now {
                return;
            }
            let Some(picture) = s.thumbs.get(key) else { return };
            let Some(turned) = thumbnails::turned(&picture, &held, &now) else { return };
            s.thumbs.insert(key.clone(), turned);
            key.clone()
        };
        self.thumbnail_reached(&key);
    }
}
