//! What a hair blocks along its path, read against the film beside it in natural log light, and given back; what no light
//! can be given back to is filled from the film beside it.

use super::At;
use super::curve::{Past, onward, smoothed, ways};

mod ends;
mod fill;
mod fit;
pub(super) mod plane;
mod rest;
pub(super) use crate::scratch::MEDIAN_SHARE;
pub(super) use fit::median;
pub use rest::Lit;

/// How far off its path a hair's own light is given back.
pub const REACH: f64 = 5.5;
/// The film about a path a repair reads, in pixels.
pub const ABOUT: usize = 64;
/// The film beside a hair its tone is read on.
const FLANK: (f64, f64) = (REACH, 12.0);
/// Where the film's own grain is read as a hair would be, off the path either side.
const BESIDE: f64 = 12.0;
/// The pixels of path fitted together.
const PIECE: usize = 10;
/// The pixels an end within the film is carried past where the path stops, for the hair's own end to be looked for.
pub const OVER: usize = 16;
/// The pixels a fitted hair fades out over, at such an end.
const FADE: f64 = 6.0;
/// The normal weight the film's tone is averaged by along the path.
const TONE: f64 = 7.0;
/// The most a piece may block to be fitted with its neighbours, in natural log light: past it a tenth of the light is left,
/// and its dark would be read into theirs.
const DENSE: f64 = 2.3;
/// The widest line fitted, a normal curve's: a wider one is a bundle, whose hairs no one curve holds.
const WIDEST: f64 = 2.75;
/// The pixels of path a width is told on, and the least taken there, in natural log light, for it to be told.
const STRETCH: usize = 40;
const TOLD: f64 = 0.2;
/// The least light a logarithm is taken of.
const LEAST: f32 = 1e-6;

/// A window of the scan, in rows, and the film the hair lies on.
pub struct Window<'a> {
    pub pixels: &'a [[f32; 4]],
    pub width: usize,
}

/// What a path is laid on: a hair one curve fits, a bundle wider than one, or a mark too short to be measured.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Line,
    Wide,
    Mark,
}

/// The light the hair's own curve gives back, and what the rest of the repair is told by it.
struct First {
    /// Where the hair runs, from end to end, what it is at each place, and those whose own light no curve was fitted on.
    path: Vec<At>,
    kinds: Vec<Kind>,
    dense: Vec<bool>,
    /// Each pixel about the path in the window's order: whether it is film, and what the curve blocks there.
    near: Vec<(usize, bool, [f32; 3])>,
    on: Option<ends::OnFilm>,
    /// Where `path` starts along the path the holders are told on.
    from: usize,
}

impl First {
    fn at(&self, at: usize) -> Option<&(usize, bool, [f32; 3])> {
        self.near.binary_search_by_key(&at, |near| near.0).ok().map(|i| &self.near[i])
    }

    /// Whether the pixel at `at` is film, neither the holder nor what it covers.
    fn film(&self, at: usize, along: f32, light: f32) -> bool {
        match (self.at(at), &self.on) {
            (Some((_, film, _)), _) => *film,
            (None, Some(on)) => !on.covered(f64::from(along) + self.from as f64, light.into()),
            _ => true,
        }
    }

    fn blocked(&self, at: usize) -> Option<[f32; 3]> {
        self.at(at).map(|(.., blocked)| *blocked)
    }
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

/// The light each pixel changed holds once the hair along `path`, in the window's pixels, is repaired: none where no hair
/// shows. `open` marks the ends far enough from the scan's own edge to lie within the film.
pub fn repaired(window: &Window, path: &[At], open: [bool; 2]) -> Lit {
    let mark = || First { path: path.to_vec(), kinds: vec![Kind::Mark; path.len()], dense: vec![false; path.len()], near: Vec::new(), on: None, from: 0 };
    rest::finished(window, &fitted(window, path, open).unwrap_or_else(mark))
}

/// What the hair is along its path: a bundle where it is wider than a curve holds, and dark enough for its width to be told.
fn kinds(over: &[f64], near: &[Near], n: usize) -> Vec<Kind> {
    let middle = |k: usize| (k * STRETCH + STRETCH / 2).min(n - 1) as f64;
    let wide = |k: usize| fit::width(over, near, |along| (along - middle(k)).abs() <= STRETCH as f64).is_some_and(|(sigma, amount)| sigma > WIDEST && amount < -TOLD);
    let wide: Vec<bool> = (0..n.div_ceil(STRETCH)).map(wide).collect();
    // One stretch alone is a detail of the picture the hair runs over.
    let bundle = |k: usize| wide[k] && (wide.len() == 1 || (k > 0 && wide[k - 1]) || wide.get(k + 1) == Some(&true));
    let told: Vec<bool> = (0..wide.len()).map(bundle).collect();
    // The strands spread at its ends, where neither their width nor the film beside them reads as itself.
    let about = |i: usize| told[i.saturating_sub(STRETCH) / STRETCH] || told[(i + STRETCH).min(n - 1) / STRETCH];
    (0..n).map(|i| if about(i) { Kind::Wide } else { Kind::Line }).collect()
}

/// The hair along `path` fitted by its own curve; none where too little of it lies on film to be measured.
fn fitted(window: &Window, path: &[At], open: [bool; 2]) -> Option<First> {
    if path.len() < 3 * PIECE {
        return None;
    }
    let log = |at: usize, c: usize| f64::from(window.pixels[at][c].max(LEAST)).ln();
    let mean = |at: usize| (0..3).map(|c| log(at, c)).sum::<f64>() / 3.0;
    let on = ends::on_film(window, &carried(path.to_vec(), open), open, &mean)?;
    let n = on.path.len();
    let near = near(window, &on.path, BESIDE + REACH + 1.0);
    let grey: Vec<f64> = near.iter().map(|p| mean(p.at)).collect();
    let film: Vec<bool> = grey.iter().zip(&near).map(|(v, p)| !on.covered(p.along, *v)).collect();
    let over = over_tone(&grey, &near, &film, n);
    let kinds = kinds(&over, &near, n);
    let line = |along: f64| kinds[(along.round().max(0.0) as usize).min(n - 1)] == Kind::Line;
    // Beside a bundle its own hairs already widen the line. A bundle alone is fitted by no curve, its ends told by the widest.
    let alone = |along: f64| [-1.0, 0.0, 1.0].iter().all(|by| line(along + by * STRETCH as f64));
    let sigma = fit::width(&over, &near, alone).or_else(|| fit::width(&over, &near, line)).map_or(WIDEST, |(sigma, _)| sigma.min(WIDEST));
    let (from, to) = ends::shown(&over, &near, sigma, &on);
    // A dense hair on dark film reads as dark as a holder; under a holder, one whole side of the path is dark as well.
    let row = |p: &Near| (p.along.round().max(0.0) as usize).min(n - 1);
    let mut sides = vec![[0i32; 2]; n];
    for (p, film) in near.iter().zip(&film).filter(|(p, _)| (FLANK.0..=FLANK.1).contains(&p.off.abs())) {
        sides[row(p)][usize::from(p.off > 0.0)] += if *film { 1 } else { -1 };
    }
    let bare: Vec<bool> = near.iter().zip(&film).map(|(p, film)| *film || sides[row(p)].iter().all(|side| *side > 0)).collect();
    let mut blocked = vec![[0.0f32; 3]; near.len()];
    let mut dense = vec![false; n];
    if kinds.contains(&Kind::Line) {
        let pieces = fit::Pieces::of(&near, (from.max(0.0), to.min(n as f64)), sigma);
        let through: Vec<bool> = pieces.fitted(&over, 0.0).iter().map(|a| a[0] > -DENSE).collect();
        let fade = |by: f64| (by / FADE + 0.5).clamp(0.0, 1.0);
        let share = |along: f64| fade(along - from) * fade(to - along);
        for c in 0..3 {
            let v: Vec<f64> = near.iter().map(|p| log(p.at, c)).collect();
            let amounts = pieces.amounts(&over_tone(&v, &near, &film, n), &through);
            for ((blocked, p), _) in blocked.iter_mut().zip(&near).zip(&bare).filter(|((_, p), bare)| **bare && line(p.along) && p.off.abs() <= REACH) {
                // A hair only blocks light.
                blocked[c] = (-pieces.at(&amounts, p).min(0.0) * share(p.along)) as f32;
            }
        }
        dense = (0..n).map(|i| !through[pieces.of_place(i as f64)]).collect();
    }
    let (first, last) = (from.max(0.0) as usize, (to.min(n as f64) as usize).max(from.max(0.0) as usize + 2).min(n));
    Some(First {
        path: on.path[first..last].to_vec(),
        kinds: kinds[first..last].to_vec(),
        dense: dense[first..last].to_vec(),
        near: near.iter().zip(bare).zip(blocked).map(|((p, film), blocked)| (p.at, film, blocked)).collect(),
        on: Some(on),
        from: first,
    })
}

#[cfg(test)]
mod tests;
