//! A piece of the scan as planes of one number a pixel, and the few ways a repair reads them: averaged, carried under a
//! hole, parted into the marks that hold together. Only the film counts, whatever else lies in the piece.

use super::MEDIAN_SHARE;
use std::ops::Range;

/// The rounds a tone is carried under a hole for, and how far past a round's own answer each goes.
const ROUNDS: usize = 90;
const AHEAD: f32 = 1.8;
/// The width a hole's tone is first drawn from, wider than any a repair makes.
const FROM: f64 = 12.0;

/// The pixels of a plane, in rows, and which of them are film.
pub struct Plane {
    pub wide: usize,
    pub high: usize,
    pub film: Vec<bool>,
}

fn weights(sigma: f64) -> Vec<f32> {
    let reach = (4.0 * sigma).ceil() as i32;
    let all: Vec<f64> = (-reach..=reach).map(|o| (-f64::from(o * o) / 2.0 / (sigma * sigma)).exp()).collect();
    let whole: f64 = all.iter().sum();
    all.iter().map(|w| (w / whole) as f32).collect()
}

/// `v` averaged by a normal weight `sigma` wide, nothing past its edges.
fn blurred(v: &[f32], wide: usize, sigma: f64) -> Vec<f32> {
    let weight = weights(sigma);
    let (reach, high) = (weight.len() / 2, v.len() / wide);
    let mut down = vec![0.0f32; v.len()];
    for (y, row) in down.chunks_exact_mut(wide).enumerate() {
        for (k, w) in weight.iter().enumerate().filter(|(k, _)| (reach..reach + high).contains(&(y + k))) {
            row.iter_mut().zip(&v[(y + k - reach) * wide..][..wide]).for_each(|(o, v)| *o += w * v);
        }
    }
    let mut out = vec![0.0f32; v.len()];
    let mut padded = vec![0.0f32; wide + 2 * reach];
    for (to, from) in out.chunks_exact_mut(wide).zip(down.chunks_exact(wide)) {
        padded[reach..reach + wide].copy_from_slice(from);
        for (k, w) in weight.iter().enumerate() {
            to.iter_mut().zip(&padded[k..]).for_each(|(o, v)| *o += w * v);
        }
    }
    out
}

pub fn quantile(v: &mut [f32], share: f64) -> f32 {
    if v.is_empty() {
        return 0.0;
    }
    let at = ((v.len() - 1) as f64 * share).round() as usize;
    *v.select_nth_unstable_by(at, f32::total_cmp).1
}

/// The normal deviation that half of `v` stays within, about its middle.
pub fn spread(v: &[f32]) -> f32 {
    let middle = quantile(&mut v.to_vec(), 0.5);
    quantile(&mut v.iter().map(|v| (v - middle).abs()).collect::<Vec<_>>(), 0.5) / MEDIAN_SHARE as f32
}

impl Plane {
    /// `v` averaged over the film `keep` holds; nothing where it holds none near.
    pub fn averaged(&self, v: &[f32], keep: impl Fn(usize) -> bool, sigma: f64) -> Vec<f32> {
        let held: Vec<f32> = self.film.iter().enumerate().map(|(i, film)| f32::from(u8::from(*film && keep(i)))).collect();
        let sum = blurred(&v.iter().zip(&held).map(|(v, k)| if *k > 0.0 { *v } else { 0.0 }).collect::<Vec<_>>(), self.wide, sigma);
        sum.iter().zip(blurred(&held, self.wide, sigma)).map(|(s, k)| if k > 1e-6 { s / k } else { 0.0 }).collect()
    }

    /// The film's tone in `v`, smoothed over `sigma` and carried under `hole` from its edge, as level as its edge lets it.
    pub fn tone(&self, v: &[f32], hole: &[bool], sigma: f64) -> Vec<f32> {
        let mut out = self.averaged(v, |i| !hole[i], sigma);
        let under: Vec<usize> = (0..v.len()).filter(|&i| hole[i] && self.film[i]).collect();
        if under.is_empty() {
            return out;
        }
        let from = self.averaged(v, |i| !hole[i], FROM);
        under.iter().for_each(|&i| out[i] = from[i]);
        let beside: Vec<([usize; 4], usize)> = under.iter().map(|&i| self.beside(i)).collect();
        for _ in 0..ROUNDS {
            for (&i, (near, n)) in under.iter().zip(&beside).filter(|(_, (_, n))| *n > 0) {
                let level = near[..*n].iter().map(|&j| out[j]).sum::<f32>() / *n as f32;
                out[i] += AHEAD * (level - out[i]);
            }
        }
        out
    }

    /// The film pixels against a side of pixel `i`, and how many.
    fn beside(&self, i: usize) -> ([usize; 4], usize) {
        let (x, y) = (i % self.wide, i / self.wide);
        let (mut near, mut n) = ([0; 4], 0);
        for (there, j) in [(x > 0, i.wrapping_sub(1)), (x + 1 < self.wide, i + 1), (y > 0, i.wrapping_sub(self.wide)), (y + 1 < self.high, i + self.wide)] {
            if there && self.film[j] {
                near[n] = j;
                n += 1;
            }
        }
        (near, n)
    }

    /// `mask` with every film pixel against a side of it.
    pub fn grown(&self, mask: &[bool]) -> Vec<bool> {
        (0..mask.len()).map(|i| self.film[i] && (mask[i] || { let (near, n) = self.beside(i); near[..n].iter().any(|&j| mask[j]) })).collect()
    }

    /// The pixels about pixel `i`, itself among them, up to `by` off it either way.
    pub fn about(&self, i: usize, by: usize) -> impl Iterator<Item = usize> + use<> {
        let around = |at: usize, n: usize| -> Range<usize> { at.saturating_sub(by)..(at + by + 1).min(n) };
        let (wide, columns, rows) = (self.wide, around(i % self.wide, self.wide), around(i / self.wide, self.high));
        rows.flat_map(move |y| columns.clone().map(move |x| y * wide + x))
    }

    /// The marks of `mask`, each its pixels, that hold together by a side or a corner.
    pub fn marks(&self, mask: &[bool]) -> Vec<Vec<usize>> {
        let mut left = mask.to_vec();
        let mut out = Vec::new();
        for first in 0..mask.len() {
            if !std::mem::take(&mut left[first]) {
                continue;
            }
            let (mut mark, mut next) = (vec![first], 0);
            while next < mark.len() {
                for j in self.about(mark[next], 1) {
                    if std::mem::take(&mut left[j]) {
                        mark.push(j);
                    }
                }
                next += 1;
            }
            out.push(mark);
        }
        out
    }
}
