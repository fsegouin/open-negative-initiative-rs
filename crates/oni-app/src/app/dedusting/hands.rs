//! De-dust's hands: the brush held as a slider is, and every callback of the tab and the canvas wired to its handler.

use super::*;
use crate::viewport::{self, Wheel};

impl Ctl {
    pub(in crate::app) fn wire_dedust(me: &Rc<Ctl>, window: &MainWindow) {
        let d = window.global::<crate::Dedust>();
        let p = me.clone();
        d.on_press(move |_| p.brush_press());
        let p = me.clone();
        d.on_drag(move |t, span, fine| p.brush_drag(t, span, fine));
        let p = me.clone();
        d.on_scroll(move |dx, dy, span, fine| p.brush_scroll(dx, dy, span, fine));
        let p = me.clone();
        d.on_step(move |by| p.brush_step(by));
        let p = me.clone();
        d.on_release(move || {
            let dragged = p.state.borrow_mut().brush_start.take().is_some();
            if dragged {
                p.keep_brush();
            }
            p.publish_dedust();
        });
        let p = me.clone();
        d.on_remove(move |i| p.remove_correction(usize::try_from(i).unwrap_or(usize::MAX)));
        let p = me.clone();
        d.on_shown(move |i| p.show_correction(i));
        let p = me.clone();
        d.on_act(move |action| p.act(action));
        let p = me.clone();
        d.on_detect(move || p.detect());
        let p = me.clone();
        d.on_remove_found(move || p.remove_found());
        let p = me.clone();
        d.on_sensitivity_press(move |_| p.sensitivity_press());
        let p = me.clone();
        d.on_sensitivity_drag(move |t, span, fine| p.sensitivity_drag(t, span, fine));
        let p = me.clone();
        d.on_sensitivity_release(move || p.sensitivity_release());
        let p = me.clone();
        d.on_sensitivity_scroll(move |dx, dy, span, fine| p.sensitivity_scroll(dx, dy, span, fine));
        let p = me.clone();
        d.on_sensitivity_step(move |by| p.sensitivity_step(by));
        let c = window.global::<Canvas>();
        let p = me.clone();
        c.on_paint_start(move |x, y| p.paint_at(x, y, true));
        let p = me.clone();
        c.on_paint_move(move |x, y| p.paint_at(x, y, false));
        let p = me.clone();
        c.on_paint_end(move || p.paint_end());
        let p = me.clone();
        c.on_brush_scrolled(move |dx, dy| p.brush_scrolled(dx, dy));
    }

    /// The brush slider, held as `DSSlider` holds a value: a double press resets it to the
    /// default, shown at once rather than on release.
    pub(in crate::app) fn brush_press(&self) -> bool {
        let double = {
            let mut s = self.state.borrow_mut();
            let double = s.brush_pressed_at.is_some_and(|t| t.elapsed() < system::double_click());
            s.brush_pressed_at = Some(Instant::now());
            if double {
                s.brush = oni_settings::frame::Correction::DEFAULT_RADIUS as f32;
                s.brush_start = None;
            } else {
                let (low, high) = oni_settings::frame::Correction::RADIUS_RANGE;
                s.brush_start = Some(((f64::from(s.brush) - low) / (high - low)) as f32);
            }
            double
        };
        if double {
            self.keep_brush();
            self.publish_dedust();
        }
        double
    }

    /// `@AppStorage("correctionBrushRadius")`: the size the hand left, for every photo and launch.
    pub(in crate::app) fn keep_brush(&self) {
        let radius = f64::from(self.state.borrow().brush);
        self.remember(preferences::BRUSH_RADIUS, radius.into());
    }

    /// `DSScrollAdjust` on the brush: its size moved along the track, kept once the scroll rests.
    pub(in crate::app) fn brush_scroll(self: &Rc<Self>, dx: f32, dy: f32, span: f32, fine: bool) -> bool {
        let (low, high) = oni_settings::frame::Correction::RADIUS_RANGE;
        let from = ((f64::from(self.state.borrow().brush) - low) / (high - low)) as f32;
        let Some(at) = self.slider_scrolled(from, dx, dy, span, fine, |c| c.keep_brush()) else { return false };
        self.state.borrow_mut().brush = (low + f64::from(at) * (high - low)) as f32;
        self.publish_dedust();
        true
    }

    /// A scroll over the photo with Shift held: the brush sized, kept once the scroll rests. A stroke being painted
    /// keeps its size, as it takes the brush's at its end.
    pub(in crate::app) fn brush_scrolled(self: &Rc<Self>, dx: f32, dy: f32) {
        let wheel = viewport::wheel_or(dx, dy);
        {
            let mut s = self.state.borrow_mut();
            if s.frame.as_ref().is_some_and(|f| !f.painting_stroke.is_empty()) {
                return;
            }
            s.brush = scrolled(f64::from(s.brush), wheel) as f32;
        }
        self.once_scroll_rests(|c| c.keep_brush());
        self.publish_dedust();
    }

    /// An arrow on the brush: a pixel a press, kept as the hand's size is.
    pub(in crate::app) fn brush_step(&self, by: i32) {
        let (low, high) = oni_settings::frame::Correction::RADIUS_RANGE;
        let radius = (f64::from(self.state.borrow().brush).round() + f64::from(by)).clamp(low, high);
        self.state.borrow_mut().brush = radius as f32;
        self.keep_brush();
        self.publish_dedust();
    }

    pub(in crate::app) fn brush_drag(&self, translation: f32, span: f32, fine: bool) {
        {
            let mut s = self.state.borrow_mut();
            let Some(start) = s.brush_start else { return };
            let f = track::clamped(track::asked(start, translation, span, fine));
            let (low, high) = oni_settings::frame::Correction::RADIUS_RANGE;
            s.brush = (low + f64::from(f) * (high - low)) as f32;
        }
        self.publish_dedust();
    }
}

/// The brush's radius after a scroll, up or away larger, at the pace the same scroll zooms; a slow notch, which
/// macOS gives as a fraction of a line, counts whole.
fn scrolled(radius: f64, wheel: Wheel) -> f64 {
    let by = wheel.along();
    let (low, high) = oni_settings::frame::Correction::RADIUS_RANGE;
    if by == 0.0 {
        return radius;
    }
    // A notch moves the smallest brush a pixel at least.
    let (by, least) = if wheel.precise { (by, 0.0) } else { (by.signum() * by.abs().max(1.0), 1.0) };
    let sized = radius * viewport::zoom_factor(by, wheel.precise);
    let next = if by > 0.0 { sized.max(radius + least) } else { sized.min(radius - least) };
    next.clamp(low, high)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RANGE: (f64, f64) = oni_settings::frame::Correction::RADIUS_RANGE;

    fn wheel(dx: f64, dy: f64) -> Wheel {
        Wheel { dx, dy, precise: false }
    }

    fn touch(dx: f64, dy: f64) -> Wheel {
        Wheel { dx, dy, precise: true }
    }

    #[test]
    fn up_enlarges_and_down_shrinks_on_either_axis_and_device() {
        for of in [wheel, touch] {
            assert!(scrolled(40.0, of(0.0, 2.0)) > 40.0 && scrolled(40.0, of(0.0, -2.0)) < 40.0);
            assert_eq!(scrolled(40.0, of(2.0, 0.0)), scrolled(40.0, of(0.0, 2.0)), "Shift lays the wheel across");
            assert_eq!(scrolled(40.0, of(-2.0, 0.5)), scrolled(40.0, of(0.0, -2.0)), "the longer axis counts");
            // Twin: the shorter axis read would enlarge it.
            assert!(scrolled(40.0, of(0.0, 0.5)) > 40.0);
            assert_eq!(scrolled(40.0, of(0.0, 0.0)), 40.0, "no travel, no change");
        }
    }

    #[test]
    fn a_notch_moves_a_pixel_at_least_and_a_tenth_of_a_large_brush() {
        assert_eq!(scrolled(4.0, wheel(0.0, 1.0)), 5.0);
        assert_eq!(scrolled(5.0, wheel(0.0, -1.0)), 4.0);
        // Twin: the zoom's pace alone moves the smallest brush under half a pixel.
        assert!(4.0 * viewport::zoom_factor(1.0, false) < 4.5);
        assert!((scrolled(100.0, wheel(0.0, 1.0)) - 110.0).abs() < 1e-9);
        assert_eq!(scrolled(100.0, wheel(0.1, 0.0)), scrolled(100.0, wheel(1.0, 0.0)), "a slow notch counts whole");
        // Twin: a slow notch read as it comes moves a large brush under a pixel.
        assert!(100.0 * viewport::zoom_factor(0.1, false) - 100.0 < 1.0);
    }

    #[test]
    fn a_touch_surface_moves_the_brush_smoothly() {
        let step = scrolled(4.0, touch(0.0, 1.0)) - 4.0;
        assert!(step > 0.0 && step < 0.05, "{step}");
        // Twin: the same travel on a wheel is a notch.
        assert_eq!(scrolled(4.0, wheel(0.0, 1.0)) - 4.0, 1.0);
        let there = scrolled(40.0, touch(0.0, 30.0));
        assert!((scrolled(there, touch(0.0, -30.0)) - 40.0).abs() < 1e-9, "back where it was");
    }

    #[test]
    fn the_brush_stops_at_the_ends_of_its_range() {
        for of in [wheel, touch] {
            assert_eq!(scrolled(RANGE.1 - 0.5, of(0.0, 900.0)), RANGE.1);
            assert_eq!(scrolled(RANGE.0 + 0.5, of(0.0, -900.0)), RANGE.0);
        }
        // Twin: unclamped, a notch leaves the range.
        assert!(RANGE.1 * viewport::zoom_factor(1.0, false) > RANGE.1);
    }
}
