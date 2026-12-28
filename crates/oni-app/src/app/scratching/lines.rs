//! The lines of the Scratches tool: where two repairs run in the same place, and what the canvas draws either side of one.

use crate::app::dedusting::live;
use oni_settings::PipelineSettings;
use oni_settings::frame::Scratch;

/// Two paths nearer than this across them, in pixels of the scan, are one scratch.
const SAME: f64 = 6.0;
/// How far off a scratch its lines are drawn: this many of the scan's pixels, and never nearer than so many points.
pub(super) const BESIDE: (f64, f64) = (9.0, 5.0);

/// Whether `one` is repaired already on a scan of `size`.
pub(super) fn held(s: &PipelineSettings, one: &Scratch, size: (f64, f64)) -> bool {
    s.scratches.iter().any(|kept| same(one, kept, size))
}

/// Whether two scratches of a scan of `size` run in the same place: half of the points of one lie on the other.
pub(super) fn same(one: &Scratch, other: &Scratch, size: (f64, f64)) -> bool {
    let pixels = |s: &Scratch| s.path.iter().map(|p| (p.x * size.0, p.y * size.1)).collect::<Vec<_>>();
    let (a, b) = (pixels(one), pixels(other));
    let off = |p: &(f64, f64)| b.windows(2).map(|w| distance(*p, w[0], w[1])).fold(f64::INFINITY, f64::min);
    one.hair == other.hair && !a.is_empty() && a.iter().filter(|p| off(p) < SAME).count() * 2 >= a.len()
}

pub(super) fn distance(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy).max(1e-12)).clamp(0.0, 1.0);
    (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy)
}

/// A line either side of a path on the picture `f`, `by` points off it, square to the way it runs there.
pub(super) fn beside(points: &[(f64, f64)], f: (f64, f64, f64, f64), by: f64) -> String {
    // A point kept twice runs no way of its own.
    let mut apart = points.to_vec();
    apart.dedup();
    let (points, last) = (apart.as_slice(), apart.len().saturating_sub(1));
    let square = |i: usize| {
        let (a, b) = (points[i.saturating_sub(1)], points[(i + 1).min(last)]);
        let (dx, dy) = ((b.0 - a.0) * f.2, (b.1 - a.1) * f.3);
        let length = dx.hypot(dy);
        (length > 0.0).then(|| (-dy / length * by / f.2, dx / length * by / f.3))
    };
    let Some(square) = (0..points.len()).map(square).collect::<Option<Vec<_>>>() else { return String::new() };
    let along = |side: f64| points.iter().zip(&square).map(|(p, o)| (p.0 + o.0 * side, p.1 + o.1 * side)).collect::<Vec<_>>();
    [1.0, -1.0].map(|side| live::traced(&along(side), f)).join(" ")
}
