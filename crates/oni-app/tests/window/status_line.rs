//! The status bar at the smallest window: the photo's line keeps its words, and the hint beside it, the development
//! pause's, is laid whole or not at all.

use i_slint_backend_testing::AccessibleRole as Role;
use oni_app::{Help, Library};
use oni_i18n::{Language, tr};
use slint::{ComponentHandle, PhysicalSize};

use crate::common;
use crate::mode_header::{titles, whole};

/// What the photo's line keeps at least, in points.
const LEAST: f32 = 160.0;

pub(crate) fn the_photo_s_line_keeps_its_words_and_the_pause_shows_whole_or_not_at_all() {
    let root = common::Root::new("status-line");
    let folder = root.scans();
    common::plain_tiff(&folder.join("A.tif"), 96, 64, 0.6);
    common::plain_tiff(&folder.join("B, the second frame of a roll scanned at the end of the summer.tif"), 96, 64, 0.6);
    let Some(app) = common::launch(root).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let w = &shell.window;
    app.read(&folder);
    w.global::<Library>().invoke_tile_clicked(0, false, false);
    rig.settle();
    for language in Language::ALL {
        common::speak(w, language);
        // Its own days are the calendar's: the line is laid by hand, as on one of them.
        let pause = tr("Development and new features are paused from Dec 15 to Jan 15.");
        w.global::<Help>().set_pause_line(pause.into());
        for (size, name) in [((1100, 680), "smallest"), ((1440, 900), "usual"), ((2000, 1100), "wide")] {
            rig.window.set_size(PhysicalSize::new(size.0, size.1));
            rig.settle();
            println!("shot {}", rig.shot(&format!("status-{}-{name}", language.key())).display());
            let line = titles(w, &w.global::<Library>().get_status(), 0.0);
            assert!(line.len() == 1 && whole(line[0]), "{language:?} {name}: the photo's line cut, {line:?}");
            let hint = titles(w, pause, 0.0);
            assert!(hint.iter().all(|h| whole(*h) && h.0.x >= line[0].0.x + line[0].0.width), "{language:?} {name}: the pause's line cut or over the photo's, {hint:?}");
            // Twin: it is said wherever it fits.
            assert!(name != "wide" || hint.len() == 1, "{language:?}: no pause's line on a wide window");
            assert_eq!(hint.len(), common::placed(w, Role::Text, pause).len(), "read by assistive tools as shown");
        }
    }

    // A name longer than its least width gives way to the hint down to that width, never under it.
    w.global::<Library>().invoke_tile_clicked(1, false, false);
    let (pause, name) = (w.global::<Help>().get_pause_line(), w.global::<Library>().get_status());
    let mut hinted = Vec::new();
    for width in (1100..1500).step_by(20) {
        rig.window.set_size(PhysicalSize::new(width, 680));
        rig.settle();
        let (line, hint) = (titles(w, &name, 0.0), titles(w, &pause, 0.0));
        assert!(line.len() == 1 && line[0].1 > LEAST && line[0].0.width + 0.5 >= LEAST, "{width}: the name under its least width, {line:?}");
        assert!(hint.iter().all(|h| whole(*h)), "{width}: the pause's line cut, {hint:?}");
        hinted.push(hint.len());
    }
    assert!(hinted.first() == Some(&0) && hinted.last() == Some(&1), "twin: laid once there is room, {hinted:?}");
}
