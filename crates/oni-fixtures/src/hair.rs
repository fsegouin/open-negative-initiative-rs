//! Film with grain and hairs laid on it, drawn from a seed, for the checks of what follows and repairs them.

/// A place in pixels, a pixel's middle at its own column and row.
type At = (f64, f64);

pub struct Film {
    pub size: (usize, usize),
    /// Natural log light by pixel, three channels.
    pub log: Vec<[f64; 3]>,
}

/// The grain's deviation on a channel, in natural log light, as a scan at 4000 pixels a frame holds.
const GRAIN: f64 = 0.12;

/// The film's light on a column, without its grain.
fn tone(x: f64, c: usize) -> f64 {
    -1.6 - 0.3 * c as f64 + 0.2 * (x / 170.0).sin()
}

/// A sum of four draws a pixel, blurred as a lens does, each channel its own grain, on a light that drifts over the film.
pub fn film(size: (usize, usize), seed: u64) -> Film {
    let mut state = seed;
    let mut draw = || {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (state >> 33) as f64 / f64::from(1u32 << 31) - 0.5
    };
    let (w, h) = size;
    let sharp: Vec<[f64; 3]> = (0..w * h).map(|_| [0; 3].map(|_| draw() + draw() + draw() + draw())).collect();
    let at = |x: isize, y: isize, c: usize| sharp[y.clamp(0, h as isize - 1) as usize * w + x.clamp(0, w as isize - 1) as usize][c];
    let pixel = |i: usize| {
        let (x, y) = ((i % w) as isize, (i / w) as isize);
        [0, 1, 2].map(|c| {
            let weight = |(dx, dy): (isize, isize)| f64::from([2, 1][dx.unsigned_abs()] * [2, 1][dy.unsigned_abs()]);
            let around = (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (dx, dy)));
            let blurred: f64 = around.map(|by| weight(by) * at(x + by.0, y + by.1, c)).sum();
            // The blur leaves 3/8 of a pixel's deviation, itself 0.577.
            tone(x as f64, c) + GRAIN * blurred / 16.0 / 0.375 / 0.577
        })
    };
    Film { size, log: (0..w * h).map(pixel).collect() }
}

impl Film {
    /// The film as it would be with no grain.
    pub fn smooth(&self) -> Film {
        Film { size: self.size, log: (0..self.log.len()).map(|i| [0, 1, 2].map(|c| tone((i % self.size.0) as f64, c))).collect() }
    }

    /// `self` under a hair along `path` that blocks `amount` at each place of it, in natural log light.
    pub fn under(&self, path: &[At], amount: impl Fn(f64) -> f64) -> Film {
        let mut log = self.log.clone();
        for (i, v) in log.iter_mut().enumerate() {
            let (x, y) = ((i % self.size.0) as f64, (i / self.size.0) as f64);
            let near = path.iter().enumerate().map(|(k, p)| ((p.0 - x).hypot(p.1 - y), k)).filter(|(d, _)| *d < 9.0).min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((off, k)) = near {
                let blocked = amount(k as f64 / path.len() as f64) * (-off * off / 2.0 / 1.69).exp();
                v.iter_mut().for_each(|v| *v -= blocked);
            }
        }
        Film { size: self.size, log }
    }

    pub fn mean(&self, [x, y, w, h]: [usize; 4]) -> Result<Vec<f32>, String> {
        Ok((y..y + h).flat_map(|r| (x..x + w).map(move |c| r * self.size.0 + c)).map(|i| (self.log[i].iter().sum::<f64>() / 3.0) as f32).collect())
    }

    pub fn light(&self) -> Vec<[f32; 4]> {
        self.log.iter().map(|v| [v[0].exp() as f32, v[1].exp() as f32, v[2].exp() as f32, 1.0]).collect()
    }
}

/// A hair some 300 pixels long that bends one way then the other, from `start`, a point a pixel.
pub fn hair(start: At, heading: f64) -> Vec<At> {
    let mut at = start;
    (0..300)
        .map(|i| {
            let way = heading + 0.7 * (f64::from(i) / 70.0).sin();
            at = (at.0 + way.cos(), at.1 + way.sin());
            at
        })
        .collect()
}

/// How far each point of `p` lies from the nearest of `of`.
pub fn off(p: &[At], of: &[At]) -> Vec<f64> {
    p.iter().map(|a| of.iter().map(|b| (a.0 - b.0).hypot(a.1 - b.1)).fold(f64::MAX, f64::min)).collect()
}
