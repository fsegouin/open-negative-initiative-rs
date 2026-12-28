//! What a hair blocks along its path, read against the film beside it in natural log light, and given back. A stretch that
//! lets nearly nothing through holds no film to give back, and stays as it was scanned.

use super::At;
use super::curve::{Past, onward, smoothed, ways};

mod ends;
mod fit;
pub(super) use crate::scratch::MEDIAN_SHARE;
pub(super) use fit::median;

/// How far off its path a hair's light is given back.
pub const REACH: f64 = 5.5;
/// The film beside a hair its tone is read on.
const FLANK: (f64, f64) = (REACH, 12.0);
/// Where the film's own grain is read as a hair would be, off the path either side.
const BESIDE: f64 = 12.0;
/// The pixels of path fitted together.
const PIECE: usize = 10;
/// The pixels an end within the film is carried past where the path stops, for the hair's own end to be looked for.
pub const OVER: usize = 16;
/// The pixels a repair fades out over, at such an end and about a stretch left as it is.
const FADE: f64 = 6.0;
/// The normal weight the film's tone is averaged by along the path.
const TONE: f64 = 7.0;
/// The most a hair may block, in natural log light: past it a sixth of the light is left, and giving it back lays noise.
const BLOCKS: f64 = 1.8;
/// The widest line repaired, a normal curve's: of a wider one, a dark edge would stay past `REACH`.
const WIDEST: f64 = 2.75;
/// The least light a logarithm is taken of.
const LEAST: f32 = 1e-6;

/// A window of the scan, in rows, and the film the hair lies on.
pub struct Window<'a> {
    pub pixels: &'a [[f32; 4]],
    pub width: usize,
}

/// A hair's repair: how much each pixel is brightened, by its place in the window, and how much of its path, from none to
/// 1, was left as scanned for blocking nearly all the light.
#[derive(Debug, PartialEq)]
pub struct Repair {
    pub gains: Vec<(usize, [f32; 3])>,
    pub blocked: f64,
}

/// Why a line is given nothing back: too little of it lies on film to be measured, or it is wider than a repair reaches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unfit {
    Short,
    Wide,
}

/// A pixel near the path: its place in the window, how far along the path it lies, and how far off it.
struct Near {
    at: usize,
    along: f64,
    off: f64,
}

/// `path`, carried straight on `ends::PAST` each end `open` marks as within the film.
fn carried(mut path: Vec<At>, open: [bool; 2]) -> Vec<At> {
    for open in open {
        if open {
            let on: Vec<At> = onward(&path, ends::PAST).collect();
            path.splice(0..0, on.into_iter().rev());
        }
        path.reverse();
    }
    path
}

/// The window's pixels within `reach` of the path, each by the point of it nearest.
fn near(window: &Window, path: &[At], reach: f64) -> Vec<Near> {
    let (wide, high) = (window.width as isize, (window.pixels.len() / window.width) as isize);
    let bound = |v: &dyn Fn(&At) -> f64, n: isize| {
        let (low, top) = path.iter().map(v).fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(v), b.max(v)));
        ((low - reach) as isize).clamp(0, n)..((top + reach) as isize + 2).clamp(0, n)
    };
    let (columns, rows) = (bound(&|p| p.0, wide), bound(&|p| p.1, high));
    let r = reach.ceil() as isize + 1;
    // Each row from the first column the path reaches to the last: the box of a line aslant is mostly film far from it.
    let mut spans = vec![columns.end..columns.start; rows.len()];
    for p in path {
        let (cx, cy) = (p.0.round() as isize, p.1.round() as isize);
        for y in (cy - r).max(rows.start)..(cy + r + 1).min(rows.end) {
            let span = &mut spans[(y - rows.start) as usize];
            *span = span.start.min((cx - r).max(columns.start))..span.end.max((cx + r + 1).min(columns.end));
        }
    }
    let mut nearest: Vec<Vec<(f64, usize)>> = spans.iter().map(|span| vec![(f64::MAX, 0); span.len()]).collect();
    for (i, p) in path.iter().enumerate() {
        let (cx, cy) = (p.0.round() as isize, p.1.round() as isize);
        for y in (cy - r).max(rows.start)..(cy + r + 1).min(rows.end) {
            let at = (y - rows.start) as usize;
            for x in (cx - r).max(columns.start)..(cx + r + 1).min(columns.end) {
                let one = &mut nearest[at][(x - spans[at].start) as usize];
                let off = (x as f64 - p.0).powi(2) + (y as f64 - p.1).powi(2);
                if off < one.0 {
                    *one = (off, i);
                }
            }
        }
    }
    let ways = ways(path);
    let mut out = Vec::new();
    let held = rows.zip(spans.into_iter().zip(nearest)).flat_map(|(y, (span, row))| span.zip(row).map(move |(x, one)| (x, y, one)));
    for (x, y, (off, i)) in held.filter(|(_, _, (off, _))| *off < f64::MAX) {
        let (v, t) = ((x as f64 - path[i].0, y as f64 - path[i].1), ways[i]);
        let (past, off) = (v.0 * t.0 + v.1 * t.1, if off == 0.0 { 0.0 } else { v.1 * t.0 - v.0 * t.1 });
        let along = i as f64 + past;
        // Past an end, or inside a bend tighter than its own reach, a pixel lies on no one place of the path.
        if off.abs() <= reach && past.abs() <= 1.5 && along > -1.0 && along < path.len() as f64 {
            out.push(Near { at: (y * wide + x) as usize, along, off });
        }
    }
    out
}

/// What each pixel holds over the film's own tone about the path: read on each side, and drawn straight between them.
fn over_tone(v: &[f64], near: &[Near], film: &[bool], n: usize) -> Vec<f64> {
    let sides = [-1.0, 1.0].map(|side| {
        let (mut sum, mut count) = (vec![0.0; n], vec![0.0; n]);
        for ((v, p), _) in v.iter().zip(near).zip(film).filter(|((_, p), film)| **film && (FLANK.0..=FLANK.1).contains(&(p.off * side))) {
            let at = (p.along.round().max(0.0) as usize).min(n - 1);
            sum[at] += v;
            count[at] += 1.0;
        }
        let (sum, count) = (smoothed(&sum, TONE, Past::Nothing), smoothed(&count, TONE, Past::Nothing));
        sum.iter().zip(&count).map(|(s, c)| (*c > 1e-9).then(|| s / c)).collect::<Vec<Option<f64>>>()
    });
    let middle = (FLANK.0 + FLANK.1) / 2.0;
    let tone = |i: usize, off: f64| match (sides[0][i], sides[1][i]) {
        (Some(a), Some(b)) => Some((a * (middle - off) + b * (middle + off)) / (2.0 * middle)),
        (a, b) => a.or(b),
    };
    let over = |(v, p): (&f64, &Near)| {
        let along = p.along.clamp(0.0, n as f64 - 1.0);
        let (i, t) = (along as usize, along.fract());
        let (a, b) = (tone(i, p.off), tone((i + 1).min(n - 1), p.off));
        // No film either side: nothing tells the hair from what it lies on.
        a.zip(b).map_or(0.0, |(a, b)| v - a - (b - a) * t)
    };
    v.iter().zip(near).map(over).collect()
}

/// `window` with the hair along `path`, in its pixels, given its light back; `open` marks the ends far enough from the
/// scan's own edge to lie within the film.
pub fn repaired(window: &Window, path: &[At], open: [bool; 2]) -> Result<Repair, Unfit> {
    if path.len() < 3 * PIECE {
        return Err(Unfit::Short);
    }
    let log = |at: usize, c: usize| f64::from(window.pixels[at][c].max(LEAST)).ln();
    let mean = |at: usize| (0..3).map(|c| log(at, c)).sum::<f64>() / 3.0;
    let on = ends::on_film(window, &carried(path.to_vec(), open), open, &mean).ok_or(Unfit::Short)?;
    let n = on.path.len();
    let near = near(window, &on.path, BESIDE + REACH + 1.0);
    let grey: Vec<f64> = near.iter().map(|p| mean(p.at)).collect();
    let film: Vec<bool> = grey.iter().zip(&near).map(|(v, p)| !on.covered(p.along, *v)).collect();
    let over = over_tone(&grey, &near, &film, n);
    let sigma = fit::width(&over, &near).ok_or(Unfit::Short)?;
    if sigma > WIDEST {
        return Err(Unfit::Wide);
    }
    let (from, to) = ends::shown(&over, &near, sigma, &on);
    let pieces = fit::Pieces::of(&near, (from.max(0.0), to.min(n as f64)), sigma);
    let whole = pieces.fitted(&over, 0.0);
    let through: Vec<bool> = whole.iter().map(|a| a[0] > -BLOCKS).collect();
    let share = |along: f64| {
        let fade = |by: f64| (by / FADE + 0.5).clamp(0.0, 1.0);
        fade(along - from) * fade(to - along) * pieces.clear(&through, along)
    };
    // A dense hair on dark film reads as dark as a holder; under a holder, one whole side of the path is dark as well.
    let row = |p: &Near| (p.along.round().max(0.0) as usize).min(n - 1);
    let mut sides = vec![[0i32; 2]; n];
    for (p, film) in near.iter().zip(&film).filter(|(p, _)| (FLANK.0..=FLANK.1).contains(&p.off.abs())) {
        sides[row(p)][usize::from(p.off > 0.0)] += if *film { 1 } else { -1 };
    }
    let bare: Vec<bool> = near.iter().zip(&film).map(|(p, film)| *film || sides[row(p)].iter().all(|side| *side > 0)).collect();
    let mut gains = vec![[1.0f32; 3]; near.len()];
    for c in 0..3 {
        let v: Vec<f64> = near.iter().map(|p| log(p.at, c)).collect();
        let amounts = pieces.amounts(&over_tone(&v, &near, &film, n), &through);
        for ((gain, p), _) in gains.iter_mut().zip(&near).zip(&bare).filter(|((_, p), bare)| **bare && p.off.abs() <= REACH) {
            // A hair only blocks light.
            let blocked = pieces.at(&amounts, p).min(0.0) * share(p.along);
            gain[c] = (-blocked).exp() as f32;
        }
    }
    let gains = near.iter().zip(gains).filter(|(_, g)| *g != [1.0; 3]).map(|(p, g)| (p.at, g)).collect();
    Ok(Repair { gains, blocked: through.iter().filter(|t| !**t).count() as f64 / through.len() as f64 })
}

#[cfg(test)]
mod tests;
