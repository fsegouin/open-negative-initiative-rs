//! The app's end: what the process writes before it goes, and the tiles it lets go.

use super::*;

impl Ctl {
    /// The open frame's settings as the process ends, never waiting on a gesture: the close, whatever asked it, waited for
    /// every write and gesture whose disk answers, or the hand let those of a silent disk go.
    pub fn last_writes(self: &Rc<Self>) -> Option<String> {
        let _flow = oni_settings::waits::flow("quit");
        // A gesture's landing handed back after the loop ended is laid, its step recorded.
        gestures::lay_due(self);
        // An export's frame under way lands whole, ledger included; the sweep stops within one file.
        self.export.borrow_mut().writer.ended_whole();
        migrating::stop_migration();
        self.scan_ended_whole();
        // The journal's thread writes what it was handed before the process ends.
        let _ = year::journal_in(&self.state.borrow().support).read();
        let failure = self.flush_landed();
        // The rows handed to the index land too, but a read stuck on a disk that does not answer.
        let rereads = self.state.borrow().rereads.clone();
        rereads.drain(opening::UNANSWERED);
        // The redraws read before the files close, or one ending between the two would be missed.
        let s = self.state.borrow();
        let waiting = s.tiles_waiting();
        s.tile_files.end(&s.support, || s.tiles_owed(waiting));
        failure
    }

    /// The open frame's settings posted, and every write posted landed or refused but on a disk that does not answer; the
    /// open frame's refusal, if any.
    pub(super) fn flush_landed(&self) -> Option<String> {
        let failure = self.state.borrow_mut().store.flush();
        let writer = self.state.borrow().store.writer().cloned();
        if let Some(writer) = writer {
            writer.drain(opening::UNANSWERED);
        }
        failure.or_else(|| self.state.borrow_mut().store.take_heard().refused)
    }
}
