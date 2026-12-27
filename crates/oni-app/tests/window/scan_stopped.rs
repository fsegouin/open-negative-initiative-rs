//! A scan told to stop as its frames are found: the strip on its way to the sheet is not shown.

use oni_app::{Act, ScanStage, Scanning};
use oni_coolscan::{Error, Event, Job, Review, Scanners, Strip};
use slint::ComponentHandle;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::common;

/// Hands its strip over, then holds the scanner until it is let go.
struct Held {
    asking: AtomicBool,
    go: Mutex<Receiver<()>>,
}

impl Scanners for Held {
    fn list(&self) -> Vec<String> {
        vec!["Simulated".into()]
    }

    fn scan(&self, _: &Job, _: &AtomicBool, review: Review, _: &mut dyn FnMut(Event)) -> Result<(), Error> {
        self.asking.store(true, Ordering::SeqCst);
        let chosen = review(Strip { preview: None, places: Vec::new(), frames: 2 });
        let _ = self.go.lock().unwrap().recv();
        chosen.map(|_| ()).ok_or(Error::Cancelled)
    }

    fn eject(&self, _: usize) -> Result<bool, Error> {
        Err(Error::Gone)
    }
}

pub(crate) fn a_scan_stopped_as_its_frames_are_found_never_asks_for_them() {
    let root = common::Root::new("scan-stopped");
    let home = root.scans();
    common::graded_tiff(&home.join("Old.tif"), 96, 64, 0.7);
    let (go, held) = channel();
    let scanner = Arc::new(Held { asking: AtomicBool::new(false), go: Mutex::new(held) });
    let scanners = scanner.clone();
    let Some(app) = common::launch(root).with(move |o| o.scanners = scanners).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let s = shell.window.global::<Scanning>();
    let limit = Duration::from_secs(30);
    app.read(&home);
    let begun = || {
        scanner.asking.store(false, Ordering::SeqCst);
        rig.until("the scanner found", limit, || s.get_ready() && !s.get_looking());
        s.invoke_started();
        // Not pumped, so the strip waits behind what the hand does next.
        while !scanner.asking.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(5));
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    shell.ctl.act(Act::ScanFilm);
    begun();
    s.invoke_stopped();
    rig.settle();
    assert_eq!(s.get_stage(), ScanStage::Working, "still stopping");
    go.send(()).unwrap();
    rig.until("the stop", limit, || s.get_stage() == ScanStage::Failed);
    // Twin: left alone, the same strip is shown.
    s.invoke_again();
    begun();
    rig.until("the frames", limit, || s.get_stage() == ScanStage::Review);
    s.invoke_stopped();
    go.send(()).unwrap();
    rig.until("its stop", limit, || s.get_stage() == ScanStage::Failed);
}
