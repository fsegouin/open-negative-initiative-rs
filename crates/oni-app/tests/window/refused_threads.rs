//! A system out of threads: what the navigator reads off the window is read on it, and lands all the same.

use crate::freshness::{disk, gpu, opened, rig, row_titles};
use crate::locate;
use oni_app::Library;
use oni_library::places::{Place, Places};
use oni_settings::threads;
use slint::ComponentHandle;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

const SOON: Duration = Duration::from_secs(20);

pub(crate) fn the_navigator_s_reads_land_with_no_thread_to_be_had() {
    let Some(gpu) = gpu("a system out of threads") else { return };
    let rig = rig();
    let _refusing = threads::refuse(|_| true);
    // Twin: under it, a thread asked and no more leaves its work undone.
    let (done, undone) = std::sync::mpsc::channel::<()>();
    assert!(!threads::started("check", move || done.send(()).unwrap()) && undone.recv().is_err());

    let d = disk("refused", &["Home/Scans/Roll 8/A.tif", "Home/Scans/Other/B.tif"]);
    let support = d.root.join("Support");
    // Favourites alone, as a build before the library left them: it is made of them at the launch.
    let scans = d.path("Home/Scans");
    Places { version: 1, places: vec![Place::at(&scans)] }.save(&support).unwrap();
    std::fs::rename(support.join("State/library.json"), Places::favourites_path(&support)).unwrap();
    let shell = d.launch(&gpu);
    let ctl = shell.ctl.clone();
    rig.until("the library made of the favourites", SOON, || Places::load(&support).is_some_and(|p| p.paths() == std::slice::from_ref(&scans)));
    ctl.set_watching(false);
    opened(&rig, &shell, &d.path("Home/Scans/Roll 8"), 1);
    rig.until("the library folder listed", SOON, || row_titles(&shell).iter().any(|t| t == "Other"));
    rig.until("the roll's frames read", SOON, || {
        rig.pump();
        shell.window.global::<Library>().get_roll_unmeasured()
    });
    // The window left and come back to twice: a look never landed would hold every later one.
    for _ in 0..2 {
        let returns = ctl.state.borrow().returns();
        ctl.focus_changed(false);
        assert!(ctl.state.borrow().listing_kept(), "the listing kept as the window goes");
        ctl.focus_changed(true);
        rig.until("the return looked", SOON, || ctl.state.borrow().returns() == returns + 1);
    }
    drop((ctl, shell));
    let _ = std::fs::remove_dir_all(&d.root);

    let (d, scans) = locate::remounted("refused");
    let shell = d.launch(&gpu, Rc::new(RefCell::new(None)), locate::fake(&d.computer, &[("T7", "T7-UUID"), ("T7 1", "T7-UUID")]));
    locate::opened(&rig, &shell, &scans);
    std::fs::rename(d.root.join("Volumes/T7"), d.root.join("Volumes/T7 1")).unwrap();
    rig.until("the lead offered", SOON, || locate::banner(&shell).is_some_and(|b| b.2 == ["Follow"]));
    drop(shell);
    let _ = std::fs::remove_dir_all(&d.root);
}
