//! The zoom, its ladder and the pan, as the wheel, the trackpad and a double click move them.

use super::*;

#[test]
fn another_photo_opens_fitted_unless_the_zoom_is_kept() {
    let zoomed = Viewport { scale: Some(1.0), offset: (120.0, -40.0) };
    let mut v = zoomed;
    v.next_photo(false);
    assert!(v.is_fitted() && v.offset == (0.0, 0.0));
    // Twin: kept, the zoom stays and only the centre returns.
    let mut v = zoomed;
    v.next_photo(true);
    assert_eq!(v, Viewport { scale: Some(1.0), offset: (0.0, 0.0) });
}

const RAW: Size = (8368.0, 5584.0);
const AWKWARD: Size = (3810.0, 2540.0);

#[test]
fn a_zoom_holds_the_pixel_under_the_pointer() {
    let view = (1801.0, 1201.0);
    let anchor = (1403.0, 907.0);
    let mut held = Viewport { scale: Some(0.5), offset: (120.0, -75.0) };
    let s0 = held.effective_scale(RAW, view);
    let c0 = Viewport::centre(view, held.offset);
    let grabbed = ((anchor.0 - c0.0) / s0, (anchor.1 - c0.1) / s0);
    held.zoom_by(1.7, anchor, RAW, view);
    let s1 = held.effective_scale(RAW, view);
    let c1 = Viewport::centre(view, held.offset);
    let landed = (c1.0 + grabbed.0 * s1, c1.1 + grabbed.1 * s1);
    assert!((landed.0 - anchor.0).abs() < 1e-6 && (landed.1 - anchor.1).abs() < 1e-6, "{landed:?}");
    // Twin: read bottom-origin, the same pixel walks off the pointer.
    let flipped_before = view.1 / 2.0 + 75.0;
    let flipped_after = view.1 / 2.0 - held.offset.1;
    let drift = (flipped_after + (anchor.1 - flipped_before) / s0 * s1 - anchor.1).abs();
    assert!(drift > 1.0, "{drift}");
}

#[test]
fn a_double_click_fits_from_any_zoom_and_shows_the_pixels_from_fitted() {
    let middle = (AWKWARD.0 / 2.0, AWKWARD.1 / 2.0);
    for scale in [0.02, 0.5, 1.0, 2.0, RANGE.1] {
        let mut zoomed = Viewport { scale: Some(scale), offset: (0.0, 0.0) };
        zoomed.pan((300.0, -200.0), RAW, AWKWARD);
        zoomed.toggle_fit(middle, RAW, AWKWARD);
        assert_eq!(zoomed, Viewport::default(), "from {scale}");
    }
    // From fitted, on 100 % and not an ulp beside it, the pixel under the pointer held.
    let at = (AWKWARD.0 * 0.7, AWKWARD.1 * 0.4);
    let under = |v: &Viewport| {
        let (s, c) = (v.effective_scale(RAW, AWKWARD), Viewport::centre(AWKWARD, v.offset));
        ((at.0 - c.0) / s, (at.1 - c.1) / s)
    };
    let apart = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).abs().max((a.1 - b.1).abs());
    let mut canvas = Viewport::default();
    canvas.toggle_fit(at, RAW, AWKWARD);
    assert_eq!(canvas.scale, Some(1.0));
    assert!(apart(under(&canvas), under(&Viewport::default())) < 1e-6);
    // Twins: the multiplied rung misses 1.0 on this window; zoomed about the centre, another pixel is under the pointer.
    let fitted = Viewport::default().effective_scale(RAW, AWKWARD);
    assert_ne!(fitted * (1.0 / fitted), 1.0);
    let mut centred = Viewport::default();
    centred.toggle_fit(middle, RAW, AWKWARD);
    assert!(apart(under(&centred), under(&Viewport::default())) > 100.0);
    // Fitted follows the window: resized, a double click still shows the pixels; twin: a scale left at the old fit fits.
    let wider = (AWKWARD.0 * 1.3, AWKWARD.1 * 1.3);
    let (mut resized, mut left) = (Viewport::default(), Viewport { scale: Some(fitted), offset: (0.0, 0.0) });
    resized.toggle_fit(middle, RAW, wider);
    left.toggle_fit(middle, RAW, wider);
    assert_eq!((resized.scale, left.scale), (Some(1.0), None));
}

#[test]
fn a_double_click_on_a_photo_no_larger_than_its_window() {
    // Fitted past 100 %, its pixels are smaller, centred, and the next one fits it again.
    let (small, view) = ((400.0, 300.0), (1000.0, 600.0));
    let mut v = Viewport::default();
    assert!(v.effective_scale(small, view) > 1.0);
    v.toggle_fit((900.0, 100.0), small, view);
    assert_eq!(v, Viewport { scale: Some(1.0), offset: (0.0, 0.0) });
    v.toggle_fit((900.0, 100.0), small, view);
    assert!(v.is_fitted());
    // Fitted at exactly 100 %, both are one view, and it stays fitted; twin: a pixel more and it zooms.
    let mut exact = Viewport::default();
    exact.toggle_fit((900.0, 100.0), view, view);
    assert!(exact.is_fitted());
    exact.toggle_fit((900.0, 100.0), (view.0 + 1.0, view.1), view);
    assert_eq!(exact.scale, Some(1.0));
}

#[test]
fn the_ladder_steps_strictly_and_fit_is_its_floor() {
    assert_eq!(next_rung(0.18, 0.18, 1), Some(Rung::Scale(0.25)));
    assert_eq!(next_rung(0.3, 0.18, -1), Some(Rung::Scale(0.25)));
    assert_eq!(next_rung(0.25, 0.18, -1), Some(Rung::Fit));
    assert_eq!(next_rung(0.5, 0.18, 1), Some(Rung::Scale(1.0)), "strictly above");
    assert_eq!(next_rung(0.18, 0.18, -1), None, "nothing below fit");
    assert_eq!(next_rung(4.0, 0.18, 1), None, "nothing above the ceiling");
    // Fitted at 35 %, between two rungs: fit takes 25 %'s place both ways.
    assert_eq!(next_rung(0.35, 0.35, 1), Some(Rung::Scale(0.5)));
    assert_eq!(next_rung(0.5, 0.35, -1), Some(Rung::Fit), "50 % steps down to fit");
    // Pinched under fit, + climbs back to it and − has nowhere lower.
    assert_eq!((next_rung(0.3, 0.35, 1), next_rung(0.3, 0.35, -1)), (Some(Rung::Fit), None));
    // Twin: a non-strict step would stay on 0.5.
    assert_ne!(next_rung(0.5, 0.18, 1), Some(Rung::Scale(0.5)));
    // Twin: a ladder blind to the fitted 35 % leaps from 50 % under it, to 25 %.
    assert_eq!(next_rung(0.5, RANGE.0, -1), Some(Rung::Scale(0.25)));
}

#[test]
fn walking_the_roll_keeps_the_scale_and_drops_the_pan() {
    let mut walked = Viewport { scale: Some(1.0), offset: (120.0, -80.0) };
    walked.recentre();
    assert_eq!(walked, Viewport { scale: Some(1.0), offset: (0.0, 0.0) });
    // Twin: fitting loses the scale.
    let mut refit = walked;
    refit.fit();
    assert!(refit.is_fitted());
}

#[test]
fn the_wheel_zooms_by_notches_and_a_trackpad_by_points() {
    assert!((zoom_factor(1.0, false) - 1.10).abs() < 1e-12);
    assert!((zoom_factor(4.0, true) - 1.0025f64.powi(4)).abs() < 1e-12);
    assert!(zooms(false, false) && zooms(true, true) && !zooms(true, false), "a touch surface pans unless ⌘");
    // Sixteen notches take a fitted 8368 px frame on a 2000 px window to about 100 %.
    let fitted = Viewport::default().effective_scale(RAW, (2000.0, 1335.0));
    assert!((fitted * zoom_factor(16.0, false) - 1.0).abs() < 0.12);
    // Twin: the trackpad's dose on a wheel notch barely moves.
    assert!(zoom_factor(16.0, true) < 1.05);
}

#[test]
fn the_placement_shows_the_part_of_the_image_inside_the_view() {
    let view = (1000.0, 600.0);
    let fitted = Viewport::default().placement((2000.0, 1000.0), view);
    assert_eq!(fitted.image, (0.0, 50.0, 1000.0, 500.0));
    assert_eq!(fitted.visible, (0.0, 0.0, 1000.0, 500.0));
    let zoomed = Viewport { scale: Some(1.0), offset: (500.0, 0.0) }.placement((2000.0, 1000.0), view);
    assert_eq!(zoomed.image, (0.0, -200.0, 2000.0, 1000.0));
    assert_eq!(zoomed.visible, (0.0, 200.0, 1000.0, 600.0), "the left half, its middle rows");
    // Twin: a placement ignoring the offset shows the middle instead.
    let centred = Viewport { scale: Some(1.0), offset: (0.0, 0.0) }.placement((2000.0, 1000.0), view);
    assert_ne!(centred.visible, zoomed.visible);
    assert_eq!(zoom_label(1.0), "100%");
    assert_eq!(zoom_label(0.25), "25%");
}

#[test]
fn the_preview_is_told_only_once_the_zoom_outgrows_it() {
    // A 6048 px frame read as a 2000 px preview: fitted to a 900 px canvas, the preview holds every pixel shown.
    let ratio = 2000.0 / 6048.0;
    assert!(!enlarged(900.0 / 6048.0, ratio, false), "fitted, the preview is enough");
    assert!(enlarged(1.0, ratio, false), "at 100 % the preview is stretched three times");
    assert!(!enlarged(1.0, ratio, true), "the full resolution is the frame's own");
    // Twin: a rule reading the full resolution alone tells the preview at fit too.
    let by_full_alone = |at_full: bool| !at_full;
    assert_ne!(by_full_alone(false), enlarged(900.0 / 6048.0, ratio, false));
}
