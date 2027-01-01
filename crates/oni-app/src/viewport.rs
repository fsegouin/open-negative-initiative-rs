//! `Viewport` and `CanvasEvents`: what part of the image is looked at, a scale relative to full
//! resolution and an offset in drawable pixels, and how the wheel, the trackpad and a drag move it.

/// A width and a height, in the unit the caller names.
pub type Size = (f64, f64);

/// Past pixel-exact, since dialling in a denoise can call for more than 100 %.
pub const RANGE: (f64, f64) = (0.02, 4.0);
/// The ladder the bar's − / + walk above fit, ascending; the top rung is the range's ceiling.
pub const ZOOM_STEPS: [f64; 5] = [0.25, 0.5, 1.0, 2.0, RANGE.1];
/// Debounce after the last resize before the canvas renders at its new size.
pub const SETTLE: std::time::Duration = std::time::Duration::from_millis(150);
/// The zoom kept from one photo to the next, a choice in Settings; off, each photo opens fitted.
pub static KEEP_ZOOM: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Rung {
    Fit,
    Scale(f64),
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Viewport {
    /// `None` fits the window; otherwise drawable pixels per pixel of the full image.
    pub scale: Option<f64>,
    /// The image centre's offset from the view's centre, in drawable pixels, y down.
    pub offset: Size,
}

fn clamped(v: f64) -> f64 {
    v.clamp(RANGE.0, RANGE.1)
}

/// Fit at the fitted scale, then each rung above it: a rung below fit would leap over it. Strictly
/// above or below `current`, so a free zoom cannot skip its neighbour.
fn next_rung(current: f64, fit: f64, delta: i32) -> Option<Rung> {
    let mut ladder = std::iter::once((fit, Rung::Fit)).chain(ZOOM_STEPS.iter().filter(|&&s| s > fit).map(|&s| (s, Rung::Scale(s))));
    match delta.signum() {
        1 => ladder.find(|&(s, _)| s > current),
        -1 => ladder.rfind(|&(s, _)| s < current),
        _ => None,
    }
    .map(|(_, rung)| rung)
}

impl Viewport {
    pub fn is_fitted(&self) -> bool {
        self.scale.is_none()
    }

    /// The ladder's next rung from the scale shown, as − / + walk it.
    pub fn rung(&self, delta: i32, full: Size, view: Size) -> Option<Rung> {
        next_rung(self.effective_scale(full, view), Viewport::default().effective_scale(full, view), delta)
    }

    pub fn step(&mut self, rung: Rung, full: Size, view: Size) {
        match rung {
            Rung::Fit => self.fit(),
            Rung::Scale(target) => {
                if self.effective_scale(full, view) > 0.0 {
                    self.zoom_to(target, (view.0 / 2.0, view.1 / 2.0), full, view);
                }
            }
        }
    }

    /// Clamped even when fitted: on a tiny window over 47 Mpx the fitted scale drops below the floor.
    pub fn effective_scale(&self, full: Size, view: Size) -> f64 {
        if let Some(s) = self.scale {
            return s;
        }
        if full.0 <= 0.0 || full.1 <= 0.0 {
            return 1.0;
        }
        clamped((view.0 / full.0).min(view.1 / full.1))
    }

    pub fn zoom_by(&mut self, factor: f64, around: (f64, f64), full: Size, view: Size) {
        self.zoom_to(self.effective_scale(full, view) * factor, around, full, view);
    }

    /// To an absolute scale, so a rung lands on its number rather than an ulp beside it.
    pub fn zoom_to(&mut self, wanted: f64, around: (f64, f64), full: Size, view: Size) {
        let current = self.effective_scale(full, view);
        let target = clamped(wanted);
        if target == current {
            return;
        }
        let from_centre = (around.0 - view.0 / 2.0, around.1 - view.1 / 2.0);
        let ratio = target / current;
        self.offset = ((self.offset.0 - from_centre.0) * ratio + from_centre.0, (self.offset.1 - from_centre.1) * ratio + from_centre.1);
        self.scale = Some(target);
        self.clamp(full, view);
    }

    pub fn pan(&mut self, by: Size, full: Size, view: Size) {
        self.offset = (self.offset.0 + by.0, self.offset.1 + by.1);
        self.clamp(full, view);
    }

    /// The scale is in full-resolution pixels so it survives a change of frame; a pan does not.
    /// Another photo opened: fitted, or at the same zoom recentred when the zoom is kept.
    pub fn next_photo(&mut self, keep: bool) {
        if keep {
            self.recentre();
        } else {
            self.fit();
        }
    }

    pub fn recentre(&mut self) {
        self.offset = (0.0, 0.0);
    }

    pub fn fit(&mut self) {
        *self = Viewport::default();
    }

    /// Fitted from any zoom, and from fitted pixel-exact about `at`; a photo fitted at 100 % stays as it is.
    pub fn toggle_fit(&mut self, at: (f64, f64), full: Size, view: Size) {
        if self.is_fitted() {
            self.zoom_to(1.0, at, full, view);
        } else {
            self.fit();
        }
    }

    /// The image's centre in a top-origin view.
    pub fn centre(view: Size, offset: Size) -> (f64, f64) {
        (view.0 / 2.0 + offset.0, view.1 / 2.0 + offset.1)
    }

    /// Clamps to the overflow `(full × s − view) / 2`, zero once the image fits.
    pub fn clamp(&mut self, full: Size, view: Size) {
        let s = self.effective_scale(full, view);
        let limit = ((full.0 * s - view.0).max(0.0) / 2.0, (full.1 * s - view.1).max(0.0) / 2.0);
        self.offset = (self.offset.0.clamp(-limit.0, limit.0), self.offset.1.clamp(-limit.1, limit.1));
    }
}

/// One dose per device: a wheel counts notches and a touch surface counts points.
pub const WHEEL_ZOOM_PER_NOTCH: f64 = 1.10;
pub const TRACKPAD_ZOOM_PER_POINT: f64 = 1.0025;

pub fn zoom_factor(delta: f64, precise: bool) -> f64 {
    (if precise { TRACKPAD_ZOOM_PER_POINT } else { WHEEL_ZOOM_PER_NOTCH }).powf(delta)
}

/// A wheel always zooms; a touch surface pans unless ⌘ is held.
pub fn zooms(phased: bool, command: bool) -> bool {
    command || !phased
}

/// In drawable pixels; both axes keep their device's direction, so the image follows the hand.
pub fn pan_step(dx: f64, dy: f64, backing: f64) -> Size {
    (dx * backing, dy * backing)
}

/// A wheel event as the platform gave it: notches from a wheel, points from a touch surface,
/// whose phases Slint's own event drops; the touch surface's precise deltas stand for its phases.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wheel {
    pub dx: f64,
    pub dy: f64,
    pub precise: bool,
}

impl Wheel {
    /// The travel along its longer axis: macOS lays a wheel across while Shift is held.
    pub fn along(&self) -> f64 {
        if self.dx.abs() > self.dy.abs() { self.dx } else { self.dy }
    }
}

/// Slint's points for one line of a wheel, as its winit backend scales a `LineDelta`.
pub const POINTS_PER_LINE: f64 = 60.0;

/// A platform's lines as a wheel event: on Windows a touch surface speaks in fractions of a line,
/// a wheel in whole ones, so a fraction stands for the touch surface's points.
pub fn lines(dx: f32, dy: f32, fractions_touch: bool) -> Wheel {
    let (dx, dy) = (f64::from(dx), f64::from(dy));
    if fractions_touch && (dx.fract() != 0.0 || dy.fract() != 0.0) {
        Wheel { dx: dx * POINTS_PER_LINE, dy: dy * POINTS_PER_LINE, precise: true }
    } else {
        Wheel { dx, dy, precise: false }
    }
}

thread_local! {
    static WHEEL: std::cell::Cell<Option<Wheel>> = const { std::cell::Cell::new(None) };
}

/// Noted by the window's event hook just before Slint dispatches the same event to the canvas.
pub fn note_wheel(wheel: Wheel) {
    WHEEL.with(|w| w.set(Some(wheel)));
}

pub fn take_wheel() -> Option<Wheel> {
    WHEEL.with(|w| w.take())
}

/// The event the platform noted, else Slint's own points as a touch surface's.
pub fn wheel_or(dx: f32, dy: f32) -> Wheel {
    take_wheel().unwrap_or(Wheel { dx: f64::from(dx), dy: f64::from(dy), precise: true })
}

/// `AppBar.zoomLabel`, whose preview tag the canvas adds while the picture is its preview enlarged.
pub fn zoom_label(scale: f64) -> String {
    crate::fields::number(scale * 100.0, 0, false, crate::fields::Unit::Percent)
}

/// The picture shown is the preview stretched past its own pixels: the zoom asks more of the frame
/// than the preview's share of it, `preview_ratio`, and the full resolution is not what it reads.
pub fn enlarged(scale: f64, preview_ratio: f64, at_full_resolution: bool) -> bool {
    !at_full_resolution && scale > preview_ratio
}

/// Where the image lands in a `view`, and the part of it the view shows, in drawable pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    /// The whole image's top-left corner in the view, and its size there.
    pub image: (f64, f64, f64, f64),
    /// The visible part, in the image's own drawable pixels from its corner; empty when off screen.
    pub visible: (f64, f64, f64, f64),
}

impl Placement {
    /// Whether a picture laid at `rect`, in view pixels, covers all the image the view shows: a pan that
    /// keeps it so needs no render, the picture moved being the one a render would give.
    pub fn covered_by(&self, rect: (f64, f64, f64, f64)) -> bool {
        let (x, y) = (self.image.0 + self.visible.0, self.image.1 + self.visible.1);
        let (w, h) = (self.visible.2, self.visible.3);
        const SLACK: f64 = 0.5;
        rect.0 <= x + SLACK && rect.1 <= y + SLACK && rect.0 + rect.2 >= x + w - SLACK && rect.1 + rect.3 >= y + h - SLACK
    }
}

impl Viewport {
    pub fn placement(&self, full: Size, view: Size) -> Placement {
        let s = self.effective_scale(full, view);
        let (w, h) = (full.0 * s, full.1 * s);
        let (cx, cy) = Viewport::centre(view, self.offset);
        let (x, y) = (cx - w / 2.0, cy - h / 2.0);
        let (x0, y0) = ((-x).max(0.0), (-y).max(0.0));
        let (x1, y1) = ((view.0 - x).min(w), (view.1 - y).min(h));
        Placement { image: (x, y, w, h), visible: (x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0)) }
    }
}

#[cfg(test)]
mod checks;

#[cfg(test)]
mod tests;
