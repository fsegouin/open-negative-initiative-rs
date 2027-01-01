//! De-dust's brush under a scroll with Shift held: its ring and its slider follow, the photo stays where it
//! is, the size is kept once the scroll rests, and a stroke being painted keeps its own.

use oni_app::preferences::{self, Preferences};
use oni_app::viewport::{Viewport, Wheel, note_wheel};
use oni_app::{Act, Canvas, Dedust, Library};
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model, SharedString};
use std::time::Duration;

use crate::common;

/// One scroll over the photo as the window hands it over, the platform's event noted first, `keys` held around it.
fn scroll(rig: &common::Rig, position: LogicalPosition, keys: &[Key], wheel: Wheel) {
    let held: Vec<SharedString> = keys.iter().map(|k| (*k).into()).collect();
    for text in held.iter().cloned() {
        rig.window.dispatch_event(WindowEvent::KeyPressed { text });
    }
    note_wheel(wheel);
    rig.window.dispatch_event(WindowEvent::PointerScrolled { position, delta_x: wheel.dx as f32, delta_y: wheel.dy as f32 });
    for text in held.into_iter().rev() {
        rig.window.dispatch_event(WindowEvent::KeyReleased { text });
    }
    rig.pump();
}

fn notches(dx: f64, dy: f64) -> Wheel {
    Wheel { dx, dy, precise: false }
}

fn points(dx: f64, dy: f64) -> Wheel {
    Wheel { dx, dy, precise: true }
}

pub(crate) fn a_scroll_with_shift_sizes_the_brush_and_leaves_the_photo_where_it_is() {
    let root = common::Root::new("dedust-brush");
    let (folder, support) = (root.scans(), root.support());
    for name in ["A.tif", "B.tif"] {
        common::plain_tiff(&folder.join(name), 1200, 900, 0.5);
    }
    common::prepared(&[folder.join("A.tif"), folder.join("B.tif")]);
    let Some(app) = common::launch(root).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let ctl = shell.ctl.clone();
    let w = &shell.window;
    let (c, d) = (w.global::<Canvas>(), w.global::<Dedust>());
    app.edit_first();
    ctl.act(Act::Correction);
    rig.settle();
    assert!(c.get_painting(), "De-dust paints");
    let over = LogicalPosition::new(w.get_panel_x() - c.get_width() / 2.0, 400.0);
    rig.window.dispatch_event(WindowEvent::PointerMoved { position: over });
    let brush = || ctl.state.borrow().brush();
    let view = || -> Viewport { ctl.state.borrow().viewport() };
    let kept = || Preferences::load(&support).value(preferences::BRUSH_RADIUS).and_then(|v| v.as_f64());

    // ⌘ and the wheel zoom, past the canvas so the photo has room to pan, and leave the brush.
    let (fitted, rest) = (view(), brush());
    for _ in 0..12 {
        scroll(rig, over, &[Key::Control], notches(0.0, 1.0));
    }
    assert!(view().scale > fitted.scale && brush() == rest, "⌘ zooms: {:?}", view());

    // Shift and the wheel, given across as macOS does or upright: larger, the ring and the slider with it.
    let (zoomed, ring, slider) = (view(), c.get_brush_diameter(), d.get_fraction());
    scroll(rig, over, &[Key::Shift], notches(1.0, 0.0));
    let across = brush();
    assert!(across > rest, "up across enlarges the brush: {across}");
    assert_eq!(kept(), None, "nothing kept while the scroll goes on");
    assert!(c.get_brush_diameter() > ring && d.get_fraction() > slider, "the ring and the slider follow at once");
    assert_eq!(d.get_readout().as_str(), format!("{across:.0} px"));
    scroll(rig, over, &[Key::Shift], notches(0.0, 1.0));
    assert!(brush() > across, "up enlarges it upright too");
    scroll(rig, over, &[Key::Shift], notches(-1.0, 0.0));
    scroll(rig, over, &[Key::Shift], notches(0.0, -1.0));
    assert!((brush() - rest).abs() < 1e-3, "down shrinks it back: {}", brush());
    // A touch surface, either axis.
    scroll(rig, over, &[Key::Shift], points(0.0, 40.0));
    scroll(rig, over, &[Key::Shift], points(40.0, 3.0));
    let size = brush();
    assert!(size > rest);
    assert_eq!(view(), zoomed, "the photo neither pans nor zooms");
    rig.until("the size kept", Duration::from_secs(5), || kept().is_some());
    assert!((kept().unwrap() - f64::from(size)).abs() < 1e-3, "{:?}", kept());

    // Twins: the same scroll without Shift pans, and with ⌘ beside Shift zooms, the brush left alone.
    scroll(rig, over, &[], points(0.0, 40.0));
    assert_ne!(view().offset, zoomed.offset, "a plain scroll pans");
    assert_eq!(view().scale, zoomed.scale);
    scroll(rig, over, &[Key::Control, Key::Shift], notches(-1.0, 0.0));
    assert!(view().scale < zoomed.scale, "⌘ wins over Shift");
    assert_eq!(brush(), size);

    // Space held, a drag pans and lays no correction; twin: let go, the same drag paints one.
    let laid = || ctl.state.borrow().store().settings().corrections.len();
    let (offset, middle) = (view().offset, (over.x, over.y));
    common::space(rig, true);
    common::drag(rig, w, middle, (0.0, -30.0));
    assert!(view().offset != offset && laid() == 0 && c.get_space_held());
    common::space(rig, false);
    // Shift still down from sizing the brush: Space is the hand all the same.
    let (offset, shift) = (view().offset, SharedString::from(Key::Shift));
    rig.window.dispatch_event(WindowEvent::KeyPressed { text: shift.clone() });
    common::space(rig, true);
    assert!(c.get_space_held(), "Shift and Space");
    common::drag(rig, w, middle, (0.0, 30.0));
    assert!(view().offset != offset && laid() == 0);
    common::space(rig, false);
    rig.window.dispatch_event(WindowEvent::KeyReleased { text: shift });
    let offset = view().offset;
    common::drag(rig, w, middle, (0.0, -30.0));
    assert_eq!((view().offset, laid()), (offset, 1), "twin: without Space the brush paints");
    ctl.act(Act::Undo);
    rig.settle();
    assert_eq!(laid(), 0);

    // A stroke under way keeps the size it began with, the photo still.
    let (at, still) = ((c.get_picture_x() + c.get_picture_width() / 2.0, c.get_picture_y() + c.get_picture_height() / 2.0), view());
    c.invoke_paint_start(at.0, at.1);
    c.invoke_paint_move(at.0 + 20.0, at.1);
    scroll(rig, over, &[Key::Shift], notches(0.0, 3.0));
    assert_eq!((brush(), view()), (size, still), "no size under a stroke");
    c.invoke_paint_end();
    let laid = ctl.state.borrow().store().settings().corrections.last().cloned().expect("a correction laid");
    assert_eq!(laid.radius, f64::from(size));
    scroll(rig, over, &[Key::Shift], notches(0.0, 3.0));
    let larger = brush();
    assert!(larger > size, "twin: the stroke ended, the scroll sizes the brush again");

    // Another photo opens outside De-dust, where Shift leaves the brush and the scroll its own; De-dust there
    // keeps the size.
    rig.until("the size kept again", Duration::from_secs(5), || kept().is_some_and(|k| (k - f64::from(larger)).abs() < 1e-3));
    let row = w.global::<Library>().get_rows().iter().position(|r| r.kind == 2 && r.title == "B").expect("B's row");
    w.global::<Library>().invoke_row_clicked(row as i32, false, false);
    rig.until("B on the canvas", Duration::from_secs(60), || ctl.state.borrow().open_path().is_some_and(|p| p.ends_with("B.tif")) && ctl.state.borrow().full_size().is_some());
    rig.settle();
    assert!(!c.get_painting());
    let before = view();
    scroll(rig, over, &[Key::Shift], notches(0.0, 1.0));
    assert_eq!(brush(), larger, "outside De-dust the brush stays");
    assert_ne!(view(), before, "and the wheel zooms as it does there");
    ctl.act(Act::Correction);
    rig.settle();
    assert!(c.get_painting() && d.get_readout().as_str() == format!("{larger:.0} px"), "the next photo keeps the brush: {}", d.get_readout());

    // The Sensitivity's own scroll, cut short by the brush's, is kept too.
    let faint = || Preferences::load(&support).value(preferences::DUST_SENSITIVITY).cloned();
    assert!(faint().is_none(), "twin: nothing kept before it is scrolled");
    assert!(d.invoke_sensitivity_scroll(40.0, 0.0, 200.0, false));
    scroll(rig, over, &[Key::Shift], notches(0.0, -1.0));
    rig.until("the Sensitivity kept", Duration::from_secs(5), || faint().is_some());
}
