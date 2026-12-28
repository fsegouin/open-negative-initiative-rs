//! Curves on the scan: the same path by its length, smoothed, its directions, and moved onto the middle of a dark line.

use super::At;
use super::scan::Scan;

/// What lies past the ends of a row of values as it is smoothed.
#[derive(Clone, Copy, PartialEq)]
pub enum Past {
    /// The end's own value.
    Held,
    /// Nothing, as counts have it.
    Nothing,
    /// The row turned about its end, which so stays in place.
    Turned,
}

/// `v` averaged by a normal weight `sigma` wide.
pub fn smoothed(v: &[f64], sigma: f64, past: Past) -> Vec<f64> {
    let reach = (4.0 * sigma).ceil() as isize;
    let weight: Vec<f64> = (-reach..=reach).map(|o| (-((o * o) as f64) / 2.0 / (sigma * sigma)).exp()).collect();
    let (whole, last) = (weight.iter().sum::<f64>(), v.len() as isize - 1);
    let at = |i: isize| {
        let held = v[i.clamp(0, last) as usize];
        match past {
            _ if (0..=last).contains(&i) => held,
            Past::Held => held,
            Past::Nothing => 0.0,
            Past::Turned => 2.0 * held - v[if i < 0 { -i } else { 2 * last - i }.clamp(0, last) as usize],
        }
    };
    (0..=last).map(|i| (-reach..=reach).zip(&weight).map(|(o, w)| w * at(i + o)).sum::<f64>() / whole).collect()
}

/// `p` with each coordinate smoothed.
fn smoothed_path(p: &[At], sigma: f64, past: Past) -> Vec<At> {
    let of = |one: fn(&At) -> f64| smoothed(&p.iter().map(one).collect::<Vec<_>>(), sigma, past);
    of(|p| p.0).into_iter().zip(of(|p| p.1)).collect()
}

fn between(a: At, b: At) -> f64 {
    (b.0 - a.0).hypot(b.1 - a.1)
}

/// `p` by its length, a point about every `step` pixels, its two ends kept.
pub fn resampled(p: &[At], step: f64) -> Vec<At> {
    let mut along = vec![0.0];
    along.extend(p.windows(2).scan(0.0, |s, w| {
        *s += between(w[0], w[1]);
        Some(*s)
    }));
    let whole = along[p.len() - 1];
    let n = ((whole / step).round() as usize).max(1);
    let at = |i: usize| {
        let s = whole * i as f64 / n as f64;
        let next = along.partition_point(|a| *a <= s).clamp(1, p.len().max(2) - 1);
        let (Some(a), Some(b)) = (p.get(next - 1), p.get(next)) else { return p[0] };
        let t = ((s - along[next - 1]) / (along[next] - along[next - 1]).max(1e-12)).clamp(0.0, 1.0);
        (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
    };
    (0..=n).map(at).collect()
}

/// The curve through the points a path is kept by, a point a pixel.
pub fn through(kept: &[At]) -> Vec<At> {
    if kept.len() < 3 {
        return resampled(kept, 1.0);
    }
    let last = kept.len() - 1;
    // Past an end, the point its own straight run would lay.
    let on = |i: isize| match i {
        -1 => (2.0 * kept[0].0 - kept[1].0, 2.0 * kept[0].1 - kept[1].1),
        i if i as usize > last => (2.0 * kept[last].0 - kept[last - 1].0, 2.0 * kept[last].1 - kept[last - 1].1),
        i => kept[i as usize],
    };
    let bent = |a: f64, b: f64, c: f64, d: f64, t: f64| b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)));
    let mut dense = Vec::new();
    for i in 0..last as isize {
        let [a, b, c, d] = [-1, 0, 1, 2].map(|o| on(i + o));
        let steps = (2.0 * between(b, c)).ceil().max(1.0) as usize;
        dense.extend((0..steps).map(|k| k as f64 / steps as f64).map(|t| (bent(a.0, b.0, c.0, d.0, t), bent(a.1, b.1, c.1, d.1, t))));
    }
    dense.push(kept[last]);
    resampled(&dense, 1.0)
}

/// The `n` points a pixel apart a path would run on through before its first, straight on.
pub fn onward(p: &[At], n: usize) -> impl Iterator<Item = At> + use<> {
    let (end, back) = (p[0], p[(p.len() - 1).min(12)]);
    let long = between(end, back).max(1e-9);
    let (dx, dy) = ((end.0 - back.0) / long, (end.1 - back.1) / long);
    (1..=n).map(move |k| (end.0 + dx * k as f64, end.1 + dy * k as f64))
}

/// The way a path of a point a pixel runs at each, a unit long; the normal of `(x, y)` is `(-y, x)`.
pub fn ways(p: &[At]) -> Vec<At> {
    let last = p.len() - 1;
    let step = |i: usize| (p[(i + 1).min(last)].0 - p[i.saturating_sub(1)].0, p[(i + 1).min(last)].1 - p[i.saturating_sub(1)].1);
    let unit = |(x, y): At| {
        let long = x.hypot(y).max(1e-9);
        (x / long, y / long)
    };
    smoothed_path(&(0..=last).map(step).collect::<Vec<_>>(), 3.0, Past::Held).into_iter().map(unit).collect()
}

/// How far a round may move a path, the length its moves are averaged over, and the width of the line it seeks.
const NEAR: f64 = 2.0;
const ALONG: f64 = 12.0;
const LINE: f64 = 1.0;
/// The places tried across the path, by a quarter of a pixel, and how far the line's own profile reads.
const TRIED: isize = 32;
const PROFILE: isize = 16;

/// A search's own points, whole pixels some four apart, as the curve that lies on the dark line's middle.
pub fn middled(scan: &mut Scan, points: &[At]) -> Result<Vec<At>, String> {
    let mut p = resampled(&smoothed_path(&resampled(points, 4.0), 2.0, Past::Turned), 1.0);
    let off = |k: isize| k as f64 / 4.0;
    let mut line: Vec<f64> = (-PROFILE..=PROFILE).map(|k| (-off(k).powi(2) / 2.0 / (LINE * LINE)).exp()).collect();
    let mean = line.iter().sum::<f64>() / line.len() as f64;
    line.iter_mut().for_each(|v| *v -= mean);
    for _ in 0..3 {
        let ways = ways(&p);
        let mut across = vec![vec![0.0; p.len()]; 2 * TRIED as usize + 1];
        for (i, ((x, y), (tx, ty))) in p.iter().zip(&ways).enumerate() {
            let mut read = Vec::with_capacity(across.len());
            for k in -TRIED..=TRIED {
                read.push(scan.at(x - ty * off(k), y + tx * off(k))?);
            }
            let ground = super::repair::median(&mut read.clone());
            across.iter_mut().zip(read).for_each(|(row, v)| row[i] = v - ground);
        }
        let across: Vec<Vec<f64>> = across.iter().map(|row| smoothed(row, ALONG, Past::Held)).collect();
        let dark = |i: usize, k: isize| -(-PROFILE..=PROFILE).zip(&line).map(|(o, w)| w * across[(k + o + TRIED).clamp(0, 2 * TRIED) as usize][i]).sum::<f64>();
        let reach = (4.0 * NEAR) as isize;
        let best = |i: usize| (-reach..=reach).max_by(|&a, &b| dark(i, a).total_cmp(&dark(i, b))).expect("a place in reach");
        let moves = smoothed(&(0..p.len()).map(|i| off(best(i))).collect::<Vec<_>>(), ALONG, Past::Held);
        p = p.iter().zip(&ways).zip(moves).map(|((p, t), m)| (p.0 - t.1 * m, p.1 + t.0 * m)).collect();
        p = resampled(&p, 1.0);
    }
    Ok(p)
}
