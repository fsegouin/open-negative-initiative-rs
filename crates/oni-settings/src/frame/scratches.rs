//! A scratch's or a hair's repair as the corrections that lay it: short parts of its path, each a patch of one repair made
//! whole, so where two overlap they hold the same pixels and no seam shows.

use super::Correction;
use crate::{PipelineSettings, Reading};
use crate::cg::Point;
use crate::id::Id;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

/// A long scratch or a hair to repair: its path in fractions of the scan before stage 0, as a dust stroke's, and for a
/// scratch the light bare film read in the decode it was measured on, which a base picked since never moves.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Scratch {
    pub id: Id,
    pub path: Vec<Point>,
    /// None but zeros on a hair, which is measured against the film beside it alone.
    #[serde(skip_serializing_if = "unlit", default)]
    pub base: [f32; 3],
    /// The reading `base` is light in (`Reading::film`): on another it is measured again once that one's light is known.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub reading: Option<u64>,
    /// A hair, or any line that blocks light, bent or straight, where a scratch lets it through. In one list with the scratches, as
    /// each is measured over the repairs of those before it.
    #[serde(skip_serializing_if = "std::ops::Not::not", default)]
    pub hair: bool,
}

fn unlit(base: &[f32; 3]) -> bool {
    *base == [0.0; 3]
}

impl Scratch {
    pub fn new(path: Vec<Point>, base: [f32; 3]) -> Self {
        Scratch { id: Id::new(), path, base, reading: None, hair: false }
    }

    /// A hair along `path`, its points `BEND` apart.
    pub fn hair(path: Vec<Point>) -> Self {
        Scratch { hair: true, ..Scratch::new(path, [0.0; 3]) }
    }

    /// The columns between two points of a kept path, in pixels of the scan.
    pub const STEP: f64 = 60.0;
    /// The steps of a part: 480 pixels, a patch's tile holding 800.
    const STEPS: usize = 8;
    /// The brush a part is laid through, in pixels of the scan: past the 4.5 a scratch's repair reaches, over pixels the
    /// patch holds as the scan does, and past the 24 a bundle of hairs' does.
    pub const RADIUS: f64 = 11.0;
    pub const HAIR_RADIUS: f64 = 26.0;
    /// The pixels of the scan between two points of a hair's path, whose curve through them strays by a hundredth of one,
    /// and the steps of its parts: 240 pixels.
    pub const BEND: f64 = 12.0;
    const BENDS: usize = 20;
    /// The steps a hair's parts run past its ends: with the brush's radius, the 16 pixels its own end is looked for on and
    /// what a repair reaches past it.
    const PAST: f64 = 1.25;

    /// The parts of the path, each starting where the last ends. A part's name is drawn from the scratch's and its
    /// place, so every render and every launch finds the same patches.
    pub fn parts(&self) -> impl Iterator<Item = Correction> + '_ {
        let steps = self.path.len().saturating_sub(1);
        let (long, radius) = if self.hair { (Self::BENDS, Self::HAIR_RADIUS) } else { (Self::STEPS, Self::RADIUS) };
        (0..steps).step_by(long).map(move |from| {
            let to = (from + long).min(steps);
            let name = [self.id.0.as_bytes().as_slice(), &(from as u64).to_le_bytes()].concat();
            let mut stroke = self.path[from..=to].to_vec();
            if self.hair && from == 0 {
                stroke.insert(0, past(self.path[0], self.path[1]));
            }
            if self.hair && to == steps {
                stroke.push(past(self.path[steps], self.path[steps - 1]));
            }
            Correction { id: Id::of_bytes(&name), stroke, radius, gesture: Some(self.id) }
        })
    }
}

/// Where a hair's path would lead past its `end`, straight on from the point `before` it, on the scan.
fn past(end: Point, before: Point) -> Point {
    let on = |end: f64, before: f64| (end + (end - before) * Scratch::PAST).clamp(0.0, 1.0);
    Point::new(on(end.x, before.x), on(end.y, before.y))
}

impl PipelineSettings {
    /// Everything laid on the scan before any stage, in its order: the scratches' and hairs' parts, then the dust, whose patches
    /// are copied from film whose scratches are repaired.
    pub fn repairs(&self) -> impl Iterator<Item = Cow<'_, Correction>> {
        self.scratches.iter().flat_map(Scratch::parts).map(Cow::Owned).chain(self.corrections.iter().map(Cow::Borrowed))
    }

    /// The reading bare film's light stands on here.
    pub fn film_reading(&self) -> u64 {
        Reading::of(self).film()
    }

    /// `self`, once `before`, its clear film kept only while its file is read as it was picked: on another decode it is
    /// another light, asked again.
    pub fn keeping_film(mut self, before: &PipelineSettings) -> PipelineSettings {
        self.clear_film = self.clear_film.filter(|_| self.film_reading() == before.film_reading());
        self
    }

    /// Each scratch measured on another reading than this one moved onto `light`, bare film's as this decode holds it, and
    /// named anew as its patches lie on the light it had; one measured on this reading keeps its own, and a hair has none.
    pub fn measured_on(mut self, light: [f32; 3]) -> PipelineSettings {
        let now = Some(self.film_reading());
        for one in self.scratches.iter_mut().filter(|one| !one.hair && one.reading != now) {
            (one.id, one.base, one.reading) = (Id::new(), light, now);
        }
        self
    }

    /// The clear film `from` holds as this photo's decode does: the same film, its light moved by what this capture was
    /// exposed past that one.
    pub fn clear_film_from(&self, from: &PipelineSettings) -> Option<[f32; 3]> {
        let by = libm::exp2f(self.capture_stops - from.capture_stops);
        from.clear_film.map(|light| light.map(|l| l * by))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(points: usize) -> Scratch {
        Scratch::new((0..points).map(|i| Point::new(i as f64 * 0.01, 0.2)).collect(), [0.4; 3])
    }

    #[test]
    fn a_scratchs_parts_join_cover_its_path_fit_a_tile_and_keep_their_names() {
        for points in [2, 9, 10, 73] {
            let s = scratch(points);
            let parts: Vec<Correction> = s.parts().collect();
            assert!(parts.windows(2).all(|w| w[0].stroke.last() == w[1].stroke.first()), "{points}: a part starts where the last ends");
            assert_eq!((parts[0].stroke.first(), parts.last().unwrap().stroke.last()), (s.path.first(), s.path.last()));
            assert!(parts.iter().all(|p| p.stroke.len() >= 2 && (p.stroke.len() - 1) as f64 * Scratch::STEP + 2.0 * Scratch::RADIUS < 800.0), "{points}");
            assert_eq!(s.parts().map(|p| p.id).collect::<Vec<_>>(), parts.iter().map(|p| p.id).collect::<Vec<_>>());
            let mut names: Vec<Id> = parts.iter().map(|p| p.id).collect();
            names.dedup();
            assert_eq!(names.len(), parts.len());
        }
        // Twin: the same path repaired again is another scratch, whose parts are none of these.
        let (a, b) = (scratch(73), scratch(73));
        assert!(a.parts().all(|p| b.parts().all(|q| p.id != q.id)));
        assert!(scratch(1).parts().next().is_none() && scratch(0).parts().next().is_none());
    }

    #[test]
    fn a_clear_film_is_carried_to_another_capture_as_its_decode_holds_it() {
        let from = PipelineSettings { clear_film: Some([0.4, 0.2, 0.1]), capture_stops: 0.5, ..PipelineSettings::default() };
        let brighter = PipelineSettings { capture_stops: 1.5, ..PipelineSettings::default() };
        let carried = brighter.clear_film_from(&from).unwrap();
        assert!([0.8, 0.4, 0.2].iter().zip(carried).all(|(w, c)| (w - c).abs() < 1e-6), "{carried:?}");
        // Twins: exposed alike it is the same light, not the brighter one's, and none carries none.
        assert_eq!(from.clear_film_from(&from), from.clear_film);
        assert_ne!(Some(carried), from.clear_film);
        assert_eq!(from.clear_film_from(&brighter), None);
    }

    #[test]
    fn the_scratches_are_laid_before_the_dust() {
        let dust = Correction::new(vec![Point::new(0.5, 0.5)]);
        let s = PipelineSettings { scratches: vec![scratch(10)], corrections: vec![dust.clone()], ..PipelineSettings::default() };
        let laid: Vec<Id> = s.repairs().map(|c| c.id).collect();
        assert_eq!((laid.len(), laid.last()), (3, Some(&dust.id)));
        // Twin: the dust alone is laid on a photo without a scratch.
        assert_eq!(PipelineSettings { scratches: vec![], ..s }.repairs().map(|c| c.id).collect::<Vec<_>>(), [dust.id]);
    }
}
