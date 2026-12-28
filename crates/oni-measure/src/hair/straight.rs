//! A nearly straight dark line too faint for its curve to be followed step by step: found in the best of every direction
//! about a click, then carried on along itself, where its straightness tells it from the grain over a faint stretch.

use super::At;
use super::follow::{Followed, SNAP};
use super::repair::{MEDIAN_SHARE, median};
use super::scan::Scan;

/// The pixels along a line read as one: shorter than any bend it takes, long enough for few of them to tell a line.
const CUT: usize = 12;
/// The cuts looked at either side of a click, and past each end of a line as it is carried on.
const ARM: usize = 20;
/// The directions tried over half a turn, one a degree: at the end of an arm the nearest is 2 pixels off.
const TRIED: usize = 180;
/// The line's own profile, and the film read on each side of it.
const ACROSS: f64 = 1.1;
const FLANK: (f64, f64) = (4.5, 9.0);
/// How far off the axis a cut's noise is read, in pixels, and over how many cuts either side.
const NOISE: usize = 14;
const AROUND: usize = 4;
/// The least noise, in natural log light, and the most a cut counts for in it, so that a speck of dust is no line.
const LEAST: f64 = 0.004;
const MOST: f64 = 4.0;
/// The evidence a cut must hold to lengthen a line, where its direction is sought and once it is known.
const SOUGHT: f64 = 0.7;
const SHOWS: f64 = 1.1;
/// The same between two clicks, whose line needs no telling from every other the grain offers.
const JOINS: f64 = 0.8;
/// What it must add up to there: on grain alone, one pair of clicks in a thousand does.
const JOINED: f64 = 5.0;
/// What a line may lose over a faint stretch before it has ended, and what makes one: lost, then gained again past it.
pub(super) const LOST: f64 = 8.0;
const REGAINED: f64 = 3.0;
/// How far off its own straight run a line is looked for as it is carried on, in half pixels, and what one aside costs a cut.
const ASIDE: usize = 10;
const TURNING: f64 = 0.4;
/// Past a faint stretch, how far a line's direction may have turned, in radians, and how far beside it another one runs.
const KINK: f64 = 0.08;
pub(super) const APART: f64 = 4.0;
/// How far off its line a path may lie as its evidence is weighed, in half pixels.
const NEAR: usize = 2;
/// The pixels a line's direction at its end is told on.
const SPAN: usize = 200;
/// The fewest cuts that make a line.
const FEWEST: usize = 5;
/// The widest line taken, a normal curve's: past it a light rim about a subject shows as one.
const WIDEST: f64 = 2.2;
/// What plain film adds up to for one click in twelve: taken off, a line's strength reads on the scale a hair's does.
const GRAIN: f64 = 2.0;
/// The rounds a line is carried on for: the longest scan's diagonal, an arm a round.
const ROUNDS: usize = 60;

/// Places a pixel apart, each with the way across.
type Axis = Vec<(At, At)>;

fn across(path: &[At]) -> Axis {
    let last = path.len() - 1;
    let way = |i: usize| {
        let (a, b) = (path[i.saturating_sub(CUT / 2)], path[(i + CUT / 2).min(last)]);
        let long = (b.0 - a.0).hypot(b.1 - a.1).max(1e-9);
        ((a.1 - b.1) / long, (b.0 - a.0) / long)
    };
    (0..path.len()).map(|i| (path[i], way(i))).collect()
}

/// The places of `axis` its cut `k` of `n` holds.
fn cut(axis: usize, n: usize, k: usize) -> std::ops::Range<usize> {
    axis * k / n..axis * (k + 1) / n
}

/// How much darker each cut of `axis` reads than the film on both its sides, by rows of `1 / fine` pixel up to `reach` rows off
/// it, in the noise about it; none where it leaves the scan.
fn read(scan: &mut Scan, axis: &Axis, reach: usize, fine: usize) -> Result<Vec<Option<Vec<f64>>>, String> {
    scan.wanted()?;
    let (half, far) = (NOISE * fine, FLANK.1 as usize * fine);
    let (rows, core) = (2 * (half + far) + 1, 3 * fine as isize);
    let weight: Vec<f64> = (-core..=core).map(|i| (-(i as f64 / fine as f64).powi(2) / 2.0 / (ACROSS * ACROSS)).exp()).collect();
    let whole: f64 = weight.iter().sum();
    let n = (axis.len() / CUT).max(1);
    let mut raw = Vec::with_capacity(n);
    for k in 0..n {
        let places = &axis[cut(axis.len(), n, k)];
        if !places.iter().all(|(p, _)| scan.holds(*p)) {
            raw.push(None);
            continue;
        }
        let mut sums = vec![0.0; rows + 1];
        for r in 0..rows {
            let off = (r as f64 - (half + far) as f64) / fine as f64;
            let mut light = 0.0;
            for ((x, y), (nx, ny)) in places {
                light += scan.at(x + nx * off, y + ny * off)?;
            }
            sums[r + 1] = sums[r] + light / places.len() as f64;
        }
        let mean = |from: usize, to: usize| (sums[to + 1] - sums[from]) / (to + 1 - from) as f64;
        let near = (FLANK.0 * fine as f64) as usize;
        let dark = |i: usize| {
            let m = i + far;
            let line: f64 = weight.iter().zip(m - core as usize..).map(|(w, r)| w * (sums[r + 1] - sums[r])).sum::<f64>() / whole;
            // Against the darker side, an edge of the picture is no line.
            mean(m - far, m - near).min(mean(m + near, m + far)) - line
        };
        raw.push(Some((0..=2 * half).map(dark).collect::<Vec<f64>>()));
    }
    let noise = |k: usize| {
        let near = raw[k.saturating_sub(AROUND)..(k + AROUND + 1).min(n)].iter().flatten();
        let mut some: Vec<f64> = near.flat_map(|row| row.iter().step_by(fine)).copied().collect();
        let middle = median(&mut some);
        some.iter_mut().for_each(|v| *v = (*v - middle).abs());
        (middle, (median(&mut some) / MEDIAN_SHARE).max(LEAST))
    };
    let told = |(k, row): (usize, &Option<Vec<f64>>)| {
        let row = row.as_ref()?;
        let (middle, noise) = noise(k);
        Some(row[half - reach..=half + reach].iter().map(|v| ((v - middle) / noise).clamp(-MOST, MOST)).collect())
    };
    Ok(raw.iter().enumerate().map(told).collect())
}

/// How far a line runs one way from a click: what it adds up to, the cuts it holds, and where it went on past a faint
/// stretch, each as it stood before one and the cut it shows again from.
#[derive(Default)]
struct Arm {
    sum: f64,
    cuts: usize,
    past: Vec<(f64, usize, usize)>,
}

fn arm(gains: impl Iterator<Item = f64>) -> Arm {
    let (mut arm, mut sum, mut least) = (Arm::default(), 0.0, (0.0, 0));
    for (i, gain) in gains.enumerate() {
        sum += gain;
        if sum < least.0 {
            least = (sum, i + 1);
        }
        let faint = least.0 <= arm.sum - REGAINED;
        // Past a faint stretch the grain alone gains a little now and then: a line gains more.
        if sum > arm.sum && (!faint || sum >= arm.sum + REGAINED) {
            if faint {
                arm.past.push((arm.sum, arm.cuts, least.1));
            }
            (arm.sum, arm.cuts, least) = (sum, i + 1, (sum, i + 1));
        }
        if sum < arm.sum - LOST {
            break;
        }
    }
    arm
}

/// The two arms of a line from cut `on`, which neither holds.
fn arms(gains: &[f64], on: usize) -> [Arm; 2] {
    [arm(gains[..on].iter().rev().copied()), arm(gains[on + 1..].iter().copied())]
}

/// The straight run through a click that holds the most evidence, a point a pixel.
fn seeded(scan: &mut Scan, click: At) -> Result<Vec<At>, String> {
    let half = (ARM * CUT) as f64;
    let mut best: (f64, Vec<At>) = (f64::MIN, Vec::new());
    for turn in 0..TRIED {
        let (sin, cos) = (std::f64::consts::PI * turn as f64 / TRIED as f64).sin_cos();
        let at = |i: usize, off: f64| {
            let along = i as f64 - half + 0.5;
            (click.0 + cos * along - sin * off, click.1 + sin * along + cos * off)
        };
        let axis = (0..2 * ARM * CUT).map(|i| (at(i, 0.0), (-sin, cos))).collect();
        let cuts = read(scan, &axis, SNAP as usize, 1)?;
        for row in 0..=2 * SNAP as usize {
            let gains: Vec<f64> = cuts.iter().map(|cut| cut.as_ref().map_or(-LOST, |cut| cut[row]) - SOUGHT).collect();
            for on in [ARM - 1, ARM] {
                let [back, ahead] = arms(&gains, on);
                // Of two lines in reach, the one under the click.
                let off = row as f64 - SNAP;
                let sum = (gains[on] + back.sum + ahead.sum) * (1.0 - off.abs() / (2.0 * SNAP));
                if sum > best.0 {
                    let held = (on - back.cuts) * CUT..(on + 1 + ahead.cuts) * CUT;
                    best = (sum, held.map(|i| at(i, off)).collect());
                }
            }
        }
    }
    Ok(best.1)
}

/// Whether what a path holds from its place `again` on is another line than what it holds up to `end`: it runs another way,
/// or on beside the first.
fn another(scan: &mut Scan, path: &[At], end: usize, again: usize) -> Result<bool, String> {
    let way = |from: At, to: At| {
        let long = (to.0 - from.0).hypot(to.1 - from.1).max(1e-9);
        ((to.0 - from.0) / long, (to.1 - from.1) / long)
    };
    // The path crosses to a line it meets at a slant: that line's own way is told further on.
    let far = (again + SPAN).min(path.len() - 1);
    let on = path[usize::midpoint(again, far)];
    let (one, other) = (way(path[end.saturating_sub(SPAN / 2)], path[end]), way(on, path[far]));
    if (one.0 * other.1 - one.1 * other.0).abs() > KINK {
        return Ok(true);
    }
    let back = (1..=2 * ARM * CUT).map(|k| (on.0 - other.0 * k as f64, on.1 - other.1 * k as f64));
    let beside: Vec<At> = back.filter(|p| nearest(path, *p).1 > APART).collect();
    Ok(beside.len() >= FEWEST * CUT && held(scan, &beside)? >= LOST)
}

/// `path` with an arm more on each end, straight on as far as the scan goes.
fn lengthened(scan: &Scan, path: &[At]) -> Vec<At> {
    let on = |end: At, back: At| {
        let long = (end.0 - back.0).hypot(end.1 - back.1).max(1e-9);
        let (dx, dy) = ((end.0 - back.0) / long, (end.1 - back.1) / long);
        (1..=ARM * CUT).map(move |k| (end.0 + dx * k as f64, end.1 + dy * k as f64)).take_while(|p| scan.holds(*p)).collect::<Vec<_>>()
    };
    let (last, span) = (path.len() - 1, SPAN.min(path.len() - 1));
    let mut whole = on(path[0], path[span]);
    whole.reverse();
    whole.extend(path);
    whole.extend(on(path[last], path[last - span]));
    whole
}

/// The row of each cut the best line along them runs on, free to move by one from a cut to the next.
fn led(cuts: &[Vec<f64>]) -> Vec<usize> {
    let mut sums = cuts.to_vec();
    let mut from = vec![vec![0; cuts[0].len()]; cuts.len()];
    for k in 1..cuts.len() {
        for row in 0..cuts[0].len() {
            let cost = |r: usize| sums[k - 1][r] - if r == row { 0.0 } else { TURNING };
            let before = (row.saturating_sub(1)..(row + 2).min(cuts[0].len())).max_by(|&a, &b| cost(a).total_cmp(&cost(b))).expect("a row beside");
            sums[k][row] += cost(before);
            from[k][row] = before;
        }
    }
    let end = &sums[cuts.len() - 1];
    let mut rows = vec![(0..end.len()).max_by(|&a, &b| end[a].total_cmp(&end[b])).expect("a row")];
    (1..cuts.len()).rev().for_each(|k| rows.push(from[k][rows[rows.len() - 1]]));
    rows.reverse();
    rows
}

/// The best line along `path`, `aside` half pixels off it at the most: moved onto it, and each of its cuts' evidence.
fn along(scan: &mut Scan, path: &[At], aside: usize) -> Result<(Vec<At>, Vec<f64>), String> {
    let axis = across(path);
    let blank = vec![-LOST; 2 * aside + 1];
    let cuts: Vec<Vec<f64>> = read(scan, &axis, aside, 2)?.into_iter().map(|cut| cut.unwrap_or_else(|| blank.clone())).collect();
    let rows = led(&cuts);
    let shown = rows.iter().zip(&cuts).map(|(row, cut)| cut[*row]).collect();
    let off: Vec<f64> = rows.iter().map(|row| (*row as f64 - aside as f64) / 2.0).collect();
    let off = super::curve::smoothed(&off, 2.0, super::curve::Past::Held);
    let (n, long) = (off.len(), axis.len() as f64);
    let at = |i: usize| {
        let place = ((i as f64 + 0.5) / long * n as f64 - 0.5).clamp(0.0, n as f64 - 1.0);
        let k = place as usize;
        off[k] + (off[(k + 1).min(n - 1)] - off[k]) * (place - k as f64)
    };
    let moved = axis.iter().enumerate().map(|(i, ((x, y), (nx, ny)))| (x + nx * at(i), y + ny * at(i))).collect();
    Ok((moved, shown))
}

pub(super) fn nearest(path: &[At], click: At) -> (usize, f64) {
    let off = path.iter().map(|p| (p.0 - click.0).hypot(p.1 - click.1)).enumerate();
    off.min_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((0, f64::MAX))
}

/// The nearly straight line through a click, to both the ends it shows to; none where nothing there adds up to as much as `asked`.
pub fn followed(scan: &mut Scan, click: At, asked: f64) -> Result<Option<Followed>, String> {
    let mut path = seeded(scan, click)?;
    let mut strength = 0.0;
    for round in 0..ROUNDS {
        if path.len() < FEWEST * CUT {
            return Ok(None);
        }
        let (moved, shown) = along(scan, &lengthened(scan, &path), ASIDE)?;
        let n = shown.len();
        let on = (nearest(&moved, click).0 * n / moved.len()).min(n - 1);
        let gains: Vec<f64> = shown.iter().map(|v| v - SHOWS).collect();
        let mut arms = arms(&gains, on);
        for (arm, back) in arms.iter_mut().zip([true, false]) {
            // The place of a cut of the arm, `path` read the way the arm runs.
            let place = |cuts: usize| cut(moved.len(), n, if back { n - 1 - on } else { on } + 1 + cuts).start;
            let run: Vec<At> = if back { moved.iter().rev().copied().collect() } else { moved.clone() };
            for (sum, end, again) in std::mem::take(&mut arm.past) {
                if another(scan, &run[..place(arm.cuts)], place(end), place(again))? {
                    (arm.sum, arm.cuts) = (sum, end);
                    break;
                }
            }
        }
        // A click past a line's end is joined to it by film that holds none of it, which is left out.
        let start = on - arms[0].cuts;
        let (sum, stretch) = stretch(gains[start..=on + arms[1].cuts].iter().copied());
        let [from, to] = [stretch.start, stretch.end].map(|k| cut(moved.len(), n, start + k).start);
        // An end is known to a cut.
        if nearest(&moved[from.saturating_sub(CUT)..(to + CUT).min(moved.len())], click).1 > SNAP {
            return Ok(None);
        }
        let grown = to - from >= path.len() + CUT;
        path = moved[from..to].to_vec();
        strength = sum - GRAIN;
        if round > 0 && !grown {
            break;
        }
    }
    Ok((strength >= asked && path.len() >= FEWEST * CUT && wide(scan, &path)? <= WIDEST).then_some(Followed { path, strength }))
}

/// The nearly straight line between two clicks; none where it is lost on the way, or holds no more than the grain may.
pub fn joined(scan: &mut Scan, from: At, to: At) -> Result<Option<Followed>, String> {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let steps = dx.hypot(dy).round() as usize;
    if steps < FEWEST * CUT {
        return Ok(None);
    }
    let axis: Vec<At> = (0..=steps).map(|i| i as f64 / steps as f64).map(|t| (from.0 + dx * t, from.1 + dy * t)).collect();
    let (path, shown) = along(scan, &axis, 2 * SNAP as usize)?;
    // What it adds up to on the way, and the most lost since it stood highest.
    let (mut sum, mut top, mut lost) = (0.0f64, 0.0f64, 0.0f64);
    for shown in shown {
        sum += shown - JOINS;
        top = top.max(sum);
        lost = lost.max(top - sum);
    }
    Ok((sum >= JOINED && lost < LOST).then_some(Followed { path, strength: sum }))
}

/// How much evidence the best stretch of a path holds, whichever way it was followed.
pub fn held(scan: &mut Scan, path: &[At]) -> Result<f64, String> {
    Ok(stretch(along(scan, path, NEAR)?.1.iter().map(|shown| shown - SHOWS)).0)
}

/// The same where `path` leaves `other`, whose own cuts count for nothing.
pub fn beyond(scan: &mut Scan, path: &[At], other: &[At]) -> Result<f64, String> {
    let (path, shown) = along(scan, path, NEAR)?;
    let n = shown.len();
    let apart = |k: usize| nearest(other, path[cut(path.len(), n, k).start + CUT / 2]).1 > SNAP;
    Ok(stretch(shown.iter().enumerate().map(|(k, shown)| if apart(k) { shown - SHOWS } else { 0.0 })).0)
}

/// The stretch of `gains` that adds up to the most: its sum and where it lies.
fn stretch(gains: impl Iterator<Item = f64>) -> (f64, std::ops::Range<usize>) {
    let (mut best, mut sum, mut from) = ((0.0, 0..0), 0.0, 0);
    for (i, gain) in gains.enumerate() {
        (sum, from) = if sum > 0.0 { (sum + gain, from) } else { (gain, i) };
        if sum > best.0 {
            best = (sum, from..i + 1);
        }
    }
    best
}

/// The width of the line along `path`: the normal curve's nearest its mean profile, over film that may slope.
fn wide(scan: &mut Scan, path: &[At]) -> Result<f64, String> {
    const HALF: isize = 2 * FLANK.1 as isize;
    let axis = across(path);
    let mut profile = Vec::new();
    for i in -HALF..=HALF {
        let off = i as f64 / 2.0;
        let mut light = 0.0;
        for ((x, y), (nx, ny)) in &axis {
            light += scan.at(x + nx * off, y + ny * off)?;
        }
        profile.push(light / axis.len() as f64);
    }
    // What is left of `of` past its mean and its slope.
    let bare = |of: &[f64]| {
        let mean = of.iter().sum::<f64>() / of.len() as f64;
        let slope = of.iter().zip(-HALF..).map(|(v, i)| v * i as f64).sum::<f64>() / (-HALF..=HALF).map(|i| (i * i) as f64).sum::<f64>();
        of.iter().zip(-HALF..).map(|(v, i)| v - mean - slope * i as f64).collect::<Vec<f64>>()
    };
    let light = bare(&profile);
    let left = |sigma: f64| {
        let line = bare(&(-HALF..=HALF).map(|i| (-(i as f64 / 2.0).powi(2) / 2.0 / (sigma * sigma)).exp()).collect::<Vec<_>>());
        let amount = line.iter().zip(&light).map(|(a, b)| a * b).sum::<f64>() / line.iter().map(|v| v * v).sum::<f64>();
        line.iter().zip(&light).map(|(a, b)| (b - amount * a).powi(2)).sum::<f64>()
    };
    Ok((6..=50).map(|i| f64::from(i) / 10.0).min_by(|a, b| left(*a).total_cmp(&left(*b))).expect("a width"))
}

#[cfg(test)]
mod tests;
