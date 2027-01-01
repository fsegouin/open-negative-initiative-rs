//! The clear film of a black and white roll with no film base, picked in Scratches: it serves the whole roll, changes
//! no pixel and no balance, and its one step is undone.

use i_slint_backend_testing::AccessibleRole as Role;
use oni_app::{Act, Canvas, Library, Navigator, PanelState, PanelTab, Scratches};
use oni_settings::frame::RollReference;
use oni_settings::sidecar::{self, WriteOptions};
use oni_settings::{ConversionMode, Id, PipelineSettings, SourceEncoding};
use slint::{ComponentHandle, Model};
use std::time::Duration;

use crate::common;
use crate::freshness::{row_titles, told};
use crate::scratches::{HIGH, WIDE, film_above, row};

/// The rows of bare film along the scan's foot.
const CLEAR: u32 = 90;

pub(crate) fn a_black_and_white_roll_with_no_base_picks_its_clear_film_in_the_tool_alone() {
    let root = common::Root::new("scratch-film");
    let (folder, caches) = (root.scans(), root.caches());
    let roll = RollReference { id: Id::new(), stops: [0.0; 3], black: [0.15; 3], white: [0.7; 3], base: None, median: None, awaiting_base: false, camera_channels: false };
    let rest = PipelineSettings::rest(ConversionMode::Monochrome, false);
    let settings = PipelineSettings { source_encoding: Some(SourceEncoding::Linear), ..oni_core::balance::written(&roll, &rest) };
    // Three channels apart, as a scanner's are: one grey for the three would be wrong on two of them.
    let base = [0.5, 0.4, 0.3];
    for name in ["A.tif", "B.tif"] {
        film_above(&folder.join(name), base, WIDE, CLEAR);
        sidecar::write(&settings, &folder.join(name), WriteOptions::default()).unwrap();
    }
    // SAFETY: set before any thread of this process reads it; the patches land in the check's own folder.
    unsafe { std::env::set_var("ONI_CACHES", &caches) };
    let Some(app) = common::launch(root).show() else { return };
    app.lays_patches();
    let common::App { rig, shell, .. } = &app;
    let ctl = shell.ctl.clone();
    let w = &shell.window;
    let (lib, c, t) = (w.global::<Library>(), w.global::<Canvas>(), w.global::<Scratches>());
    app.read(&folder);
    let open = |tile: i32| {
        lib.invoke_tile_clicked(tile, false, false);
        lib.invoke_tile_clicked(tile, false, false);
        rig.until("the photo on the canvas", Duration::from_secs(120), || ctl.state.borrow().placed().is_some());
        rig.settle();
        ctl.act(Act::Scratches);
        rig.settle();
    };
    let saved = || ctl.state.borrow().store().settings().clone();
    let on_disk = |name: &str| sidecar::read(&folder.join(name), false).unwrap().settings;
    let tool = || w.global::<PanelState>().get_tab() == PanelTab::Scratches;
    let corner = (w.global::<oni_app::Flight>().get_canvas_x(), w.global::<oni_app::Flight>().get_canvas_y());
    let click = |x: f64, y: f64| {
        let (px, py, pw, ph) = (c.get_picture_x(), c.get_picture_y(), c.get_picture_width(), c.get_picture_height());
        common::click(rig, w, (corner.0 + px + pw * (x / f64::from(WIDE)) as f32, corner.1 + py + ph * (y / f64::from(HIGH)) as f32));
    };
    let key = || common::click(rig, w, common::the(w, Role::Button, "PICK CLEAR FILM").middle());
    let pixels = || c.get_frame().to_rgba8().expect("a photo on the canvas").as_bytes().to_vec();
    let clear = f64::from(HIGH - CLEAR / 2);

    // How far a picture stands from another: its worst value and its mean, each render's dither being its own.
    let off = |a: &[u8], b: &[u8]| {
        let mean = |v: &[u8]| v.iter().map(|x| f64::from(*x)).sum::<f64>() / v.len() as f64;
        (a.iter().zip(b).map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0), (mean(a) - mean(b)).abs())
    };
    let dithered = |a: &[u8], b: &[u8]| a.len() == b.len() && off(a, b).0 <= 2 && off(a, b).1 < 0.02;

    open(0);
    let (before, neighbour, seen) = (saved(), on_disk("B.tif"), pixels());
    assert!(t.get_film_asked() && !t.get_film_picked() && t.get_note().contains("clear film"), "{}", t.get_note());
    click(700.0, row(700.0));
    rig.settle();
    assert!(!t.get_found() && saved() == before, "no clear film, nothing looked for");

    // Escape lets the armed pick go and stays in the tool.
    key();
    assert!(t.get_film_armed());
    // Space held, the photo is in the hand over the pick, which stays armed; the plain click further down picks.
    (0..3).for_each(|_| ctl.act(Act::Larger));
    rig.settle();
    let offset = || ctl.state.borrow().viewport().offset;
    let still = offset();
    common::space(rig, true);
    common::drag(rig, w, (corner.0 + c.get_width() / 2.0, corner.1 + c.get_height() / 2.0), (-40.0, 30.0));
    assert!(offset() != still && c.get_space_held() && !c.get_loupe_shown(), "the drag pans, its loupe away");
    common::space(rig, false);
    rig.settle();
    assert!(t.get_film_armed() && !t.get_film_picked() && saved() == before, "nothing picked under Space");
    ctl.act(Act::Fit);
    rig.settle();
    rig.key("\u{1b}");
    assert!(!t.get_film_armed() && tool() && saved() == before);

    // Twin: the smallest Exposure step is more than the dither, and undone it is no more.
    w.global::<oni_app::Store>().invoke_step(oni_app::fields::Field::Exposure.index(), 1);
    rig.until("the step on the photo", Duration::from_secs(30), || !dithered(&pixels(), &seen));
    ctl.act(Act::Undo);
    rig.until("the step undone", Duration::from_secs(30), || dithered(&pixels(), &seen));
    assert_eq!(saved(), before);

    // Armed from the keyboard.
    let on_key = || {
        for _ in 0..120 {
            rig.key("\t");
            if common::focused_label(w) == "PICK CLEAR FILM" {
                break;
            }
        }
        assert!(common::focused_label(w) == "PICK CLEAR FILM" && !w.get_keys_focused());
    };
    on_key();
    rig.key(" ");
    assert!(t.get_film_armed());
    rig.settle();
    println!("shot {}", rig.shot("scratch_film_armed").display());
    click(700.0, clear);
    rig.until("the clear film picked", Duration::from_secs(60), || t.get_film_picked());
    assert!(w.get_keys_focused(), "the click on the photo gave it the keyboard before the key moved under REPAIR");
    let light = saved().clear_film.expect("the clear film's light");
    assert!(light.iter().zip(base).all(|(l, b)| (l / b - 1.0).abs() < 0.03), "{light:?} for {base:?}");
    // Twin: one grey for the three channels would be off on two of them.
    let grey = light.iter().sum::<f32>() / 3.0;
    assert!(base.iter().filter(|b| (grey / **b - 1.0).abs() > 0.03).count() >= 2);
    rig.settle();
    rig.settle();
    println!("shot {}", rig.shot("scratch_film_picked").display());
    let without = |s: PipelineSettings| PipelineSettings { clear_film: None, ..s };
    assert_eq!(without(saved()), before, "nothing else changed");
    assert!(dithered(&pixels(), &seen), "no pixel moved past the dither: {:?}", off(&pixels(), &seen));
    rig.until("the next photo's pick on the disk", Duration::from_secs(30), || on_disk("B.tif").clear_film.is_some());
    assert_eq!((on_disk("B.tif").clear_film, without(on_disk("B.tif"))), (Some(light), neighbour), "the roll's other photo: its pick alone");

    // The scratch is found and repaired, its base the pick's.
    click(700.0, row(700.0));
    rig.until("the scratch found", Duration::from_secs(60), || t.get_found());
    common::click(rig, w, common::the(w, Role::Button, "REPAIR").middle());
    rig.until("its patches", Duration::from_secs(60), || t.get_rows().row_count() == 1 && t.get_rows().iter().all(|r| !r.pending && !r.failed));
    assert_eq!(saved().scratches[0].base, light);
    rig.until("the repair on the photo", Duration::from_secs(30), || off(&pixels(), &seen).0 > 20);

    // Each is a step of its own: the repair undone, then the pick.
    ctl.act(Act::Undo);
    assert_eq!((saved().scratches.len(), saved().clear_film), (0, Some(light)));
    on_key();
    ctl.act(Act::Undo);
    rig.until("the pick undone", Duration::from_secs(30), || !t.get_film_picked());
    // The key moved back over REPAIR with the keyboard on it: the next key pressed finds the photo's.
    rig.settle();
    assert!(!w.get_keys_focused());
    oni_app::outside::keyed(w.window(), || w.invoke_refocus());
    assert!(w.get_keys_focused());
    assert_eq!(saved(), before);
    ctl.act(Act::Redo);
    rig.until("the pick again", Duration::from_secs(30), || t.get_film_picked());

    // The next photo asks for no pick of its own.
    ctl.act(Act::ToggleMode);
    std::thread::sleep(oni_app::system::double_click() + Duration::from_millis(50));
    open(1);
    assert!(t.get_film_picked() && saved().clear_film == Some(light));
    click(700.0, row(700.0));
    rig.until("the next photo's scratch found", Duration::from_secs(60), || t.get_found());
    common::click(rig, w, common::the(w, Role::Button, "REPAIR").middle());
    rig.until("its patches", Duration::from_secs(60), || t.get_rows().row_count() == 1 && t.get_rows().iter().all(|r| !r.pending && !r.failed));
    rig.until("the disk at rest", Duration::from_secs(30), || !ctl.state.borrow().store().deferring());
    read_by_another_encoding(&app, light);
}

/// The file read by another encoding, with the clear film `light` picked and a scratch repaired: the change shows at once
/// and the film's light on it joins its step, a hand's edits meanwhile kept.
fn read_by_another_encoding(app: &common::App, light: [f32; 3]) {
    let common::App { rig, shell, .. } = app;
    let (ctl, panel) = (shell.ctl.clone(), shell.window.global::<PanelState>());
    let limit = Duration::from_secs(60);
    let saved = || ctl.state.borrow().store().settings().clone();
    let held = saved();
    let elsewhere = |a: [f32; 3]| a.iter().zip(light).any(|(a, b)| (a / b - 1.0).abs() > 0.1);

    panel.invoke_encoding_reset();
    assert_eq!((saved().source_encoding, saved().clear_film), (None, None), "shown at once, its film not read yet");
    rig.until("the film read again", limit, || saved().clear_film.is_some());
    let again = saved();
    // Twin: the light kept as it was would be the other decode's.
    assert!(elsewhere(again.clear_film.unwrap()), "{:?} for {light:?}", again.clear_film);
    assert_eq!((again.scratches[0].base, again.scratches[0].reading), (again.clear_film.unwrap(), Some(again.film_reading())));
    assert_eq!(again.scratches[0].path, held.scratches[0].path);
    ctl.act(Act::Undo);
    assert_eq!(saved(), held, "one step takes back the reading, the film and the repair");
    rig.until("the disk at rest", limit, || !ctl.state.borrow().store().deferring());

    // An edit made while the film is read stays, and so does the change.
    panel.invoke_encoding_reset();
    shell.window.global::<oni_app::Store>().invoke_step(oni_app::fields::Field::Exposure.index(), 1);
    let exposed = saved().print.exposure;
    assert!(exposed != held.print.exposure && saved().clear_film.is_none());
    rig.until("the film read behind the edit", limit, || saved().clear_film.is_some());
    assert_eq!((saved().source_encoding, saved().print.exposure), (None, exposed));
    assert!(saved().scratches[0].base == saved().clear_film.unwrap() && elsewhere(saved().scratches[0].base));
    rig.until("the disk at rest", limit, || !ctl.state.borrow().store().deferring());

    // Turned back before the film is read, the photo takes the light it held there.
    let there = saved();
    panel.invoke_encoding_picked(1);
    assert_eq!((saved().source_encoding, saved().clear_film), (Some(SourceEncoding::Linear), None));
    panel.invoke_encoding_reset();
    assert_eq!(saved(), there);
    rig.settle();
    assert_eq!(saved(), there, "the read left behind lands nothing");
}

/// The folder renamed before the film's light is read: the light goes where the photo now lies.
pub(crate) fn a_clear_film_read_behind_a_rename_reaches_the_photo_where_it_now_lies() {
    let root = common::Root::new("scratch-film-renamed").canonical();
    let folder = root.scans();
    let light = [0.5, 0.4, 0.3];
    // On no roll, whose writes under way would refuse the rename.
    let rest = PipelineSettings::rest(ConversionMode::Monochrome, false);
    let settings = PipelineSettings { source_encoding: Some(SourceEncoding::Linear), clear_film: Some(light), ..rest };
    film_above(&folder.join("A.tif"), light, WIDE, CLEAR);
    sidecar::write(&settings, &folder.join("A.tif"), WriteOptions::default()).unwrap();
    let Some(app) = common::launch(root).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, panel, n) = (shell.ctl.clone(), shell.window.global::<PanelState>(), shell.window.global::<Navigator>());
    app.edit_first();
    rig.settle();
    let at = || row_titles(shell).iter().position(|t| t == "Scans").unwrap_or_else(|| panic!("{:?}", row_titles(shell))) as i32;
    assert!(n.invoke_row_menu(at()));
    let item = n.get_menu_lines().iter().position(|l| l.text == "Rename…").expect("Rename… in the menu");
    n.invoke_menu_chosen(item as i32);
    rig.pump();
    // Nothing is pumped from here to the rename, so the light lands once the move runs.
    panel.invoke_encoding_reset();
    assert_eq!(ctl.state.borrow().store().settings().clear_film, None);
    n.invoke_rename_committed(at(), "Roll".into());
    assert_eq!(told(shell), "", "the rename is not refused");
    let limit = Duration::from_secs(60);
    let photo = app.root.join("Roll/A.tif");
    rig.until("the folder renamed", limit, || photo.exists());
    let stored = || sidecar::read(&photo, false).unwrap().settings;
    rig.until("the film read where the photo lies", limit, || stored().clear_film.is_some());
    let read = stored();
    // Twin: the light kept as it was would be the other decode's.
    assert!(read.source_encoding.is_none() && read.clear_film.unwrap().iter().zip(light).any(|(a, b)| (a / b - 1.0).abs() > 0.1));
    assert!(!folder.exists(), "nothing is written back under the name it left");
}
