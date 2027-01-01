//! What no light can be given back to, filled: the film's own tone carried across, and under it the grain of a piece of
//! film nearby, taken whole at one shift so it stays the film's. The same scan always gives the same film.

use super::plane::Plane;

/// The pixels along the path that take one shift, how far it may go and the least it goes, by steps of `STEP`.
const RUN: f32 = 40.0;
const FAR: isize = 48;
const NEAR: f32 = 7.0;
const STEP: usize = 2;
/// What a pixel farther costs, in natural log light of a tone unlike the one filled.
const COST: f32 = 0.002;
/// How wide the tone under a grain is read.
const TONE: f64 = 4.0;
/// The fewest pixels a run is halved to where no whole piece of film as large is left.
const FEWEST: usize = 12;

/// The film a fill is made of.
pub struct Fill<'a> {
    pub plane: &'a Plane,
    pub scan: &'a [Vec<f32>; 3],
    /// The film's own tone, under the hair as well.
    pub tone: &'a [Vec<f32>; 3],
    pub hair: &'a [bool],
    pub along: &'a [f32],
}

impl Fill<'_> {
    /// `given` filled where it is `bad`, the edge eased within the hair; the grain comes from film no hair lies on, nor what
    /// `odd` marks.
    pub fn laid(&self, given: &mut [Vec<f32>; 3], bad: &[bool], odd: impl Fn(usize) -> bool) {
        if !bad.contains(&true) {
            return;
        }
        let (n, plane) = (bad.len(), self.plane);
        // A gap between two filled places is filled with them.
        let wider = plane.grown(&plane.grown(bad));
        let outside: Vec<bool> = wider.iter().map(|w| !w).collect();
        let shut = plane.grown(&plane.grown(&outside));
        let whole: Vec<bool> = (0..n).map(|i| bad[i] || (self.hair[i] && wider[i] && !shut[i])).collect();
        let eased = plane.averaged(&plane.grown(&whole).iter().map(|v| f32::from(u8::from(*v))).collect::<Vec<_>>(), |_| true, 0.9);
        let share = |i: usize| if whole[i] { 1.0 } else if self.hair[i] && eased[i] > 1e-3 { eased[i].min(1.0) } else { 0.0 };
        let share: Vec<f32> = (0..n).map(share).collect();

        let odd = plane.grown(&(0..n).map(|i| plane.film[i] && !self.hair[i] && odd(i)).collect::<Vec<_>>());
        let clean: Vec<bool> = (0..n).map(|i| plane.film[i] && !self.hair[i] && !odd[i]).collect();
        let grey: Vec<f32> = (0..n).map(|i| (self.tone[0][i] + self.tone[1][i] + self.tone[2][i]) / 3.0).collect();
        let level = [0, 1, 2].map(|c| plane.tone(&self.scan[c], self.hair, TONE));
        for mark in plane.marks(&share.iter().map(|s| *s > 0.0).collect::<Vec<_>>()) {
            let mut runs: std::collections::BTreeMap<isize, Vec<usize>> = std::collections::BTreeMap::new();
            mark.into_iter().for_each(|i| runs.entry((self.along[i] / RUN).floor() as isize).or_default().push(i));
            let mut left: Vec<Vec<usize>> = runs.into_values().collect();
            while let Some(mut run) = left.pop() {
                let Some(by) = self.shift(&run, &clean, &grey) else {
                    if run.len() >= FEWEST {
                        run.sort_unstable_by(|a, b| self.along[*a].total_cmp(&self.along[*b]).then(a.cmp(b)));
                        left.push(run.split_off(run.len() / 2));
                        left.push(run);
                    } else {
                        // No clean film in reach: its tone alone, with no grain.
                        run.iter().for_each(|&i| (0..3).for_each(|c| given[c][i] += (self.tone[c][i] - given[c][i]) * share[i]));
                    }
                    continue;
                };
                for i in run {
                    let from = i.wrapping_add_signed(by);
                    for c in 0..3 {
                        let film = self.tone[c][i] + self.scan[c][from] - level[c][from];
                        given[c][i] += (film - given[c][i]) * share[i];
                    }
                }
            }
        }
    }

    /// The shift at which every pixel of `run` falls on clean film, the nearest in tone and place.
    fn shift(&self, run: &[usize], clean: &[bool], grey: &[f32]) -> Option<isize> {
        let (wide, high) = (self.plane.wide as isize, self.plane.high as isize);
        let at = |i: usize| (i as isize % wide, i as isize / wide);
        let (mut left, mut top, mut right, mut bottom) = (wide, high, 0, 0);
        for (x, y) in run.iter().map(|&i| at(i)) {
            (left, top, right, bottom) = (left.min(x), top.min(y), right.max(x), bottom.max(y));
        }
        let mut best: Option<(f32, isize)> = None;
        for dy in (-FAR..=FAR).step_by(STEP).filter(|dy| top + dy >= 0 && bottom + dy < high) {
            for dx in (-FAR..=FAR).step_by(STEP).filter(|dx| left + dx >= 0 && right + dx < wide) {
                let far = (dx as f32).hypot(dy as f32);
                let by = dy * wide + dx;
                if far < NEAR || best.is_some_and(|(cost, _)| COST * far >= cost) || !run.iter().all(|i| clean[i.wrapping_add_signed(by)]) {
                    continue;
                }
                let cost = run.iter().map(|&i| (grey[i.wrapping_add_signed(by)] - grey[i]).abs()).sum::<f32>() / run.len() as f32 + COST * far;
                if best.is_none_or(|(least, _)| cost < least) {
                    best = Some((cost, by));
                }
            }
        }
        best.map(|(_, by)| by)
    }
}
