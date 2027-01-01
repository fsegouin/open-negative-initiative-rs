//! A hair's amount along its path: fitted piece by piece, then its pieces joined as strongly as the grain asks.

use super::{BESIDE, FLANK, Near, PIECE, REACH};
use crate::scratch::{MEDIAN_SHARE, solved};

/// How a hair is let vary, as a share of its own amount: from a piece to the next, and about the path's own where it has
/// one. Its amount, its place in pixels, its width.
const VARIES: [(f64, Option<f64>); 3] = [(0.15, None), (0.10, Some(0.4)), (0.06, Some(0.2))];

pub fn median(v: &mut [f64]) -> f64 {
    let (middle, odd) = (v.len() / 2, v.len() % 2 == 1);
    let (below, one, _) = v.select_nth_unstable_by(middle, f64::total_cmp);
    if odd { *one } else { (*one + below.iter().copied().fold(f64::MIN, f64::max)) / 2.0 }
}

/// The width of the hair across its path where `on` holds, a normal curve's, and what it takes at its middle: the ones nearest
/// what all its pixels hold over the film.
pub fn width(over: &[f64], near: &[Near], on: impl Fn(f64) -> bool) -> Option<(f64, f64)> {
    let pixels: Vec<(f64, f64)> = near.iter().zip(over).filter(|(p, _)| p.off.abs() <= FLANK.1 && on(p.along)).map(|(p, v)| (p.off, *v)).collect();
    let fitted = |sigma: f64| {
        let (mut cc, mut c1, mut cv, mut v1) = (0.0, 0.0, 0.0, 0.0);
        for (off, v) in &pixels {
            let c = (-off * off / 2.0 / (sigma * sigma)).exp();
            (cc, c1, cv, v1) = (cc + c * c, c1 + c, cv + c * v, v1 + v);
        }
        let (n, whole) = (pixels.len() as f64, cc * pixels.len() as f64 - c1 * c1);
        let (amount, ground) = ((n * cv - c1 * v1) / whole, (cc * v1 - c1 * cv) / whole);
        (-(amount * cv + ground * v1), amount)
    };
    let widths = (0..=88).map(|i| 0.6 + 0.05 * f64::from(i)).map(|sigma| (sigma, fitted(sigma)));
    (!pixels.is_empty()).then(|| widths.min_by(|(_, a), (_, b)| a.0.total_cmp(&b.0)).map(|(sigma, (_, amount))| (sigma, amount)).expect("eighty-nine widths"))
}

/// The hair's curve at `off` from its middle, then what a small error of its place and of its width adds.
pub fn curve(off: f64, sigma: f64) -> [f64; 3] {
    let c = (-off * off / 2.0 / (sigma * sigma)).exp();
    [c, c * off, c * (off * off / (sigma * sigma) - 1.0)]
}

/// The path in pieces of `PIECE` pixels, each by its middle, with the pixels about it.
pub struct Pieces<'a> {
    near: &'a [Near],
    sigma: f64,
    middles: Vec<f64>,
    of: Vec<Vec<usize>>,
}

impl<'a> Pieces<'a> {
    /// The pieces of the path from `from` to `to` along it, where its hair shows, none of the film past them read as hair.
    pub fn of(near: &'a [Near], (from, to): (f64, f64), sigma: f64) -> Self {
        let half = PIECE as f64 / 2.0;
        let middles: Vec<f64> = (0..((to - from) as usize / PIECE).max(1)).map(|i| from + half + (i * PIECE) as f64).collect();
        let mut of = vec![Vec::new(); middles.len()];
        for (i, p) in near.iter().enumerate().filter(|(_, p)| p.along >= from && p.along < to) {
            // The last piece takes what is left of the path past it.
            of[((p.along - from) as usize / PIECE).min(middles.len() - 1)].push(i);
        }
        Pieces { near, sigma, middles, of }
    }

    /// The piece a place along the path lies in, the nearest past either end.
    pub fn of_place(&self, along: f64) -> usize {
        ((along - self.middles[0]) / PIECE as f64).round().clamp(0.0, self.middles.len() as f64 - 1.0) as usize
    }

    /// Each piece fitted on `over` as a hair `beside` the path would be: its amount, its place and its width, the last two
    /// told only as far as a piece can tell them.
    pub fn fitted(&self, over: &[f64], beside: f64) -> Vec<[f64; 3]> {
        let fit = |pixels: &Vec<usize>| {
            let mut sums = [[0.0; 4]; 3];
            for &i in pixels {
                let off = self.near[i].off - beside;
                if off.abs() > REACH {
                    continue;
                }
                let basis = curve(off, self.sigma);
                for (row, b) in sums.iter_mut().zip(basis) {
                    (0..3).for_each(|j| row[j] += b * basis[j]);
                    row[3] += b * over[i];
                }
            }
            for (i, held) in [2e-6, 1e-6 + 0.05 * sums[1][1], 1e-6 + 0.05 * sums[2][2]].into_iter().enumerate() {
                sums[i][i] += held;
            }
            solved(sums).unwrap_or([0.0; 3])
        };
        self.of.iter().map(fit).collect()
    }

    /// The hair's amount, place and width at each piece, in the noise the film's own grain gives a fit beside it; a piece
    /// `through` tells from too dense a one takes its neighbours', and none of its dark reaches theirs.
    pub fn amounts(&self, over: &[f64], through: &[bool]) -> [Vec<f64>; 3] {
        let fits = self.fitted(over, 0.0);
        let sides: Vec<[f64; 3]> = [-BESIDE, BESIDE].iter().flat_map(|beside| self.fitted(over, *beside)).collect();
        // A side off the scan fits to nothing, which is no grain.
        let noise = |q: usize| {
            let mut read: Vec<f64> = sides.iter().map(|s| s[q].abs()).filter(|a| *a > 0.0).collect();
            if read.is_empty() { 1e-4 } else { (median(&mut read) / MEDIAN_SHARE).max(1e-4) }
        };
        let clear: Vec<usize> = (0..fits.len()).filter(|&i| through[i]).collect();
        let mut out = [0, 1, 2].map(|_| vec![0.0; fits.len()]);
        if clear.is_empty() {
            return out;
        }
        let size = median(&mut clear.iter().map(|&i| fits[i][0].abs()).collect::<Vec<_>>()).max(noise(0) / 2.0);
        let unit = [size, size / (self.sigma * self.sigma), size];
        for run in clear.chunk_by(|a, b| a + 1 == *b) {
            for (q, (step, pull)) in VARIES.iter().enumerate() {
                let v: Vec<f64> = run.iter().map(|&i| fits[i][q]).collect();
                let joined = joined(&v, noise(q), step * unit[q], pull.map(|p| p * unit[q]));
                run.iter().zip(joined).for_each(|(&i, v)| out[q][i] = v);
            }
        }
        for i in (0..fits.len()).filter(|&i| !through[i]) {
            let (before, after) = (clear.iter().rev().find(|&&k| k < i), clear.iter().find(|&&k| k > i));
            let (Some(&a), Some(&b)) = (before.or(after), after.or(before)) else { continue };
            let t = if a == b { 0.0 } else { (i - a) as f64 / (b - a) as f64 };
            out.iter_mut().for_each(|q| q[i] = q[a] + (q[b] - q[a]) * t);
        }
        // Nothing is told of the place or the width of a hair whose amount went to none.
        for i in 0..fits.len() {
            if out[0][i] == 0.0 {
                (out[1][i], out[2][i]) = (0.0, 0.0);
            }
        }
        out
    }

    /// Where `along` lies among the pieces' middles: the two it lies between and how far from the first.
    fn between(&self, along: f64) -> (usize, usize, f64) {
        let place = ((along - self.middles[0]) / PIECE as f64).clamp(0.0, self.middles.len() as f64 - 1.0);
        let low = place as usize;
        (low, (low + 1).min(self.middles.len() - 1), place - low as f64)
    }

    /// What the hair of `amounts` blocks at a pixel, in natural log light.
    pub fn at(&self, amounts: &[Vec<f64>; 3], p: &Near) -> f64 {
        let (a, b, t) = self.between(p.along);
        amounts.iter().zip(curve(p.off, self.sigma)).map(|(q, c)| (q[a] + (q[b] - q[a]) * t) * c).sum()
    }
}

/// Pieces joined into a walk whose steps are `step` large against a `noise` in each, drawn to none within `pull` where it
/// has one, else shrunk by the noise it is left with, so an amount no larger than it goes to none.
fn joined(v: &[f64], noise: f64, step: f64, pull: Option<f64>) -> Vec<f64> {
    let (w, k) = (1.0 / (noise * noise), 1.0 / step.max(1e-6).powi(2));
    let last = v.len() - 1;
    let own = |i: usize| w + pull.map_or(0.0, |p| 1.0 / (p * p)) + k * (f64::from(u8::from(i > 0)) + f64::from(u8::from(i < last)));
    // The walk's equations are three diagonals: each piece weighed with all before it, then with all after it.
    let run = |order: &mut dyn Iterator<Item = usize>| {
        let (mut weight, mut sum) = (vec![0.0; v.len()], vec![0.0; v.len()]);
        let mut before: Option<(f64, f64)> = None;
        for i in order {
            (weight[i], sum[i]) = before.map_or((own(i), w * v[i]), |(b, s)| (own(i) - k * k / b, w * v[i] + k * s / b));
            before = Some((weight[i], sum[i]));
        }
        (weight, sum)
    };
    let ((ahead, from), (behind, back)) = (run(&mut (0..v.len())), run(&mut (0..v.len()).rev()));
    let one = |i: usize| {
        let weight = ahead[i] + behind[i] - own(i);
        let value = (from[i] + back[i] - w * v[i]) / weight;
        if pull.is_some() { value } else { value * (1.0 - 1.0 / weight / (value * value).max(1e-12)).max(0.0) }
    };
    (0..v.len()).map(one).collect()
}
