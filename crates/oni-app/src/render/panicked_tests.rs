//! A render that panics ends alone: its photo is told as not drawn, and the thread draws the next one.

use super::*;
use std::sync::mpsc;
use std::time::Duration;

/// Fails on a render of the exposure it holds.
struct Failing(Shared, f32);

impl Renderer for Failing {
    fn resident(&mut self, negative: &Negative, settings: &PipelineSettings, view: Option<&View>) -> Result<(Source, Option<Placed>), String> {
        assert_ne!(settings.capture_stops, self.1, "the render fails");
        self.0.resident(negative, settings, view)
    }
}

/// What two renders in turn hand back, the first at the exposure `Failing` holds.
fn handed(failing: f32) -> Option<Vec<Result<u64, (PathBuf, String)>>> {
    let engine = Engine::shared(&Device::open().ok()?);
    let decoded = Decoded { linear: Linear { width: 8, height: 8, pixels: vec![[0.3, 0.2, 0.1, 1.0]; 64] }, full_width: 8.0, undeclared: None, seed: [0, 0] };
    let negative = Arc::new(engine.prepare(decoded).ok()?);
    let (tx, rx) = mpsc::channel();
    let worker = Worker::new(Box::new(Failing(engine, failing)), move |d| {
        if let Delivery::Render(done) = d {
            let _ = tx.send(done.map(|d| d.revision));
        }
    });
    let job = |revision: u64| {
        let settings = PipelineSettings { capture_stops: revision as f32, ..PipelineSettings::default() };
        let (kind, asked) = (crate::timing::Kind::Notch, Instant::now());
        Job { revision, path: "a.tif".into(), negative: negative.clone(), settings, kind, asked, view: None, reference: None, held: false, counted: false, inputs: [false; 2], zones: None }
    };
    let landed = |revision| {
        worker.submit(job(revision));
        rx.recv_timeout(Duration::from_secs(60)).ok()
    };
    Some([1, 2].into_iter().map_while(landed).collect())
}

/// Whether `lock` serves again after a thread panicked holding what it locks.
fn serves_after_a_panic<T: Clone + Send + 'static>(held: T, lock: impl Fn(&T) -> bool + Copy + Send + 'static, hold: impl FnOnce(T) + Send + 'static) -> bool {
    let failing = held.clone();
    assert!(std::thread::spawn(move || hold(failing)).join().is_err());
    lock(&held)
}

#[test]
fn an_engine_a_render_panicked_on_serves_the_next_one() {
    let Ok(device) = Device::open() else { return eprintln!("no adapter: an engine's panic is not exercised") };
    let engine = Engine::shared(&device);
    let served = serves_after_a_panic(engine, |e| e.lock().is_ok() && e.apart().is_ok(), |e| {
        let _held = e.lock().unwrap();
        panic!("the render fails")
    });
    assert!(served);
    // Twin: a bare lock stays refused after the same panic.
    let bare = serves_after_a_panic(Arc::new(std::sync::Mutex::new(())), |m| m.lock().is_ok(), |m| {
        let _held = m.lock().unwrap();
        panic!("the render fails")
    });
    assert!(!bare);
}

#[test]
fn a_render_that_panics_is_told_and_the_next_one_drawn() {
    let Some(landed) = handed(1.0) else { return eprintln!("no adapter: a render's panic is not exercised") };
    assert_eq!(landed, [Err(("a.tif".into(), "the image could not be drawn".into())), Ok(2)]);
    // Twin: the same two renders, none failing, both land.
    assert_eq!(handed(-1.0), Some(vec![Ok(1), Ok(2)]));
}
