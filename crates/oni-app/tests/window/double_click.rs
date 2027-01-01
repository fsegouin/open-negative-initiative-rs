//! A double click on the canvas fits the photo from any zoom and shows its pixels from fitted, about the point clicked;
//! under a tool that takes the clicks, Space held gives it the same double click.

use oni_app::{Act, Canvas, Framing, PanelState, PanelTab, Scratches};
use slint::ComponentHandle;
use std::time::Duration;

use crate::common;

pub(crate) fn a_double_click_fits_from_any_zoom_and_space_gives_it_under_the_tools() {
    let root = common::Root::new("double-click");
    let photo = root.scans().join("A.tif");
    common::plain_tiff(&photo, 2400, 1800, 0.5);
    common::prepared(&[&photo]);
    let Some(app) = common::launch(root).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    let (c, framing, panel, t) = (w.global::<Canvas>(), w.global::<Framing>(), w.global::<PanelState>(), w.global::<Scratches>());
    app.edit_first();
    let origin = { let f = w.global::<oni_app::Flight>(); (f.get_canvas_x(), f.get_canvas_y()) };
    let settings = || ctl.state.borrow().store().settings().clone();
    let scale = || ctl.state.borrow().viewport().scale;
    // Two clicks as a hand makes them, apart from those before.
    let twice = |at: (f32, f32)| {
        std::thread::sleep(oni_app::system::double_click() + Duration::from_millis(50));
        (0..2).for_each(|_| common::click(rig, w, at));
        rig.settle();
    };
    let middle = (origin.0 + c.get_width() / 2.0, origin.1 + c.get_height() / 2.0);

    // The measuring window an opening may arm takes the clicks inside it.
    if framing.get_armed() {
        framing.invoke_act(Act::WindowArm);
    }
    assert!(!c.get_window_shown());
    for rungs in 1..=4 {
        ctl.act(Act::Fit);
        (0..rungs).for_each(|_| ctl.act(Act::Larger));
        let from = scale();
        assert!(from.is_some(), "twin: zoomed before the click");
        twice(middle);
        assert_eq!(scale(), None, "fitted from {from:?}");
    }
    // A click, then a pan from the same place at once: the zoom stays. Twin: two presses that do not travel fit it.
    (0..2).for_each(|_| ctl.act(Act::Larger));
    std::thread::sleep(oni_app::system::double_click() + Duration::from_millis(50));
    let (from, was) = (scale(), ctl.state.borrow().viewport().offset);
    common::click(rig, w, middle);
    common::drag(rig, w, middle, (-40.0, -30.0));
    assert!(from.is_some() && scale() == from && ctl.state.borrow().viewport().offset != was, "the pan keeps its zoom");
    twice(middle);
    assert_eq!(scale(), None);
    // Where the photo's point under the pointer lies, as shares of it.
    let aside = (middle.0 + c.get_width() * 0.2, middle.1 - c.get_height() * 0.15);
    let point = || {
        rig.settle();
        ((aside.0 - origin.0 - c.get_frame_x()) / c.get_frame_width(), (aside.1 - origin.1 - c.get_frame_y()) / c.get_frame_height())
    };
    let laid = || ctl.state.borrow().viewport().offset;
    let fitted = point();
    assert!((0.0..1.0).contains(&fitted.0) && (0.0..1.0).contains(&fitted.1), "on the photo: {fitted:?}");
    twice(aside);
    assert_eq!(scale(), Some(1.0));
    // Twin: clicked at the middle, the view lies elsewhere.
    let about = laid();
    assert!(about.0 < 0.0 && about.1 > 0.0, "the point clicked holds still: {about:?}");
    twice(middle);
    twice(middle);
    assert_eq!((scale(), laid()), (Some(1.0), (0.0, 0.0)));
    twice(middle);

    // Under each tool, Space held: fitted to 100 % and back, nothing laid.
    let under_space = |what: &str| {
        ctl.act(Act::Fit);
        rig.settle();
        let was = settings();
        common::space(rig, true);
        twice(middle);
        assert_eq!(scale(), Some(1.0), "{what}: its pixels");
        twice(middle);
        assert_eq!(scale(), None, "{what}: fitted");
        common::space(rig, false);
        assert!(settings() == was, "{what}: nothing laid nor moved");
    };
    ctl.act(Act::Scratches);
    t.invoke_kind_picked(1);
    rig.settle();
    let note = t.get_note();
    under_space("Scratches");
    assert_eq!((t.get_note(), t.get_found()), (note.clone(), false), "nothing sought");
    twice(middle);
    rig.until("the click answered", Duration::from_secs(60), || t.get_note() != note && !t.get_note().starts_with("Looking"));
    assert_eq!(scale(), None, "twin: without Space the tool takes the clicks");

    ctl.act(Act::Correction);
    rig.settle();
    under_space("De-dust");
    twice(middle);
    assert!(scale().is_none() && !settings().corrections.is_empty(), "twin: without Space the brush paints");

    ctl.act(Act::Framing);
    if framing.get_armed() {
        framing.invoke_act(Act::WindowArm);
    }
    under_space("the crop");
    twice(middle);
    assert_eq!(scale(), None, "twin: without Space the frame takes the clicks");
    panel.set_tab(PanelTab::Color);
    framing.invoke_act(Act::WindowArm);
    rig.settle();
    assert!(c.get_window_shown());
    under_space("the measuring window");
    framing.invoke_act(Act::WindowArm);

    panel.invoke_base_arm_toggled();
    rig.settle();
    assert!(c.get_picking_base());
    under_space("the film base's pick");
    assert!(c.get_picking_base(), "still armed");
    twice(middle);
    assert!(!c.get_picking_base(), "twin: without Space the click picks");
}
