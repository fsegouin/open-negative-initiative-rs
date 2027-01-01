//! What a hair's own curve leaves: the dark that hangs on its path taken with it, the light still missing along it given
//! back, and what stands out of the film after that filled from the film beside it.

use super::fill::Fill;
use super::plane::{Plane, quantile, spread};
use super::{At, First, Kind, LEAST, Window, ways};

/// The path a piece of the repair is worked out on, and the film read about it, all in pixels: nothing farther counts, so
/// what else the window holds changes no repair.
const PIECE: usize = 240;
const PAST: usize = super::ABOUT;
/// How far off its path a hair is taken whole, and how near the path a mark must be strongly dark to hang on it.
const CORE: f32 = 5.5;
const HOLDS: f32 = CORE + 1.0;
/// The hair's own middle, and what about it the picture is read off.
const MIDDLE: f32 = 1.3;
const LINE_SIDE: f32 = 8.0;
/// The film a hair's marks are told from, that far past what they may reach.
const RING: f32 = 28.0;
/// How wide the film's tone is read, for the marks and for the light.
const LEVEL: f64 = 5.0;
const TONE: f64 = 4.0;
/// The normal weights a pixel's missing light is averaged by along the path, the longer first, and across it: the longer one
/// tells a faint hair from its grain, the shorter one follows a dark one's own shape.
const ALONG: [f32; 2] = [9.0, 3.0];
const ACROSS: f32 = 0.45;
/// The least a mark that no curve fits must block past the picture's own contrast, and what a curve must to be a hair's.
const BLOCKS: f32 = 0.2;
const NONE: f32 = 0.02;
/// The most a hair may block, in natural log light, for its light to be given back: past it a tenth is left.
const CAP: f32 = 2.3;
/// The most given back, in what the hair blocks where it is fitted.
const MOST: f32 = 1.6;
/// The pixels of path the darkest of a hair is told on.
const RUN: f32 = 10.0;
/// The light blocked from which what stands out may be filled, and how far out it stands, in the film's own spread.
const FILLS: f32 = 0.6;
const LOSES: f32 = 2.0;
const SHARP: f32 = 2.9;
const SOFT: f32 = 2.7;

/// How a kind of hair is told from its film: how far off its path it reaches, the marks followed and those that start one
/// in the film's spread, the same in what the hair blocks, the picture's own contrast in both, and what is sure of the rest.
struct Told {
    reach: f32,
    weak: f32,
    strong: f32,
    share: f32,
    picture: f32,
    sure: f32,
}

const LINE: Told = Told { reach: 12.0, weak: 2.2, strong: 4.0, share: 0.25, picture: 2.0, sure: 2.2 };
const BUNDLE: Told = Told { reach: 22.0, weak: 1.4, strong: 2.5, share: 0.15, picture: 1.0, sure: 1.3 };

/// The pixels a repair changes, by their place in the window, with the light they hold once it is made.
pub type Lit = Vec<(usize, [f32; 3])>;

/// The whole of `first`'s path worked out a piece at a time, on as many threads as four.
pub fn finished(window: &Window, first: &First) -> Lit {
    let mut pieces = Vec::new();
    let mut from = 0;
    for run in first.kinds.chunk_by(|a, b| a == b) {
        let n = (run.len() / PIECE).max(1);
        pieces.extend((0..n).map(|k| from + run.len() * k / n..from + run.len() * (k + 1) / n));
        from += run.len();
    }
    let mut out = Lit::new();
    for some in pieces.chunks(4) {
        std::thread::scope(|scope| {
            let running: Vec<_> = some.iter().map(|own| scope.spawn(|| Piece::of(window, first, own.clone()).map_or_else(Lit::new, |piece| piece.repaired()))).collect();
            running.into_iter().for_each(|one| out.extend(one.join().expect("a piece of a repair")));
        });
    }
    out
}

/// A piece of the path and the scan about it.
struct Piece {
    kind: Kind,
    told: &'static Told,
    plane: Plane,
    /// The window's own places the piece's pixels stand at.
    places: Vec<usize>,
    light: [Vec<f32>; 3],
    /// What the hair's curve blocks at each pixel.
    curve: [Vec<f32>; 3],
    /// How far each pixel lies from the path, whether the piece holds it, its place along the path and off it.
    far: Vec<f32>,
    own: Vec<bool>,
    along: Vec<f32>,
    off: Vec<f32>,
    dense: Vec<bool>,
}

fn mean(v: &[Vec<f32>; 3]) -> Vec<f32> {
    (0..v[0].len()).map(|i| (v[0][i] + v[1][i] + v[2][i]) / 3.0).collect()
}

fn less(a: &[f32], b: &[f32]) -> Vec<f32> {
    a.iter().zip(b).map(|(a, b)| a - b).collect()
}

impl Piece {
    fn of(window: &Window, first: &First, own: std::ops::Range<usize>) -> Option<Self> {
        let kind = first.kinds[own.start];
        let told = if kind == Kind::Wide { &BUNDLE } else { &LINE };
        let high = window.pixels.len() / window.width;
        let bound = |v: fn(&At) -> f64, n: usize| {
            let (low, top) = first.path[own.clone()].iter().map(v).fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(v), b.max(v)));
            let within = |v: f64| v.clamp(0.0, n as f64) as usize;
            within(low - PAST as f64)..within(top + PAST as f64 + 1.0)
        };
        let (columns, rows) = (bound(|p| p.0, window.width), bound(|p| p.1, high));
        if columns.is_empty() || rows.is_empty() {
            return None;
        }
        let (wide, n) = (columns.len(), columns.len() * rows.len());
        let places: Vec<usize> = rows.clone().flat_map(|y| columns.clone().map(move |x| y * window.width + x)).collect();
        let (mut far, mut nearest) = (vec![f32::MAX; n], vec![0usize; n]);
        let read = PAST as f64;
        for i in own.start.saturating_sub(2 * PAST)..(own.end + 2 * PAST).min(first.path.len()) {
            let p = first.path[i];
            let span = |at: f64, all: &std::ops::Range<usize>| {
                let within = |v: f64| (v.max(0.0) as usize).clamp(all.start, all.end);
                within((at - read).ceil())..within((at + read).floor() + 1.0)
            };
            for y in span(p.1, &rows) {
                for x in span(p.0, &columns) {
                    let at = (y - rows.start) * wide + x - columns.start;
                    let off = ((x as f64 - p.0).powi(2) + (y as f64 - p.1).powi(2)) as f32;
                    if off < far[at] {
                        (far[at], nearest[at]) = (off, i);
                    }
                }
            }
        }
        far.iter_mut().for_each(|off| *off = if *off <= (PAST * PAST) as f32 { off.sqrt() } else { f32::MAX });
        let ways = ways(&first.path);
        let (mut along, mut off) = (vec![0.0; n], vec![0.0; n]);
        for i in (0..n).filter(|&i| far[i] < f32::MAX) {
            let (p, t) = (first.path[nearest[i]], ways[nearest[i]]);
            let v = ((places[i] % window.width) as f64 - p.0, (places[i] / window.width) as f64 - p.1);
            along[i] = (nearest[i] as f64 + v.0 * t.0 + v.1 * t.1) as f32;
            off[i] = (v.1 * t.0 - v.0 * t.1) as f32;
        }
        let light = [0, 1, 2].map(|c| places.iter().map(|&at| window.pixels[at][c].max(LEAST).ln()).collect::<Vec<f32>>());
        let grey = mean(&light);
        let mut curve = [0; 3].map(|_| vec![0.0; n]);
        let film = |i: usize| {
            far[i] < f32::MAX && window.pixels[places[i]][3] > 0.0 && first.film(places[i], along[i], grey[i])
        };
        let plane = Plane { wide, high: rows.len(), film: (0..n).map(film).collect() };
        for i in 0..n {
            if let Some(blocked) = first.blocked(places[i]) {
                (0..3).for_each(|c| curve[c][i] = blocked[c]);
            }
        }
        let held = |i: usize| far[i] < f32::MAX && own.contains(&nearest[i]);
        let dense = (0..n).map(|i| far[i] <= CORE && first.dense.get(nearest[i]).copied().unwrap_or(false)).collect();
        Some(Piece { kind, told, plane, places, light, curve, own: (0..n).map(held).collect(), far, along, off, dense })
    }

    /// The root of the mean square of `v` about each pixel, on film `hair` holds none of.
    fn energy(&self, v: &[f32], hair: impl Fn(usize) -> bool, sigma: f64) -> Vec<f32> {
        self.plane.averaged(&v.iter().map(|v| v * v).collect::<Vec<_>>(), |i| !hair(i), sigma).into_iter().map(f32::sqrt).collect()
    }

    /// `v` on the film beside the hair, past all it may reach.
    fn beside<'v>(&'v self, v: &'v [f32]) -> impl Iterator<Item = f32> + 'v {
        (0..v.len()).filter(|&i| self.plane.film[i] && self.far[i] > self.told.reach && self.far[i] < self.told.reach + RING).map(|i| v[i])
    }

    /// What of `v` hangs along the path at pixel `i`, read on the pixels `on` holds.
    fn hanging(&self, i: usize, on: &[bool], long: f32, v: &[&[f32]]) -> Vec<f32> {
        let (mut sums, mut whole) = (vec![0.0; v.len()], 0.0);
        for j in self.plane.about(i, 3 * long as usize) {
            let (s, o) = (self.along[j] - self.along[i], self.off[j] - self.off[i]);
            if !on[j] || s.abs() > 3.0 * long || o.abs() > 3.5 * ACROSS {
                continue;
            }
            let w = (-s * s / 2.0 / (long * long) - o * o / 2.0 / (ACROSS * ACROSS)).exp();
            sums.iter_mut().zip(v).for_each(|(sum, v)| *sum += w * v[j]);
            whole += w;
        }
        sums.iter().map(|s| s / whole.max(1e-9)).collect()
    }

    /// The most a hair takes over `RUN` pixels of its path, each place weighed by how `clear` its film is.
    fn darkest(&self, raw: &[f32], clear: impl Fn(usize) -> f32) -> f32 {
        let mut runs: std::collections::BTreeMap<i32, Vec<f32>> = std::collections::BTreeMap::new();
        for i in (0..raw.len()).filter(|&i| self.plane.film[i] && self.own[i] && self.far[i] <= MIDDLE) {
            runs.entry((self.along[i] / RUN).floor() as i32).or_default().push(raw[i] * clear(i));
        }
        runs.values_mut().filter(|run| run.len() >= RUN as usize).map(|run| quantile(run, 0.5)).fold(0.0, f32::max)
    }

    /// The picture's own contrast about each pixel at a hair's size, past the film's: what is told from the grain is told
    /// from it too.
    fn picture(&self, once: &[f32], core: &[bool]) -> Vec<f32> {
        let fine = less(&self.plane.averaged(once, |_| true, 1.5), &self.plane.averaged(once, |i| !core[i], 7.0));
        let fine = self.energy(&fine, |i| self.far[i] <= LINE_SIDE, 8.0);
        let usual = quantile(&mut self.beside(&fine).collect::<Vec<_>>(), 0.5).powi(2);
        fine.iter().map(|v| (v * v - usual).max(0.0).sqrt() * self.told.picture).collect()
    }

    /// The pixels the hair holds, its core and every dark mark that hangs on it, and how far each stands off the film's tone.
    fn held(&self, once: &[f32], core: &[bool], picture: &[f32], blocks: f32) -> (Vec<bool>, Vec<f32>) {
        let (plane, told, n) = (&self.plane, self.told, once.len());
        let (mut hair, mut dark) = (core.to_vec(), Vec::new());
        for _ in 0..3 {
            dark = less(once, &plane.tone(once, &hair, LEVEL));
            let soft = plane.averaged(&dark, |_| true, 0.8);
            let mut some: Vec<f32> = self.beside(&soft).collect();
            let least = spread(&some).max((quantile(&mut some, 0.5) - quantile(&mut some, 0.03)) / 1.88);
            let local = self.energy(&soft, |i| hair[i] || self.far[i] <= LINE_SIDE, 9.0);
            let noise = |i: usize| least.max(local[i]) + picture[i];
            let weak: Vec<bool> = (0..n).map(|i| plane.film[i] && self.far[i] <= told.reach && soft[i] < -(told.weak * noise(i)).max(0.6 * told.share * blocks)).collect();
            let starts = |i: &usize| self.far[*i] <= HOLDS && soft[*i] < -(told.strong * noise(*i)).max(told.share * blocks);
            let mut marks = vec![false; n];
            plane.marks(&weak).into_iter().filter(|mark| mark.iter().any(starts)).flatten().for_each(|i| marks[i] = true);
            let next: Vec<bool> = plane.grown(&plane.grown(&marks)).iter().zip(core).map(|(a, b)| *a || *b).collect();
            if std::mem::replace(&mut hair, next) == hair {
                break;
            }
        }
        (hair, dark)
    }

    fn repaired(&self) -> Lit {
        let (n, told, plane) = (self.places.len(), self.told, &self.plane);
        let grey = mean(&self.light);
        let core: Vec<bool> = (0..n).map(|i| self.far[i] <= CORE && plane.film[i]).collect();
        let middle = |v: &[f32]| (0..n).filter(|&i| plane.film[i] && self.far[i] <= MIDDLE && self.own[i]).map(|i| v[i]).collect::<Vec<_>>();
        let fitted = self.kind == Kind::Line;
        let (curve, raw) = (mean(&self.curve), less(&plane.tone(&grey, &core, LEVEL), &grey));
        let read: Vec<f32> = (0..n).map(|i| if fitted && !self.dense[i] { curve[i] } else { raw[i] }).collect();
        let mut read = middle(&read);
        let blocks = quantile(&mut read, 0.7);
        let once: [Vec<f32>; 3] = [0, 1, 2].map(|c| self.light[c].iter().zip(&self.curve[c]).map(|(v, b)| v + b).collect());
        let once_grey = mean(&once);
        let picture = self.picture(&once_grey, &core);
        // A curve that blocks nothing lies on film with no hair, and what no curve fits must be darker than the picture is.
        let shows = if fitted { read.iter().any(|v| *v >= NONE) } else { blocks >= BLOCKS + quantile(&mut middle(&picture), 0.5) };
        if !shows {
            return Lit::new();
        }
        let (hair, dark) = self.held(&once_grey, &core, &picture, blocks);

        // What is still missing along the path, where it stands out of the same average of the film beside.
        let tone: [Vec<f32>; 3] = [0, 1, 2].map(|c| plane.tone(&once[c], &hair, TONE));
        let grain = less(&once_grey, &mean(&tone));
        let near: Vec<bool> = (0..n).map(|i| plane.film[i] && !hair[i] && self.far[i] > told.reach + 1.0 && self.far[i] < told.reach + 15.0).collect();
        let deviation = |v: &[f32]| spread(v).max(quantile(&mut v.iter().map(|v| v.abs()).collect::<Vec<_>>(), 0.95) / 1.96);
        let usual = spread(&self.beside(&grain).collect::<Vec<_>>()).max(1e-6);
        let rough: Vec<f32> = self.energy(&grain, |i| hair[i], 9.0).iter().map(|v| (v / usual / 1.15).max(1.0)).collect();
        // Where the picture's own contrast is as large as what the hair blocks, nothing tells one from the other.
        let clear = |i: usize| (1.0 - (picture[i] / blocks.max(1e-6)).powi(2)).max(0.0);
        let limit = MOST * self.darkest(&raw, clear).max(blocks);
        let mut taken = self.curve.clone();
        for long in ALONG {
            let run: Vec<f32> = (0..n).filter(|&i| near[i] && i % 7 == 0).map(|i| self.hanging(i, &near, long, &[&grain])[0]).collect();
            let run = deviation(&run);
            let missing = [0, 1, 2].map(|c| (0..n).map(|i| tone[c][i] - self.light[c][i] - taken[c][i]).collect::<Vec<f32>>());
            for i in (0..n).filter(|&i| hair[i]) {
                let more = self.hanging(i, &hair, long, &[&missing[0], &missing[1], &missing[2]]);
                let all = more.iter().sum::<f32>() / 3.0;
                let sure = (1.0 - (told.sure * (run * rough[i] + picture[i]) / all.abs().max(1e-6)).powi(2)).max(0.0) * clear(i);
                (0..3).for_each(|c| taken[c][i] = (taken[c][i] + more[c] * sure).clamp(0.0, self.curve[c][i].max(limit)));
            }
        }
        let blocked: Vec<f32> = mean(&taken).iter().zip(&hair).map(|(b, hair)| if *hair { *b } else { 0.0 }).collect();
        let mut given = [0, 1, 2].map(|c| (0..n).map(|i| self.light[c][i] + if hair[i] { taken[c][i] } else { 0.0 }).collect::<Vec<f32>>());

        let tone: [Vec<f32>; 3] = [0, 1, 2].map(|c| plane.tone(&given[c], &hair, TONE));
        let rest = less(&mean(&given), &mean(&tone));
        let soft = plane.averaged(&rest, |_| true, 1.0);
        let energy = self.energy(&rest, |_| false, 1.6);
        let sharp = deviation(&self.beside(&grain).collect::<Vec<_>>());
        let smooth = deviation(&self.beside(&plane.averaged(&grain, |i| !hair[i], 1.0)).collect::<Vec<_>>());
        let most = quantile(&mut self.beside(&self.energy(&grain, |i| hair[i], 1.6)).collect::<Vec<_>>(), 0.985);
        // A fill loses the detail it covers: the more of it there, the more the hair must have taken.
        let filled = |i: usize| blocked[i] > FILLS + LOSES * picture[i];
        let out = |i: usize| {
            let fills = filled(i);
            let dots = plane.about(i, 1).any(|j| hair[j] && filled(j) && rest[j].abs() > SHARP * (sharp * rough[j] + picture[j]));
            let stands = fills && (soft[i].abs() > SOFT * (smooth * rough[i] + picture[i]) || energy[i] > most * rough[i]);
            let hangs = !core[i] && dark[i] < -(3.0 * (sharp * rough[i] + picture[i])).max(FILLS + LOSES * picture[i]);
            raw[i] > CAP + LOSES * picture[i] || dots || stands || hangs
        };
        let marked = self.kind == Kind::Mark;
        let bad: Vec<bool> = (0..n).map(|i| hair[i] && (marked || out(i))).collect();
        Fill { plane, scan: &self.light, tone: &tone, hair: &hair, along: &self.along }.laid(&mut given, &bad, |i| soft[i].abs() > 4.5 * smooth);

        (0..n)
            .filter(|&i| self.own[i] && hair[i] && (0..3).any(|c| given[c][i] != self.light[c][i]))
            .map(|i| (self.places[i], [0, 1, 2].map(|c| given[c][i].exp())))
            .collect()
    }
}
