//! A volume the system refuses a thread: whoever hands it a write lays it, one posted meanwhile included, and a quit sees
//! it under way.

use super::*;
use crate::threads::{Work, started};
use std::sync::OnceLock;
use std::thread::current;

/// A writer whose volumes start by `start`, and what each of its writes said: its thread, its density, and whether the
/// writer read busy with it under way. The first of `again` posts 0.6 for the same photo from another thread meanwhile.
fn writer(again: &Path, start: impl Fn(Work) -> bool + Send + Sync + 'static) -> (Writer, mpsc::Receiver<(std::thread::ThreadId, f32, bool)>) {
    let (told, laid) = mpsc::channel();
    let own: Arc<OnceLock<Writer>> = Arc::default();
    let (posting, again, told) = (own.clone(), Mutex::new(Some(again.to_path_buf())), Mutex::new(told));
    let disk: Arc<Disk> = Arc::new(move |s: &Snapshot| {
        let writer = posting.get().unwrap().clone();
        let seen = writer.busy(Duration::MAX) && writer.under_way().iter().any(|v| v.originals.contains(&s.original));
        let _ = lock(&told).send((current().id(), s.settings.density, seen));
        let twice = lock(&again).take_if(|a| *a == s.original);
        if let Some(a) = twice {
            std::thread::spawn(move || writer.post(Snapshot::new(a, edited(0.6)))).join().unwrap();
        }
        land(s)
    });
    let writer = Writer::started_by(disk, |_| None, || {}, start);
    let _ = own.set(writer.clone());
    (writer, laid)
}

#[test]
fn a_volume_refused_its_thread_has_its_writes_laid_where_they_are_handed() {
    let dir = folder("refused");
    let (a, b) = (photo(&dir, "A.tif"), photo(&dir, "B.tif"));
    let here = current().id();
    let (posting, laid) = writer(&a, |_| false);
    posting.post(Snapshot::new(a.clone(), edited(0.4)));
    assert_eq!(laid.try_iter().collect::<Vec<_>>(), [(here, 0.4, true), (here, 0.6, true)], "the one posted meanwhile laid after it");
    assert!(!pending::waits(&a) && !posting.busy(Duration::MAX) && posting.under_way().is_empty());
    assert_eq!((filed(&a), posting.answers().len()), (0.6, 2));
    // A gesture's own write, as a volume's: what is posted during it waits for nobody else.
    let (gesture, laid) = writer(&b, |_| false);
    pending::offer(Snapshot::new(b.clone(), edited(0.5)), gesture.inner.id);
    gesture.land_here(&b);
    assert_eq!(laid.try_iter().collect::<Vec<_>>(), [(here, 0.5, true), (here, 0.6, true)]);
    assert!(!pending::waits(&b) && !gesture.busy(Duration::MAX));
    assert_eq!(filed(&b), 0.6);
    // Twin: a queue taken for served that no thread takes keeps its write waiting, which a quit sees.
    let (stranded, laid) = writer(&b, |_| true);
    stranded.post(Snapshot::new(b.clone(), edited(0.7)));
    assert!(laid.recv_timeout(Duration::from_millis(100)).is_err() && pending::waits(&b) && stranded.busy(Duration::MAX));
    stranded.discard(&b, None);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_volume_refused_its_thread_once_has_one_at_its_next_write() {
    let dir = folder("refused-once");
    let (a, none) = (photo(&dir, "A.tif"), dir.join("none"));
    let asked = AtomicU64::new(0);
    let (writer, laid) = writer(&none, move |serve| asked.fetch_add(1, Ordering::Relaxed) == 1 && started("check", serve));
    writer.post(Snapshot::new(a.clone(), edited(0.4)));
    assert_eq!(laid.try_recv(), Ok((current().id(), 0.4, true)));
    // Twin: its thread to be had, the next writes leave this one, and it is asked for no other.
    for density in [0.5, 0.7] {
        writer.post(Snapshot::new(a.clone(), edited(density)));
        writer.settle(&[&a]);
        let (thread, laid, _) = laid.try_recv().unwrap();
        assert!(thread != current().id() && laid == density);
    }
    let _ = std::fs::remove_dir_all(&dir);
}
