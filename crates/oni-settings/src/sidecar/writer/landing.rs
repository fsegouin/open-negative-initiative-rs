//! The one landing of a sidecar's settings, whichever thread lays them: a writer's, a gesture's thread, or a write made
//! on the spot.

use super::{Answer, Inner, Outcome, Queue, Snapshot, Volume, lock, stamp};
use crate::sidecar::{Error, WriteOptions, held, pending};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, PoisonError};
use std::time::Instant;

/// What a write that panicked says, the export's sentence, so the catalogues hold it: they read no text of this crate.
/// The panic's own words go to the log.
const UNWRITTEN: &str = "The file could not be written.";

/// `snapshot` laid as a writer lays it: a photo at rest seeds no sidecar, and a refusal is said in the disk's words.
pub fn land(snapshot: &Snapshot) -> Outcome {
    land_said(snapshot, &Error::to_string)
}

/// `land`, a refusal said in the words `said` gives it: the host's, in the reader's language.
pub fn land_said(snapshot: &Snapshot, said: &dyn Fn(&Error) -> String) -> Outcome {
    match lay(snapshot, WriteOptions::default(), false) {
        Ok(outcome) => outcome,
        Err(Error::Unreachable) => Outcome::Away,
        Err(e) => Outcome::Refused(said(&e)),
    }
}

/// `snapshot` written beside its original with `options`, the sidecar held from its read to its rename: never beside an
/// original out of sight nor over another file at its path, a sidecar written for another file set aside; a photo at rest
/// keeping no version seeds no sidecar unless `seeds`.
pub(crate) fn lay(snapshot: &Snapshot, options: WriteOptions, seeds: bool) -> Result<Outcome, Error> {
    let original = &snapshot.original;
    let _held = held::hold(original);
    if let Some(made_over) = snapshot.stamp {
        match stamp(original) {
            None => return Err(Error::Unreachable),
            Some(now) if now != made_over => return Ok(Outcome::Another),
            Some(_) => {}
        }
    }
    let keeps = snapshot.versions.as_ref().is_some_and(|v| !v.is_empty());
    if !seeds && !keeps && !crate::sidecar::should_write(&snapshot.settings, original) {
        crate::sidecar::original_present(original)?;
        return Ok(Outcome::Untouched);
    }
    let options = WriteOptions { preserving_revision: snapshot.preserving, versions: snapshot.versions.clone(), ..options };
    crate::sidecar::write_bytes(&snapshot.settings, original, options)?;
    Ok(Outcome::Saved)
}

/// A volume's writes, one at a time, for as long as the process runs.
pub(super) fn serve(inner: &Arc<Inner>, volume: &Volume) {
    loop {
        let (original, since) = {
            let mut queue = lock(&volume.queue);
            loop {
                if let Some(next) = next(&mut queue) {
                    break next;
                }
                queue = volume.moved.wait(queue).unwrap_or_else(PoisonError::into_inner);
            }
        };
        landed_one(inner, volume, &original, since);
    }
}

/// The writes waiting on a volume the system gave no thread laid on this one, those posted again meanwhile included: none
/// waits where nobody takes it.
pub(super) fn unserved(inner: &Arc<Inner>, volume: &Volume) {
    while !volume.served.load(Ordering::Relaxed) {
        // Bound first: the queue's lock is let go before the write, which takes it.
        let next = next(&mut lock(&volume.queue));
        let Some((original, since)) = next else { return };
        landed_one(inner, volume, &original, since);
    }
}

/// The write waiting first, under way as it leaves the queue, under the same lock: a drain reading the queue never misses it.
fn next(queue: &mut Queue) -> Option<(PathBuf, Instant)> {
    let original = queue.originals.pop_front()?;
    let since = Instant::now();
    queue.laying.push((since, original.clone()));
    Some((original, since))
}

/// `original` counted under way on `volume` from now, as this thread lays it; when it began.
pub(super) fn laying(volume: &Volume, original: PathBuf) -> Instant {
    let since = Instant::now();
    lock(&volume.queue).laying.push((since, original));
    since
}

/// The one landing of every write a writer is handed, on whichever thread, under way on `volume` since `since`:
/// `original`'s write waiting laid by `disk`, its refusal kept for the hand, its answer told, then counted ended. `None`
/// while another thread lays it.
pub(super) fn landed_one(inner: &Arc<Inner>, volume: &Volume, original: &Path, since: Instant) -> Option<Outcome> {
    let Some((snapshot, kept)) = pending::take(original) else {
        ended_on(volume, original, since);
        return None;
    };
    // A panic refuses its own write alone: its thread lays every other write of the volume, and waits stand on this one's end.
    let outcome = catch_unwind(AssertUnwindSafe(|| (inner.disk)(&snapshot))).unwrap_or_else(|_| Outcome::Refused(UNWRITTEN.to_owned()));
    // The answer waits before the write ends, so one who waited on it finds it; one the hand dropped or a move took
    // elsewhere meanwhile answers none.
    let mut answers = lock(&inner.answers);
    let ended = pending::ended(original, snapshot.stamp, &outcome);
    if ended.is_some() {
        answers.push(Answer { snapshot, outcome: outcome.clone(), kept });
    }
    drop(answers);
    if ended == Some(true) {
        let mut queue = lock(&volume.queue);
        if !queue.originals.iter().any(|o| o == original) {
            queue.originals.push_back(original.to_path_buf());
        }
    }
    ended_on(volume, original, since);
    (inner.wake)();
    Some(outcome)
}

/// `original`'s write on `volume` no longer under way, which every wait on the disks hears.
fn ended_on(volume: &Volume, original: &Path, since: Instant) {
    lock(&volume.queue).laying.retain(|(t, o)| (*t, o.as_path()) != (since, original));
    volume.moved.notify_all();
    pending::rang();
}
