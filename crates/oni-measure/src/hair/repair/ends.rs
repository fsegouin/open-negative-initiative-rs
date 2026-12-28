//! Where a hair stops: at its own end within the film, at the scan's edge, or where the holder covers it.

use super::{At, Near, OVER, REACH, Window, fit::curve, fit::median, near};

/// How much darker than the film a holder reads, in natural log light. A tone of the picture may be as dark: the hair
/// shows on it, and under a holder it does not.
const HOLDER: f64 = 2.0;
/// The pixels of a path a holder is looked for on from its end, and those past where it stops, a holder being that near.
const SOUGHT: usize = 80;
pub const PAST: usize = OVER + 8;
/// The pixels within a holder's edge its blur leaves a hair showing on, and those past it the blur still darkens.
const WITHIN: usize = 8;
const BLUR: usize = 3;
/// How far off its path a hair is at its darkest.
const CORE: f64 = 1.5;

/// A holder about an end of the path: where along it, and the light a pixel there stays under.
struct Holder {
    from: f64,
    to: f64,
    dark: f64,
}

/// A path on film alone, and what lies past it.
pub struct OnFilm {
    pub path: Vec<At>,
    /// The ends the hair may stop short of, and those a holder covers.
    pub open: [bool; 2],
    held: [bool; 2],
    holders: Vec<Holder>,
}

impl OnFilm {
    pub fn covered(&self, along: f64, light: f64) -> bool {
        self.holders.iter().any(|h| (h.from..=h.to).contains(&along) && light <= h.dark)
    }
}

/// `path`, carried `PAST` the ends `open` marks as within the film, without what a holder covers of it and kept `OVER`
/// past the others. None when too little of it lies on film.
pub fn on_film(window: &Window, path: &[At], open: [bool; 2], light: &dyn Fn(usize) -> f64) -> Option<OnFilm> {
    let n = path.len();
    // The film one side, the hair's middle and the film the other side, a row of the path at a time.
    let mut rows = vec![[const { Vec::new() }; 3]; n];
    for p in near(window, path, 12.0) {
        let row = &mut rows[(p.along.round().max(0.0) as usize).min(n - 1)];
        if p.off.abs() >= REACH {
            row[if p.off < 0.0 { 0 } else { 2 }].push(light(p.at));
        } else if p.off.abs() <= CORE {
            row[1].push(light(p.at));
        }
    }
    let middle = |mut row: Vec<f64>| (!row.is_empty()).then(|| median(&mut row));
    let read = |row: [Vec<f64>; 3]| {
        let [a, core, b] = row.map(middle);
        // A path slanted to the holder's edge meets it on one side first: the two sides count alike.
        let tone = a.zip(b).map(|(a, b)| (a + b) / 2.0).or(a).or(b);
        (tone, core.zip(tone).map(|(core, tone)| core - tone))
    };
    let (tone, line): (Vec<Option<f64>>, Vec<Option<f64>>) = rows.into_iter().map(read).unzip();
    // From an end inward: the rows a holder covers, and the light it stays under.
    let covered = |back: bool, open: bool| {
        let row = |i: usize| if back { n - 1 - i } else { i };
        let own = if open { PAST } else { 0 };
        let mut film: Vec<f64> = (own + SOUGHT / 4..(own + 2 * SOUGHT).min(n)).filter_map(|i| tone[row(i)]).collect();
        film.sort_by(f64::total_cmp);
        // The lighter of them: a path may run far under the holder.
        let dark = film.get(film.len() * 3 / 4)? - HOLDER;
        let covered = (0..(own + SOUGHT).min(n)).take_while(|&i| tone[row(i)].is_none_or(|t| t < dark)).count();
        // What the hair takes of the light there, on the path followed alone, and on the film.
        let shown = |rows: std::ops::Range<usize>| middle(rows.filter_map(|i| line[row(i)]).collect()).unwrap_or(0.0);
        let (there, whole) = (shown(own..covered.saturating_sub(WITHIN)), shown(covered.max(own) + BLUR..n));
        (covered > 0 && there * whole.signum() <= whole.abs() / 2.0).then_some((covered + BLUR, dark))
    };
    let ends = [covered(false, open[0]), covered(true, open[1])];
    let gone = [0, 1].map(|end| ends[end].map_or(if open[end] { PAST - OVER } else { 0 }, |(covered, _)| covered));
    if gone[0] + gone[1] + 3 * super::PIECE > n {
        return None;
    }
    let (kept, sought) = ((n - gone[0] - gone[1]) as f64, SOUGHT as f64);
    let first = ends[0].map(|(_, dark)| Holder { from: f64::MIN, to: sought, dark });
    let last = ends[1].map(|(_, dark)| Holder { from: kept - sought, to: f64::MAX, dark });
    Some(OnFilm {
        path: path[gone[0]..n - gone[1]].to_vec(),
        // A path followed under the holder reaches its edge; one that stops before it may have ended there.
        open: [0, 1].map(|end| open[end] && gone[end] < PAST),
        held: ends.map(|end| end.is_some()),
        holders: first.into_iter().chain(last).collect(),
    })
}

/// Where a hair shows from and to along its carried path: at an end within the film, the cut that best parts its own
/// amount from none; past an end at the edge of either, or where it goes on under a holder, everywhere.
pub fn shown(over: &[f64], near: &[Near], sigma: f64, on: &OnFilm) -> (f64, f64) {
    let n = on.path.len();
    let (mut sum, mut whole) = (vec![0.0; n], vec![0.0; n]);
    for (v, p) in over.iter().zip(near).filter(|(_, p)| p.off.abs() <= REACH) {
        let (at, c) = ((p.along.round().max(0.0) as usize).min(n - 1), curve(p.off, sigma)[0]);
        sum[at] += v * c;
        whole[at] += c * c;
    }
    let mut amounts: Vec<f64> = sum.iter().zip(&whole).map(|(s, w)| s / w.max(1e-9)).collect();
    let cut = |amounts: &[f64], held: bool| {
        let own = median(&mut amounts[OVER..(OVER + 40).min(amounts.len())].to_vec());
        let mut inward = 0.0;
        let mut best = (f64::MIN, 0);
        for (i, a) in amounts.iter().enumerate().rev() {
            inward += (a - own / 2.0) * own.signum();
            if i < OVER + 24 && inward >= best.0 {
                best = (inward, i);
            }
        }
        if held && best.1 < BLUR { f64::NEG_INFINITY } else { best.1 as f64 }
    };
    let from = if on.open[0] { cut(&amounts, on.held[0]) } else { f64::NEG_INFINITY };
    amounts.reverse();
    let to = if on.open[1] { n as f64 - cut(&amounts, on.held[1]) } else { f64::INFINITY };
    (from, to)
}
