//! Space held beside a photo takes it in the hand: a drag pans, whatever lies on the canvas under it, and the hand goes
//! with the key, the canvas, the tool, the photo and the window's focus.

use oni_app::{Act, Canvas, Framing, Library, PanelState, PanelTab};
use slint::platform::WindowEvent;
use slint::{ComponentHandle, Model};

use crate::common;

pub(crate) fn space_pans_over_every_tool_and_never_sticks() {
    let root = common::Root::new("space-hand");
    let folder = root.scans();
    let names = ["A.tif", "B.tif"].map(|n| folder.join(n));
    for name in &names {
        common::plain_tiff(name, 1200, 900, 0.5);
    }
    common::prepared(&names);
    let Some(app) = common::launch(root).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    let (c, framing, panel) = (w.global::<Canvas>(), w.global::<Framing>(), w.global::<PanelState>());
    app.edit_first();
    let origin = { let f = w.global::<oni_app::Flight>(); (f.get_canvas_x(), f.get_canvas_y()) };
    let geometry = || ctl.state.borrow().store().settings().geometry;
    let view = || ctl.state.borrow().viewport();
    let zoomed = || {
        ctl.act(Act::Fit);
        (0..2).for_each(|_| ctl.act(Act::Larger));
        rig.settle();
    };
    // The same drag with Space and without: the first pans and moves no frame, the second is what it answers without.
    let panned = |what: &str, at: (f32, f32)| {
        let (was, frame) = (view(), geometry());
        common::space(rig, true);
        assert!(view() == was && c.get_space_held(), "{what}: Space alone moves nothing");
        common::drag(rig, w, at, (-24.0, -18.0));
        assert!(view().scale == was.scale && view().offset != was.offset, "{what}: the drag pans");
        assert!(geometry() == frame && c.get_space_held(), "{what}: no frame moves");
        common::space(rig, false);
        assert!(!c.get_space_held(), "{what}: let go with the key");
    };
    let middle = (origin.0 + c.get_width() / 2.0, origin.1 + c.get_height() / 2.0);

    zoomed();
    panned("no tool", middle);
    // The same with the keyboard on the photo itself.
    let photo = c.get_status();
    let on_photo = || common::focused_label(w) == photo.as_str();
    assert!(!on_photo(), "twin: the photos held it above");
    let reached = (0..120).any(|_| {
        oni_app::outside::keyed(w.window(), || w.invoke_refocus());
        rig.key("\t");
        on_photo()
    });
    assert!(reached, "Tab reaches the photo");
    panned("the photo holding the keyboard", middle);
    panel.set_tab(PanelTab::Details);
    rig.settle();
    panned("Details", middle);
    ctl.act(Act::Compare);
    rig.settle();
    let split = c.get_split();
    panned("Compare's line", middle);
    assert_eq!(c.get_split(), split, "the line stays");
    common::drag(rig, w, middle, (-24.0, 0.0));
    assert_ne!(c.get_split(), split, "twin: without Space the line follows");
    ctl.act(Act::Compare);

    // The crop's body and its left edge; twins: without Space each moves the frame and pans nothing.
    ctl.act(Act::Framing);
    if framing.get_armed() {
        framing.invoke_act(Act::WindowArm);
    }
    zoomed();
    assert!(c.get_cropping() && !c.get_window_shown());
    let crop = || (origin.0 + c.get_crop_x(), origin.1 + c.get_crop_y(), c.get_crop_width(), c.get_crop_height());
    let by = (c.get_crop_width() * 0.4, c.get_crop_height() * 0.4);
    for (corner, side) in [(1, 1.0), (4, -1.0)] {
        c.invoke_frame_grabbed(false, corner);
        c.invoke_frame_dragged(false, corner, by.0 * side, by.1 * side);
        c.invoke_frame_released(false);
        rig.settle();
    }
    let (x, y, wd, ht) = crop();
    panned("the crop", (x + wd / 2.0, y + ht / 2.0));
    zoomed();
    let (x, y, _, ht) = crop();
    println!("shot {}", rig.shot("space_hand_crop").display());
    panned("the crop's edge", (x, y + ht / 2.0));
    let (x, y, wd, ht) = crop();
    let (was, still) = (geometry(), view());
    common::drag(rig, w, (x + wd / 2.0, y + ht / 2.0), (-24.0, -18.0));
    assert!(geometry().crop != was.crop && view() == still, "twin: without Space the crop moves");
    framing.invoke_act(Act::ResetCrop);

    // The measuring window, on Color.
    panel.set_tab(PanelTab::Color);
    framing.invoke_act(Act::WindowArm);
    zoomed();
    assert!(c.get_window_shown() && !c.get_cropping());
    let window = || (origin.0 + c.get_window_x() + c.get_window_width() / 2.0, origin.1 + c.get_window_y() + c.get_window_height() / 2.0);
    panned("the measuring window", window());
    let (was, still) = (geometry(), view());
    common::drag(rig, w, window(), (-24.0, -18.0));
    assert!(geometry().measure_window != was.measure_window && view() == still, "twin: without Space the window moves");
    framing.invoke_act(Act::WindowArm);

    // The hand goes with the tool, the photo, the canvas and the window's focus, and a key repeating brings none back.
    let held = || {
        common::space(rig, true);
        assert!(c.get_space_held());
    };
    let gone = |what: &str| {
        rig.settle();
        assert!(!c.get_space_held(), "{what} lets go");
        rig.window.dispatch_event(WindowEvent::KeyPressRepeated { text: " ".into() });
        rig.pump();
        assert!(!c.get_space_held(), "{what}: the key repeating brings no hand back");
        common::space(rig, false);
    };
    held();
    ctl.act(Act::Correction);
    gone("a tool taken");
    held();
    ctl.act(Act::Correction);
    gone("a tool left");
    held();
    rig.key("\u{F703}");
    gone("the next photo");
    held();
    rig.window.dispatch_event(WindowEvent::WindowActiveChanged(false));
    rig.settle();
    assert!(!c.get_space_held(), "another window active lets go");
    rig.window.dispatch_event(WindowEvent::WindowActiveChanged(true));
    common::space(rig, false);
    held();
    ctl.act(Act::ToggleMode);
    gone("the gallery");

    // Twin: in the gallery Space takes nothing in the hand.
    common::space(rig, true);
    assert!(!c.get_space_held() && w.global::<Library>().get_tiles().row_count() > 0);
    common::space(rig, false);
}
