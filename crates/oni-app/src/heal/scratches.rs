//! A scratch's or a hair's patches: its repair made once along its whole path, on the decoded scan over the repairs before
//! it, then cut to its parts, so two parts that overlap hold the same pixels.

use oni_measure::scratch::{Band, repaired};
use oni_pipeline::corrections::{self, Area};
use oni_settings::frame::{Correction, Scratch};

/// The film read past a patch for its tone, in pixels of the scan, and past a hair's, whose repair reads farther.
const BESIDE: f64 = 14.0;
const BESIDE_HAIR: f64 = oni_measure::hair::repair::ABOUT as f64 - Scratch::HAIR_RADIUS;
/// The least light a logarithm is taken of: a decode holds none on its blackest pixels.
const LEAST: f32 = 1e-6;

/// A part of a scratch, where its patch lies on the scan, and the patch.
pub struct Part {
    pub correction: Correction,
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<[f32; 4]>,
}

/// The scan's pixels (left, top, width, height) a repair of `scratch` reads: each part's patch and the film beside it.
/// None for a path under two points, or one a damaged sidecar lays off the scan or on a base no light gives.
pub fn window(scratch: &Scratch, size: (f64, f64)) -> Option<[u32; 4]> {
    let on = |p: &oni_settings::cg::Point| (0.0..=1.0).contains(&p.x) && (0.0..=1.0).contains(&p.y);
    if !scratch.path.iter().all(on) || !(scratch.hair || scratch.base.iter().all(|b| b.is_finite() && *b > 0.0)) {
        return None;
    }
    let mut bounds: Option<[f64; 4]> = None;
    for part in scratch.parts() {
        let at = about(&part, scratch.hair, size);
        let b = bounds.unwrap_or(at);
        bounds = Some([b[0].min(at[0]), b[1].min(at[1]), b[2].max(at[2]), b[3].max(at[3])]);
    }
    let [x0, y0, x1, y1] = bounds?;
    (x1 > x0 && y1 > y0).then_some([x0, y0, x1 - x0, y1 - y0].map(|v| v as u32))
}

/// What a repair reads about `part`, of a `hair` or a scratch: its patch and the film beside it, left, top, right and
/// bottom on the scan.
fn about(part: &Correction, hair: bool, size: (f64, f64)) -> [f64; 4] {
    let beside = if hair { BESIDE_HAIR } else { BESIDE };
    let extent: Area = [0.0, 0.0, size.0, size.1];
    let [x, y, w, h] = corrections::patch_rect(part, extent);
    [(x - beside).max(0.0).floor(), (y - beside).max(0.0).floor(), (x + w + beside).min(size.0).ceil(), (y + h + beside).min(size.1).ceil()]
}

/// The pixels of `window` a repair of `scratch` asks `read` for: a hair's about its parts alone and black elsewhere, as the
/// box of a long one that runs aslant is mostly film its repair never looks at.
pub fn pixels(scratch: &Scratch, size: (f64, f64), window: [u32; 4], read: impl Fn([u32; 4]) -> Result<Vec<[f32; 4]>, String>) -> Result<Vec<[f32; 4]>, String> {
    if !scratch.hair {
        return read(window);
    }
    let [left, top, wide, high] = window.map(|v| v as usize);
    let mut out = vec![[0.0; 4]; wide * high];
    for part in scratch.parts() {
        let [x0, y0, x1, y1] = about(&part, true, size).map(|v| v as usize);
        let area = read([x0, y0, x1 - x0, y1 - y0].map(|v| v as u32))?;
        for (r, row) in area.chunks_exact(x1 - x0).enumerate() {
            out[(y0 - top + r) * wide + x0 - left..][..row.len()].copy_from_slice(row);
        }
    }
    Ok(out)
}

/// `scratch` repaired on `pixels`, its `window` of a scan of `size`, as its parts' patches. None when the film along a
/// scratch cannot be measured on any channel; a channel that cannot alone stays as scanned.
pub fn patches(scratch: &Scratch, size: (f64, f64), window: [u32; 4], mut pixels: Vec<[f32; 4]>) -> Option<Vec<Part>> {
    if scratch.hair {
        for (at, light) in super::hair_measured(scratch, size, window, &pixels) {
            pixels[at][..3].copy_from_slice(&light);
        }
        return Some(cut(scratch, size, window, &pixels));
    }
    let [left, top, width, height] = window.map(|v| v as usize);
    let path: Vec<(f64, f64)> = scratch.path.iter().map(|p| (p.x * size.0 - left as f64, p.y * size.1 - top as f64)).collect();
    let (first, last) = (*path.first()?, *path.last()?);
    // A scratch across the film is read turned: its path has one place in each line it runs through.
    let turned = (last.1 - first.1).abs() > (last.0 - first.0).abs();
    let (long, across) = if turned { (height, width) } else { (width, height) };
    let mut along: Vec<(f64, f64)> = path.iter().map(|&(x, y)| if turned { (y, x) } else { (x, y) }).collect();
    if first_after_last(&along) {
        along.reverse();
    }
    if along.windows(2).any(|w| w[1].0 <= w[0].0) {
        return None;
    }
    let (from, to) = (along[0].0.max(0.0).floor() as usize, (along[along.len() - 1].0.ceil() as usize).min(long));
    let index = |i: usize, j: usize| if turned { i * width + j } else { j * width + i };
    // Pixel `i` has its middle at `i + 0.5`, and the repair counts rows from the first's middle.
    let centres: Vec<f64> = (from..to).map(|i| place(&along, i as f64 + 0.5) - 0.5).collect();
    // An end of the path short of the scan's own lies within the film.
    let (offset, length) = if turned { (top, size.1) } else { (left, size.0) };
    let open = [offset + from > 0, ((offset + to) as f64) < length];
    let mut any = false;
    for c in 0..3 {
        let log = (0..across).flat_map(|j| (from..to).map(move |i| (i, j))).map(|(i, j)| f64::from(pixels[index(i, j)][c].max(LEAST)).ln()).collect();
        let band = Band { width: to - from, log };
        let Some(out) = repaired(&band, &centres, f64::from(scratch.base[c].max(LEAST)).ln(), open) else { continue };
        any = true;
        for (k, (was, now)) in band.log.iter().zip(&out).enumerate().filter(|(_, (was, now))| was != now) {
            let pixel = &mut pixels[index(from + k % band.width, k / band.width)][c];
            *pixel *= (now - was).exp() as f32;
        }
    }
    any.then(|| cut(scratch, size, window, &pixels))
}

/// `pixels`, the `window` of a scan of `size` with `scratch` repaired, as its parts' patches.
fn cut(scratch: &Scratch, size: (f64, f64), window: [u32; 4], pixels: &[[f32; 4]]) -> Vec<Part> {
    let [left, top, width, _] = window.map(|v| v as usize);
    let part = |correction: Correction| {
        let [x, y, w, h] = corrections::patch_rect(&correction, [0.0, 0.0, size.0, size.1]).map(|v| v as usize);
        let rows = (y - top..y - top + h).flat_map(|r| pixels[r * width + x - left..r * width + x - left + w].iter().copied());
        Part { width: w as u32, height: h as u32, pixels: rows.collect(), correction }
    };
    scratch.parts().map(part).collect()
}

fn first_after_last(along: &[(f64, f64)]) -> bool {
    along.first().map(|p| p.0) > along.last().map(|p| p.0)
}

/// Where the path, in order, lies at `at` along it: straight between two of its points, level past its ends.
fn place(along: &[(f64, f64)], at: f64) -> f64 {
    let next = along.partition_point(|p| p.0 <= at);
    if next == 0 || next == along.len() {
        return along[next.saturating_sub(1)].1;
    }
    let (a, b) = (along[next - 1], along[next]);
    a.1 + (b.1 - a.1) * (at - a.0) / (b.0 - a.0)
}

#[cfg(test)]
mod tests;
