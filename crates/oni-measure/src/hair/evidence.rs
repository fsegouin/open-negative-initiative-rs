//! How much darker a short straight piece through a pixel reads than the film on both its sides, in each direction and
//! in the noise of its own neighbourhood: read tile by tile, where a search asks it.

use super::repair::{MEDIAN_SHARE, median};
use super::scan::Scan;
use std::collections::HashMap;

/// The directions over half a turn.
pub const WAYS: usize = 24;
/// The normal weight along a piece, in pixels.
const ALONG: f64 = 7.0;
/// The dark line's own profile, and the film read on each side of it.
const ACROSS: f64 = 1.2;
const FLANK: (f64, f64) = (4.5, 9.0);
/// How far a piece is read along itself, and across.
const LONG: f64 = 21.0;
const WIDE: f64 = 11.0;
/// The pixels round a tile its pieces read.
const ROUND: usize = 35;
/// The side of the tiles a noise is read on.
const TILE: usize = 96;
/// The least noise, in natural log light: a holder has none, and any line on it would show.
const LEAST: f32 = 0.004;
/// One noise in the whole numbers an evidence is kept in.
const UNIT: f32 = 20.0;

type Place = (usize, usize);

/// A tile's evidence before its noise is known: its pixels, its side, then for each direction its middle and its noise.
struct Raw {
    values: Vec<Vec<f32>>,
    noise: Vec<(f32, f32)>,
}

pub struct Evidence<'r> {
    pub scan: Scan<'r>,
    tiles: Place,
    raw: HashMap<Place, Raw>,
    known: Vec<Option<Known>>,
}

/// A tile's evidence by direction, row and column, where it lies on the scan.
struct Known {
    left: usize,
    top: usize,
    width: usize,
    height: usize,
    values: Vec<i8>,
}

/// The pixels a sum reads off its own, each with its weight.
type Taps = Vec<(isize, isize, f32)>;

/// `weights` at whole steps along the axis `way` nearly runs on, read between the two pixels its line passes there.
fn taps(way: (f64, f64), reach: f64, weight: impl Fn(f64) -> f64) -> Taps {
    let flat = way.0.abs() >= way.1.abs();
    let (main, slope) = if flat { (way.0, way.1 / way.0) } else { (way.1, way.0 / way.1) };
    let steps = (reach * main.abs()) as isize;
    let whole: f64 = (-steps..=steps).map(|k| weight(k as f64 / main)).sum();
    let mut taps = Taps::new();
    for k in -steps..=steps {
        let (off, w) = (k as f64 * slope, weight(k as f64 / main) / whole);
        let low = off.floor();
        for (o, part) in [(low as isize, 1.0 - (off - low)), (low as isize + 1, off - low)] {
            let share = (w * part) as f32;
            if share.abs() > 1e-7 {
                taps.push(if flat { (k, o, share) } else { (o, k, share) });
            }
        }
    }
    taps
}

/// The sums of `taps` over `from`, `wide` across, about the pixels `by` inside its edges.
fn summed(from: &[f32], wide: usize, by: usize, taps: &Taps) -> Vec<f32> {
    let (w, h) = (wide - 2 * by, from.len() / wide - 2 * by);
    let mut out = vec![0.0f32; w * h];
    for (y, row) in out.chunks_exact_mut(w).enumerate() {
        for (dx, dy, share) in taps {
            let start = ((y + by) as isize + dy) as usize * wide + (by as isize + dx) as usize;
            row.iter_mut().zip(&from[start..start + w]).for_each(|(o, v)| *o += share * v);
        }
    }
    out
}

/// A direction's evidence over a block's pixels `ROUND` inside its edges, before its noise.
fn along(block: &[f32], wide: usize, way: usize) -> Vec<f32> {
    let (sin, cos) = (std::f64::consts::PI * way as f64 / WAYS as f64).sin_cos();
    let normal = |sigma: f64| move |d: f64| (-d * d / 2.0 / (sigma * sigma)).exp();
    let side = |sign: f64| move |d: f64| 1.0 / (1.0 + (-(sign * d - FLANK.0) * 3.0).exp()) / (1.0 + ((sign * d - FLANK.1) * 3.0).exp());
    let run = summed(block, wide, LONG as usize + 1, &taps((cos, sin), LONG, normal(ALONG)));
    let (wide, by) = (wide - 2 * (LONG as usize + 1), ROUND - LONG as usize - 1);
    let read = |weight: &dyn Fn(f64) -> f64| summed(&run, wide, by, &taps((-sin, cos), WIDE, weight));
    let (line, one, other) = (read(&normal(ACROSS)), read(&side(1.0)), read(&side(-1.0)));
    // An edge of the picture, whose two sides differ, counts for less.
    line.iter().zip(one.iter().zip(&other)).map(|(c, (a, b))| (a + b) / 2.0 - c - 0.5 * (a - b).abs()).collect()
}

fn noise(values: &[f32], wide: usize) -> (f32, f32) {
    let mut some: Vec<f64> = values.chunks_exact(wide).step_by(3).flat_map(|row| row.iter().step_by(3)).map(|v| f64::from(*v)).collect();
    let middle = median(&mut some);
    some.iter_mut().for_each(|v| *v = (*v - middle).abs());
    (middle as f32, (median(&mut some) / MEDIAN_SHARE) as f32)
}

impl<'r> Evidence<'r> {
    pub fn new(scan: Scan<'r>) -> Self {
        let tiles = |n: usize| ((n + TILE / 2) / TILE).max(1);
        let tiles = (tiles(scan.size.0), tiles(scan.size.1));
        Evidence { tiles, scan, raw: HashMap::new(), known: (0..tiles.0 * tiles.1).map(|_| None).collect() }
    }

    /// The tile a pixel lies in along one side of the scan, and where a tile starts.
    fn tile(at: usize, size: usize, tiles: usize) -> usize {
        at * tiles / size
    }

    fn start(tile: usize, size: usize, tiles: usize) -> usize {
        (tile * size).div_ceil(tiles)
    }

    /// A tile's left, top, width and height.
    fn spot(&self, (tx, ty): Place) -> [usize; 4] {
        let ((w, h), (across, down)) = (self.scan.size, self.tiles);
        let (x, y) = (Self::start(tx, w, across), Self::start(ty, h, down));
        [x, y, Self::start(tx + 1, w, across) - x, Self::start(ty + 1, h, down) - y]
    }

    /// The evidence at a pixel for a direction, -3 to 6 noises.
    pub fn at(&mut self, x: usize, y: usize, way: usize) -> Result<f32, String> {
        let at = (Self::tile(x, self.scan.size.0, self.tiles.0), Self::tile(y, self.scan.size.1, self.tiles.1));
        let place = at.1 * self.tiles.0 + at.0;
        if self.known[place].is_none() {
            self.known[place] = Some(self.learnt(at)?);
        }
        let tile = self.known[place].as_ref().expect("learnt above");
        Ok(f32::from(tile.values[(way * tile.height + y - tile.top) * tile.width + x - tile.left]) / UNIT)
    }

    /// The tile's evidence in the noise about it, its neighbours' noise read with its own.
    fn learnt(&mut self, at: Place) -> Result<Known, String> {
        let (tx, ty) = at;
        let near = |t: usize, n: usize| t.saturating_sub(1)..(t + 2).min(n);
        let around: Vec<Place> = near(ty, self.tiles.1).flat_map(|y| near(tx, self.tiles.0).map(move |x| (x, y))).collect();
        self.read_raw(&around)?;
        let [left, top, w, h] = self.spot(at);
        // A pixel's place among the tiles' middles: the two tiles it lies between and how far from the first.
        let place = |p: usize, size: usize, tiles: usize| {
            let t = ((p as f32 + 0.5) / size as f32 * tiles as f32 - 0.5).clamp(0.0, tiles as f32 - 1.0);
            let low = (t as usize).min(tiles.saturating_sub(2));
            (low, (low + 1).min(tiles - 1), t - low as f32)
        };
        let columns: Vec<_> = (left..left + w).map(|x| place(x, self.scan.size.0, self.tiles.0)).collect();
        let rows: Vec<_> = (top..top + h).map(|y| place(y, self.scan.size.1, self.tiles.1)).collect();
        let values = std::mem::take(&mut self.raw.get_mut(&at).expect("read above").values);
        let mut out = Vec::with_capacity(WAYS * w * h);
        for (way, values) in values.iter().enumerate() {
            let read = |x: usize, y: usize| self.raw[&(x, y)].noise[way];
            let mix = |a: (f32, f32), b: (f32, f32), t: f32| (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
            for (row, (up, down, fy)) in values.chunks_exact(w).zip(&rows) {
                let between = |x: usize| mix(read(x, *up), read(x, *down), *fy);
                let ends = [between(columns[0].0), between(columns[w - 1].0), between(columns[w - 1].1)];
                let of = |x: usize| if x == columns[0].0 { ends[0] } else if x == columns[w - 1].0 { ends[1] } else { ends[2] };
                for (v, (a, b, fx)) in row.iter().zip(&columns) {
                    let (middle, noise) = mix(of(*a), of(*b), *fx);
                    out.push((((v - middle) / noise.max(LEAST)).clamp(-3.0, 6.0) * UNIT).round() as i8);
                }
            }
        }
        Ok(Known { left, top, width: w, height: h, values: out })
    }

    /// The tiles of `around` not read yet, side by side on as many threads.
    fn read_raw(&mut self, around: &[Place]) -> Result<(), String> {
        let mut blocks = Vec::new();
        for at in around.iter().filter(|at| !self.raw.contains_key(at)).copied().collect::<Vec<_>>() {
            let [x, y, w, h] = self.spot(at);
            let (wide, high) = (w + 2 * ROUND, h + 2 * ROUND);
            blocks.push((at, w, wide, self.scan.block((x as isize - ROUND as isize, y as isize - ROUND as isize), (wide, high))?));
        }
        let read = |(at, w, wide, mut block): (Place, usize, usize, Vec<f32>)| {
            let ground = block[block.len() / 2];
            block.iter_mut().for_each(|v| *v -= ground);
            let values: Vec<Vec<f32>> = (0..WAYS).map(|way| along(&block, wide, way)).collect();
            let noise = values.iter().map(|v| noise(v, w)).collect();
            (at, Raw { values, noise })
        };
        let read = std::thread::scope(|s| {
            let running: Vec<_> = blocks.into_iter().map(|block| s.spawn(move || read(block))).collect();
            running.into_iter().map(|one| one.join().map_err(|_| "a tile's evidence was not read".to_string())).collect::<Result<Vec<_>, _>>()
        })?;
        self.raw.extend(read);
        Ok(())
    }
}
