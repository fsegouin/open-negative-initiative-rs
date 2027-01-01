//! Auto White Balance laid as a photo opens adds no step, and its tile follows it all the same: on a photo left at once
//! for the next, and at a quit, which drops the tile drawn before it. Twin: a tile that shows its photo stays.

use oni_app::{Library, thumbnails};
use oni_core::balance::Auto;
use oni_settings::frame::RollReference;
use oni_settings::{ConversionMode, Id, PipelineSettings, sidecar};
use slint::ComponentHandle;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use crate::common;

const LIMIT: Duration = Duration::from_secs(60);

/// Three photos on a roll, its film base skipped: one still waiting on a base opens unbalanced.
fn prepared(folder: &Path) -> [PathBuf; 3] {
    let photos = ["A.tif", "B.tif", "C.tif"].map(|name| PathBuf::from(oni_library::paths::canonical(folder)).join(name));
    let reference = RollReference { id: Id::new(), stops: [0.0; 3], black: [0.0; 3], white: [1.0; 3], base: None, median: None, awaiting_base: false, camera_channels: false };
    let negative = oni_core::parameters::imported(&PipelineSettings { roll_reference: Some(reference), ..PipelineSettings::rest(ConversionMode::Negative, false) });
    for (i, photo) in photos.iter().enumerate() {
        common::graded_tiff(photo, 150, 100, 0.4 + 0.1 * i as f32);
        sidecar::write(&negative, photo, sidecar::WriteOptions::default()).unwrap();
    }
    photos
}

pub(crate) fn a_balance_laid_as_a_photo_opens_reaches_its_tile_when_left_or_quit_at_once() {
    let root = common::Root::new("balance-tile");
    let (folder, support) = (root.scans(), root.support());
    let photos = prepared(&folder);
    let Some(app) = common::launch(root).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    app.read(&folder);
    rig.until("every tile drawn", LIMIT, || ctl.state.borrow().loaded() >= photos.len());
    let live = || ctl.state.borrow().store().settings().clone();
    let print = |at: usize| ctl.state.borrow().fingerprint(&common::spelt(&photos[at])).expect("its print").to_string();
    let depicts = |at: usize, s: &PipelineSettings| thumbnails::depicted(&support, &print(at)).is_some_and(|held| thumbnails::current(&held, s));
    let open = |at: usize| {
        w.global::<Library>().invoke_tile_opened(at as i32);
        let photo = common::spelt(&photos[at]);
        rig.until("the photo open", LIMIT, || ctl.state.borrow().open_path() == Some(photo.as_str()));
    };
    let balanced = |at: usize| {
        open(at);
        rig.until("its balance laid", LIMIT, || live().auto_balance_mode() == Some(Auto::Soft));
        assert!(!ctl.state.borrow().store().can_undo(), "it adds no step");
        live()
    };

    let first = balanced(0);
    assert!(!depicts(0, &first), "twin: its tile was drawn before its balance");
    open(1);
    rig.until("the photo left drawn again", LIMIT, || depicts(0, &first));
    rig.until("the next one's balance laid", LIMIT, || live().auto_balance_mode() == Some(Auto::Soft));

    // The app ending on a photo at rest keeps its tile; on one balanced since its tile was drawn, drops it.
    open(0);
    let rests = Instant::now();
    rig.until("the tiles at rest", LIMIT, || rests.elapsed() > thumbnails::REFRESH_DELAY + Duration::from_secs(1) && !ctl.state.borrow().drawing());
    let _ = shell.last_writes();
    assert!(depicts(0, &live()));
    // Walked past with a tile that shows it, a photo is owed no redraw, and the app ending at once keeps its tile.
    let landed = || ctl.state.borrow().thumbnails_landed();
    let (walked, before) = (live(), landed());
    open(1);
    let _ = shell.last_writes();
    assert!(depicts(0, &walked), "a tile that shows its photo outlives the end");
    rig.settle();
    assert_eq!(landed(), before, "and no redraw was asked of it");
    // The same of one left as soon as it opens, the redraw its opening schedules still to come.
    open(0);
    open(1);
    let _ = shell.last_writes();
    assert!(depicts(0, &walked), "a tile that shows its photo outlives the end");
    rig.settle();
    assert_eq!(landed(), before, "and no redraw was asked of it");
    let last = balanced(2);
    assert!(!depicts(2, &last) && thumbnails::is_held(&support, &print(2)));
    let _ = shell.last_writes();
    assert!(!thumbnails::is_held(&support, &print(2)) && thumbnails::is_held(&support, &print(0)));
}

/// A photo left while an older look of it is being drawn is drawn once more: an edit undone under its render, then a first
/// tile begun before the balance was laid.
pub(crate) fn a_photo_left_as_its_tile_is_drawn_ends_on_the_look_it_was_left_with() {
    let root = common::Root::new("tile-under-way");
    let (folder, support) = (root.scans(), root.support());
    let photos = prepared(&folder);
    let Some(app) = common::launch(root).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    app.read(&folder);
    let live = || ctl.state.borrow().store().settings().clone();
    let print = || ctl.state.borrow().fingerprint(&common::spelt(&photos[0])).expect("its print").to_string();
    let depicts = |s: &PipelineSettings| thumbnails::depicted(&support, &print()).is_some_and(|held| thumbnails::current(&held, s));
    let open = |at: usize| {
        w.global::<Library>().invoke_tile_opened(at as i32);
        let photo = common::spelt(&photos[at]);
        rig.until("the photo open", LIMIT, || ctl.state.borrow().open_path() == Some(photo.as_str()));
    };
    let drawn = || rig.until("every tile drawn", LIMIT, || ctl.state.borrow().loaded() >= photos.len() && !ctl.state.borrow().drawing());

    // Its balance read ahead as the next photo opens, its tile gone: the pass reads its settings, then waits to decode it.
    drawn();
    open(1);
    rig.until("the next one's balance laid", LIMIT, || live().auto_balance_mode() == Some(Auto::Soft));
    let rests = Instant::now();
    rig.until("the tiles at rest", LIMIT, || rests.elapsed() > thumbnails::REFRESH_DELAY + Duration::from_secs(1) && !ctl.state.borrow().drawing());
    // A render whose file already shows the photo is not counted: two are two looks.
    let renders = || thumbnails::DRAWN.load(Ordering::Relaxed);
    let before = renders();
    thumbnails::forget(&support, &print());
    ctl.state.borrow().forget_previews();
    let pass = oni_app::decode_gate::hold_for_roll();
    w.global::<Library>().invoke_tree_reload();
    rig.settle();
    open(0);
    rig.until("its balance laid", LIMIT, || live().auto_balance_mode() == Some(Auto::Soft));
    let balanced = live();
    open(1);
    assert!(!thumbnails::is_held(&support, &print()), "its first tile is still under way");
    drop(pass);
    rig.until("its first tile on the disk", LIMIT, || thumbnails::is_held(&support, &print()));
    rig.settle();
    drawn();
    assert!(depicts(&balanced), "a first tile begun before the balance is drawn again");
    assert_eq!(renders(), before + 2, "twin: the first showed the look before it");

    // Its edit's redraw reads the sidecar, then waits for its decode as the edit is undone.
    open(0);
    rig.until("its render", LIMIT, || ctl.state.borrow().placed().is_some());
    rig.settle();
    let before = renders();
    let redraw = oni_app::decode_gate::hold_for_roll();
    w.global::<oni_app::Store>().invoke_step(oni_app::fields::Field::Exposure.index(), 5);
    let edited = live();
    ctl.state.borrow().forget_previews();
    let asked = Instant::now();
    rig.until("its redraw under way", LIMIT, || ctl.state.borrow().drawing() && asked.elapsed() > thumbnails::REFRESH_DELAY + Duration::from_secs(1));
    ctl.act(oni_app::Act::Undo);
    assert!(live() == balanced && !thumbnails::current(&thumbnails::of_look(&edited), &balanced), "the edit undone, another look");
    open(1);
    assert!(depicts(&balanced), "the render under way has written nothing");
    drop(redraw);
    drawn();
    assert!(depicts(&balanced), "the render of the edit undone is drawn over");
    assert_eq!(renders(), before + 2, "twin: that render landed first");
}
