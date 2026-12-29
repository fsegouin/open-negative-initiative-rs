//! A disk call that panics is a write refused: its edits stay kept for the hand, and its volume's thread goes on.

use super::*;

/// A disk whose first write panics while it holds its sidecar, every other laid.
fn panicking_once() -> Arc<Disk> {
    let panicked = std::sync::atomic::AtomicBool::new(false);
    Arc::new(move |s: &Snapshot| {
        let _held = crate::sidecar::held::hold(&s.original);
        assert!(panicked.swap(true, Ordering::Relaxed), "a disk call fails");
        land(s)
    })
}

/// Whether every write of `original` ends within `limit`, as a move waits for them, then every disk's, as a quit does.
fn ends(writer: &Writer, original: &Path, limit: Duration) -> bool {
    let (done, ended) = mpsc::channel();
    let (writer, original) = (writer.clone(), original.to_path_buf());
    std::thread::spawn(move || {
        writer.settle(&[&original]);
        writer.drain(Duration::MAX);
        let _ = done.send(());
    });
    ended.recv_timeout(limit).is_ok()
}

/// A write whose disk call panics is refused and kept, every wait on it returns, and later writes land, another photo's
/// and its own.
#[test]
fn a_write_that_panics_is_refused_and_the_next_ones_land() {
    let dir = folder("panicked");
    let (a, b) = (photo(&dir, "A.tif"), photo(&dir, "B.tif"));
    let writer = Writer::on(panicking_once(), |_| None, || {});
    writer.post(Snapshot::new(a.clone(), edited(0.4)));
    assert!(ends(&writer, &a, Duration::from_secs(5)), "a wait on the write that panicked returns");
    assert!(writer.under_way().is_empty(), "no write is left under way");
    let answers = writer.answers();
    assert!(matches!(&answers[..], [Answer { snapshot, outcome: Outcome::Refused(_), kept: false }] if snapshot.original == a), "{answers:?}");
    assert_eq!(writer.kept().iter().map(|k| (k.snapshot.settings.density, k.waits)).collect::<Vec<_>>(), [(0.4, false)]);
    assert_eq!((density(&a), url_for(&a).exists()), (0.4, false), "read as the photo's, on no disk");
    writer.post(Snapshot::new(b.clone(), edited(0.5)));
    assert!(ends(&writer, &b, Duration::from_secs(5)), "another photo's write ends");
    writer.retry(&a, None);
    assert!(ends(&writer, &a, Duration::from_secs(5)), "its own write, retried, ends");
    assert_eq!((filed(&a), filed(&b), writer.kept().len()), (0.4, 0.5, 0));
    // Twin: a panic past the disk call, in the wake, ends the volume's thread, and the next write never does.
    let woken = std::sync::atomic::AtomicBool::new(false);
    let writer = Writer::on(Arc::new(land), |_| None, move || assert!(woken.swap(true, Ordering::Relaxed), "a wake fails"));
    writer.post(Snapshot::new(a.clone(), edited(0.6)));
    assert!(ends(&writer, &a, Duration::from_secs(5)));
    writer.post(Snapshot::new(b.clone(), edited(0.7)));
    assert!(!ends(&writer, &b, Duration::from_millis(300)), "a volume whose thread is gone lays nothing");
    assert_eq!(filed(&b), 0.5);
    writer.discard(&b, None);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A gesture's thread whose write panics goes on, its write refused, kept and no longer under way.
#[test]
fn a_gesture_s_write_that_panics_is_refused_on_its_own_thread() {
    let dir = folder("panicked-here");
    let a = photo(&dir, "A.tif");
    let writer = Writer::on(panicking_once(), |_| None, || {});
    // Offered without its volume's writer told, so this thread alone lays it.
    pending::offer(Snapshot::new(a.clone(), edited(0.4)), writer.inner.id);
    writer.land_here(&a);
    assert!(writer.under_way().is_empty() && !pending::waits(&a) && !url_for(&a).exists());
    assert_eq!(writer.kept().iter().map(|k| (k.snapshot.settings.density, k.waits)).collect::<Vec<_>>(), [(0.4, false)]);
    // Twin: a write that does not panic lands from the same thread, nothing kept.
    pending::offer(Snapshot::new(a.clone(), edited(0.5)), writer.inner.id);
    writer.land_here(&a);
    assert_eq!((filed(&a), writer.kept().len()), (0.5, 0));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A disk's refusal is kept in the words its host gives it, typed when they are asked.
#[test]
fn a_refusal_is_said_in_the_host_s_words() {
    let dir = folder("said");
    let photo = photo(&dir, "A.tif");
    std::fs::create_dir_all(url_for(&photo)).unwrap();
    let snapshot = Snapshot::new(photo.clone(), edited(0.4));
    let typed = Mutex::new(None);
    let outcome = super::super::land_said(&snapshot, &|e| {
        *lock(&typed) = Some(e.to_string());
        "the host's words".into()
    });
    assert_eq!(outcome, Outcome::Refused("the host's words".into()));
    // Twin: with no host, the same refusal keeps the error's own.
    assert_eq!(land(&snapshot), Outcome::Refused(lock(&typed).take().unwrap()));
    let _ = std::fs::remove_dir_all(&dir);
}
