//! The Scratches panel at the smallest window, on a cropped photo of a roll with no film base: its titles whole, and REPAIR
//! with whatever the tool says under it in view, in each language the interface reads.

use i_slint_backend_testing::AccessibleRole as Role;
use oni_app::{Act, Canvas, Library, PanelState, PanelTab, ScratchRow, Scratches};
use oni_fixtures::hair::{Film, film, hair};
use oni_i18n::{Language, tr};
use oni_settings::cg::{Point, Rect};
use oni_settings::frame::{Geometry, Scratch};
use oni_settings::sidecar::{self, WriteOptions};
use oni_settings::{PipelineSettings, SourceEncoding};
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, ModelRc, PhysicalSize, VecModel};
use std::time::Duration;

use crate::common::{self, Placed};
use crate::hairs::{LIMIT, SIZE, write};
use crate::mode_header::{titles, whole};
use crate::scratches::{HIGH, WIDE, negative, row};

const WINDOW: (u32, u32) = (1100, 680);
/// Where the panel starts.
const LEFT: f32 = WINDOW.0 as f32 - 340.0;
const BASE: [f32; 3] = [0.5, 0.4, 0.3];

/// Everything Hair says under REPAIR.
const NOTES: [&str; 14] = [
    "Click a hair or a fine line on the photo.",
    "Looking for a hair there…",
    "Check that the lines follow a mark on the film, not a detail of the picture, then repair it. If it goes on, click further along it.",
    "Part of this hair blocks nearly all the light. Repair leaves that part as it is: paint over it in De-dust.",
    "The part that blocks nearly all the light is still there. Paint over it in De-dust.",
    "Nothing joins that point to the hair. Click closer to its end.",
    "No more of this hair can be given back from there, and the lines stay as they were. Repair what they hold, then paint over the rest in De-dust.",
    "The hair there is too short, too dense or too wide to repair: paint over it in De-dust. The lines stay on the one found before.",
    "This hair is too short to be measured. Paint over it in De-dust.",
    "This hair is too dense or too wide to see the film through. Paint over it in De-dust.",
    "No hair or line was found there. Click right on it, click a second point along it, or raise Sensitivity.",
    "No hair or line was found there, even at full Sensitivity. Click right on it, or click a second point along it.",
    "This hair is already repaired.",
    "Hairs are looked for at full size, and this photo could not be read at that size.",
];

/// What Scratch says where it finds none, which points a light line to Hair.
const SCRATCH_NOTES: [&str; 2] = [
    "No scratch was found there. Click right on it, or raise Sensitivity. If the line is light, pick Hair.",
    "No scratch was found there, even at full Sensitivity. Click right on it. If the line is light, pick Hair.",
];

fn cropped(s: PipelineSettings) -> PipelineSettings {
    PipelineSettings { source_encoding: Some(SourceEncoding::Linear), geometry: Geometry { crop: Rect::new(0.1, 0.1, 0.8, 0.8), ..Geometry::default() }, ..s }
}

fn within(one: &Placed) -> bool {
    one.y >= 0.0 && one.y + one.height <= WINDOW.1 as f32
}

/// The film with a picture on it: rows of dark and light strokes that cross the hair's way.
fn busy(film: Film) -> Film {
    let stroke = |i: usize| {
        let (x, y) = ((i % SIZE.0) as f64, (i / SIZE.0) as f64);
        0.35 * ((x + 0.6 * y) / 11.0).sin() + 0.25 * ((x * 0.4 - y) / 17.0 + (x / 60.0).sin()).sin()
    };
    Film { size: film.size, log: film.log.iter().enumerate().map(|(i, v)| v.map(|v| v + stroke(i))).collect() }
}

pub(crate) fn both_sides_of_scratches_fit_the_smallest_window_in_every_language() {
    let root = common::Root::new("hairs-panel");
    let folder = root.scans();
    let path = hair((560.0, 330.0), 0.4);
    write(&busy(film(SIZE, 31)).under(&path, |_| 0.9), &folder.join("A.tif"));
    let line = |down: f64| path.iter().step_by(12).map(|p| Point::new(p.0 / SIZE.0 as f64, (p.1 + down) / SIZE.1 as f64)).collect::<Vec<_>>();
    let along = |y: f64| Scratch::new(vec![Point::new(0.0, y), Point::new(1.0, y)], BASE);
    let kept = vec![along(0.2), Scratch::hair(line(200.0)), Scratch::hair(line(-120.0)), along(0.85)];
    sidecar::write(&cropped(PipelineSettings { scratches: kept, ..negative(None) }), &folder.join("A.tif"), WriteOptions::default()).unwrap();
    crate::scratches::film(&folder.join("B.tif"), BASE, WIDE);
    sidecar::write(&cropped(PipelineSettings { clear_film: Some(BASE), ..negative(None) }), &folder.join("B.tif"), WriteOptions::default()).unwrap();
    // SAFETY: set before any thread of this process reads it; the patches land in the check's own folder.
    unsafe { std::env::set_var("ONI_CACHES", root.caches()) };
    let Some(app) = common::launch(root).size(WINDOW.0, WINDOW.1).show() else { return };
    app.lays_patches();
    let common::App { rig, shell, .. } = &app;
    let (w, ctl) = (&shell.window, shell.ctl.clone());
    let (lib, c, t) = (w.global::<Library>(), w.global::<Canvas>(), w.global::<Scratches>());
    app.read(&folder);
    let open = |tile: i32| {
        lib.invoke_tile_clicked(tile, false, false);
        lib.invoke_tile_clicked(tile, false, false);
        rig.until("the photo on the canvas", Duration::from_secs(120), || ctl.state.borrow().placed().is_some());
        rig.settle();
        ctl.act(Act::Scratches);
        rig.settle();
        assert_eq!(w.global::<PanelState>().get_tab(), PanelTab::Scratches);
    };
    let click = |x: f64, y: f64| {
        let at = |from: f32, wide: f32, share: f64| from + wide * share as f32;
        c.invoke_scratch_clicked(at(c.get_picture_x(), c.get_picture_width(), x), at(c.get_picture_y(), c.get_picture_height(), y));
        rig.until("the line followed", LIMIT, || t.get_found());
        rig.settle();
    };
    let shot = |name: &str| println!("shot {}", rig.shot(&format!("hairs_panel_{name}")).display());
    // REPAIR, and what the tool says under it.
    let in_view = |what: &str| {
        let note = t.get_note();
        let (key, said) = (common::placed(w, Role::Button, tr("REPAIR")), titles(w, &note, LEFT));
        assert!(key.len() == 1 && said.len() == 1, "{what}: {} and {}", key.len(), said.len());
        assert!(within(&key[0]) && within(&said[0].0), "{what}: {:?} {:?}", key[0], said[0].0);
        // Twin: the same note a clear film's section lower is past the window's foot.
        let said = &said[0].0;
        assert!(!within(&Placed { x: said.x, y: said.y + 160.0, width: said.width, height: said.height }), "{what}");
    };

    open(0);
    let mut read = 0;
    for language in [Language::French, Language::Spanish, Language::English] {
        common::speak(w, language);
        rig.settle();
        assert!(!common::placed(w, Role::Button, tr("EXPORT")).is_empty(), "{language:?}: the interface is not translated");
        read += 1;
        let key = language.key();
        // Before its pick, the clear film a scratch is measured against is asked for first.
        t.invoke_kind_picked(0);
        rig.settle();
        let (film, repair) = (titles(w, tr("Clear Film"), LEFT), titles(w, tr("Long Scratches"), LEFT));
        assert!(film[0].0.y < repair[0].0.y, "{language:?}: {film:?} {repair:?}");
        for (kind, name, title) in [(0, "scratch", "Long Scratches"), (1, "hair", "Hairs")] {
            t.invoke_kind_picked(kind);
            rig.settle();
            for text in ["Defect", title, "Sensitivity", "Scratch", "Hair"] {
                let laid = titles(w, tr(text), LEFT);
                assert!(!laid.is_empty() && laid.iter().all(|one| whole(*one)), "{language:?}: {text} is cut: {laid:?}");
            }
            shot(&format!("{name}-{key}"));
        }
        assert!(t.get_uncropped(), "the crop's own line stands in the section");
        for (i, note) in NOTES.iter().enumerate() {
            assert!(language == Language::English || tr(note) != *note, "{note} reads as a text of the tool");
            t.set_note(tr(note).into());
            rig.pump();
            rig.drawn();
            in_view(&format!("{language:?}: {note}"));
            shot(&format!("note{:02}-{key}", i + 1));
        }
        let p = path[60];
        click(p.0 / SIZE.0 as f64, p.1 / SIZE.1 as f64);
        in_view(&format!("{language:?}: a hair followed"));
        shot(&format!("found-{key}"));
        // Twin: a title longer than the panel is caught cut.
        let (laid, wanted) = titles(w, tr("Hairs"), LEFT)[0];
        assert!(!whole((laid, wanted + 400.0)));
    }
    assert!(read > 0);

    // The switch under the pointer, then holding the keyboard.
    let tab = common::the(w, Role::Tab, "Scratch").middle();
    rig.window.dispatch_event(WindowEvent::PointerMoved { position: slint::LogicalPosition::new(tab.0, tab.1) });
    rig.settle();
    shot("switch_hovered");
    common::click(rig, w, common::the(w, Role::Tab, "Hair").middle());
    rig.window.dispatch_event(WindowEvent::PointerMoved { position: slint::LogicalPosition::new(LEFT + 20.0, 300.0) });
    // The slider names itself to the keyboard; back from it, the switch answers the arrows.
    for _ in 0..80 {
        rig.key("\t");
        if common::focused_label(w) == "Sensitivity" {
            break;
        }
    }
    assert_eq!((common::focused_label(w).as_str(), t.get_kind()), ("Sensitivity", 1));
    for _ in 0..6 {
        rig.chord(Key::Shift, "\t");
        rig.key(&slint::SharedString::from(Key::LeftArrow));
        if t.get_kind() == 0 {
            break;
        }
    }
    assert_eq!(t.get_kind(), 0, "the arrows pick a side");
    rig.key(&slint::SharedString::from(Key::RightArrow));
    rig.settle();
    assert_eq!(t.get_kind(), 1);
    shot("switch_focused");
    // A screen reader presses a side as it presses a button.
    let tab = i_slint_backend_testing::ElementHandle::find_by_accessible_label(w, "Scratch").find(|e| e.accessible_role() == Some(Role::Tab));
    tab.expect("the Scratch tab").invoke_accessible_default_action();
    rig.settle();
    assert_eq!(t.get_kind(), 0, "the tab answers its default action");
    t.invoke_kind_picked(1);
    rig.settle();

    // The list with both kinds, one repair under way and one that failed, in a window tall enough to show it.
    rig.window.set_size(PhysicalSize::new(WINDOW.0, 940));
    let one = |label: &str, pending, failed| ScratchRow { label: label.into(), pending, failed };
    rig.until("the repairs made", LIMIT, || slint::Model::iter(&t.get_rows()).all(|r| r.failed || !r.pending));
    rig.settle();
    shot("rows");
    t.set_rows(ModelRc::new(VecModel::from(vec![one("Scratch 1", false, false), one("Hair 1", true, false), one("Hair 2", false, true), one("Scratch 2", false, false)])));
    rig.settle();
    shot("rows_pending_failed");
    rig.window.set_size(PhysicalSize::new(WINDOW.0, WINDOW.1));
    rig.settle();

    // Scratch, its clear film picked and a line found: the repair still in view, the pick under it.
    ctl.act(Act::ToggleMode);
    std::thread::sleep(oni_app::system::double_click() + Duration::from_millis(50));
    open(1);
    t.invoke_kind_picked(0);
    rig.settle();
    assert!(t.get_film_asked() && t.get_film_picked());
    in_view("the clear film picked");
    click(700.0 / f64::from(WIDE), row(700.0) / f64::from(HIGH));
    in_view("a scratch found");
    let (repair, film) = (common::the(w, Role::Button, "REPAIR"), titles(w, "Clear Film", LEFT));
    assert!(film.iter().all(|one| one.0.y > repair.y), "{film:?}");
    shot("scratch_film_picked_found");

    // What Scratch says where it finds none, and the two helps that tell which side a line goes in.
    for language in [Language::French, Language::Spanish, Language::English] {
        common::speak(w, language);
        rig.settle();
        let key = language.key();
        t.invoke_kind_picked(0);
        rig.settle();
        for (i, note) in SCRATCH_NOTES.iter().enumerate() {
            assert!(language == Language::English || tr(note) != *note, "{note} reads as a text of the tool");
            t.set_note(tr(note).into());
            rig.pump();
            rig.drawn();
            in_view(&format!("{language:?}: {note}"));
            shot(&format!("scratch_note{}-{key}", i + 1));
        }
        t.invoke_kind_picked(1);
        rig.settle();
        for (title, name) in [("Defect", "defect"), ("Hairs", "hairs")] {
            let label = tr("Help on {}").replace("{}", tr(title));
            common::click(rig, w, common::the(w, Role::Button, &label).middle());
            rig.settle();
            let card = common::the(w, Role::Groupbox, &label);
            assert!(within(&card), "{language:?}: {title}'s help is cut: {card:?}");
            shot(&format!("help_{name}-{key}"));
        }
    }
}
