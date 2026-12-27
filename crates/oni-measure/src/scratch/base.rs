//! The light clear film gives in a frame's decode, which a scratch's silver is measured under: the roll's film base, or
//! the clear film picked for its scratches alone.

use crate::dust::Limits;
use oni_settings::PipelineSettings;
use oni_settings::axis::graduation;

/// The roll's film base, else the clear film picked for its scratches, as this frame's decode holds it. None on a frame
/// that is no scanned negative, or with neither. A flat-field is left out: it moves a scratch and the film beside it alike.
pub fn light(s: &PipelineSettings) -> Option<[f32; 3]> {
    scanned(s).then(|| of_roll(s).or(s.clear_film)).flatten().filter(lit)
}

/// The light bare film gave on the reading `s` takes: a scratch's measured there, else `light`, as a roll's base may have
/// been picked on another encoding.
pub fn known(s: &PipelineSettings) -> Option<[f32; 3]> {
    let now = Some(s.film_reading());
    s.scratches.iter().find(|one| one.reading == now).map(|one| one.base).filter(lit).or_else(|| light(s))
}

/// Whether a frame's scratches ask for a clear film of their own, its roll having no film base to measure them against.
pub fn apart(s: &PipelineSettings) -> bool {
    scanned(s) && of_roll(s).is_none()
}

/// What `Measurer::base` `read` on the settings `start`, as that frame's decode holds it; none when it is no light.
pub fn picked(start: &PipelineSettings, read: [f32; 3]) -> Option<[f32; 3]> {
    Some(decoded(start, read, [0.0; 3])).filter(lit)
}

/// What a pick of `light` read on the settings `start`, whose decode holds it: `picked` the other way.
pub fn fractions(start: &PipelineSettings, light: [f32; 3]) -> [f32; 3] {
    let limits = Limits { gain: [1.0; 3], ..Limits::of(start) };
    let [r, g, b] = light.map(|l| l / start.capture_stops.exp2());
    [0, 1, 2].map(|c| graduation::fraction(limits.density(&[r, g, b, 1.0], c), start.mode))
}

/// A frame its roll moved to another reading of its RAW: the clear film it held as `film` reads there, at a capture of no
/// exposure, and its scratches on the film's light as this decode holds it, their own where it is found nowhere.
pub fn reread(mut s: PipelineSettings, film: Option<[f32; 3]>) -> PipelineSettings {
    if s.clear_film.is_some() {
        s.clear_film = s.clear_film_from(&PipelineSettings { clear_film: film, capture_stops: 0.0, ..PipelineSettings::default() });
    }
    measured(s)
}

/// `s`, each scratch measured on another reading of its file on the light its film gives now, its own where none is known.
pub fn measured(s: PipelineSettings) -> PipelineSettings {
    match light(&s) {
        Some(film) => s.measured_on(film),
        None => s,
    }
}

/// `s` once bare film reads as `film` holds it on the reading both take: its clear film where its roll gives it none, a
/// hand's own kept, and its scratches of another reading moved onto it.
pub fn followed(s: &PipelineSettings, film: [f32; 3]) -> PipelineSettings {
    let mut s = s.clone();
    if apart(&s) {
        s.clear_film = s.clear_film.or(Some(film));
    }
    s.measured_on(film)
}

fn scanned(s: &PipelineSettings) -> bool {
    !s.mode.is_digital() && s.mode.invert_flag() > 0.5
}

/// The roll's picked base, read back through its gains and this frame's capture; none where the frame reads its RAW
/// through a matrix the roll was not measured through, or the other way round, as its film gives another light there.
fn of_roll(s: &PipelineSettings) -> Option<[f32; 3]> {
    let reference = s.roll_reference.as_ref()?;
    let base = reference.base.filter(|_| !reference.awaiting_base && reference.camera_channels == s.camera_channels)?;
    Some(decoded(s, base, reference.stops))
}

/// The light stage 4 reads as `fractions` of the graduation at the gains `stops`, the capture's exposure put back.
fn decoded(s: &PipelineSettings, fractions: [f32; 3], stops: [f32; 3]) -> [f32; 3] {
    let limits = Limits { gain: stops.map(f32::exp2), ..Limits::of(s) };
    [0, 1, 2].map(|c| limits.light(graduation::value(fractions[c], s.mode), c) * s.capture_stops.exp2())
}

fn lit(light: &[f32; 3]) -> bool {
    light.iter().all(|l| l.is_finite() && *l > 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use oni_settings::ConversionMode;
    use oni_settings::cg::Point;
    use oni_settings::frame::{RollReference, Scratch};
    use oni_settings::id::Id;

    fn frame() -> PipelineSettings {
        let black = [0.19, 0.23, 0.31];
        let roll = RollReference { id: Id::new(), stops: [0.4, 0.0, -0.3], black, white: [0.53, 0.58, 0.67], base: Some(black), median: None, awaiting_base: false, camera_channels: true };
        PipelineSettings { roll_reference: Some(roll), capture_stops: 0.6, ..PipelineSettings::rest(ConversionMode::Negative, true) }
    }

    #[test]
    fn the_bases_light_reads_as_the_base_through_the_stages_own_density() {
        let s = frame();
        let light = light(&s).unwrap();
        let reference = s.roll_reference.as_ref().unwrap();
        let limits = Limits { gain: reference.stops.map(f32::exp2), ..Limits::of(&s) };
        let off = |light: [f32; 3]| (0..3).map(|c| (limits.density(&[light[0], light[1], light[2], 1.0], c) - graduation::value(reference.base.unwrap()[c], s.mode)).abs()).fold(0.0, f32::max);
        // What stage 4 is given is the decode with the capture's exposure taken off.
        assert!(off(light.map(|l| l / s.capture_stops.exp2())) < 1e-4, "{}", off(light.map(|l| l / s.capture_stops.exp2())));
        // Twins: the capture's exposure or the roll's gains left out read another base.
        assert!(off(light) > 0.1);
        let ungained = Limits { gain: [1.0; 3], ..limits };
        assert!((ungained.density(&[light[0] / s.capture_stops.exp2(); 4], 0) - graduation::value(0.19, s.mode)).abs() > 0.05);
    }

    #[test]
    fn a_frame_with_no_base_picked_or_that_is_no_scanned_negative_has_none() {
        let with = |change: &dyn Fn(&mut PipelineSettings)| {
            let mut s = frame();
            change(&mut s);
            light(&s)
        };
        assert!(with(&|s| s.roll_reference = None).is_none());
        assert!(with(&|s| s.roll_reference.as_mut().unwrap().base = None).is_none(), "its base skipped");
        assert!(with(&|s| s.roll_reference.as_mut().unwrap().awaiting_base = true).is_none());
        assert!(with(&|s| s.mode = ConversionMode::Positive).is_none() && with(&|s| s.mode = ConversionMode::Digital).is_none());
        assert!(with(&|s| s.camera_channels = false).is_none(), "read through a matrix its roll was not measured through");
        // Twin: the same frame as it stands has one.
        assert!(with(&|_| ()).is_some());
    }

    #[test]
    fn a_clear_film_serves_a_roll_with_no_base_alone_and_never_ends_its_wait() {
        let film = Some([0.5, 0.4, 0.3]);
        let with = |change: &dyn Fn(&mut RollReference)| {
            let mut s = PipelineSettings { clear_film: film, mode: ConversionMode::Monochrome, ..frame() };
            change(s.roll_reference.as_mut().unwrap());
            s
        };
        let (skipped, awaiting) = (with(&|r| r.base = None), with(&|r| (r.base, r.awaiting_base) = (None, true)));
        assert!([&skipped, &awaiting].iter().all(|s| apart(s) && light(s) == film));
        assert!(awaiting.roll_reference.as_ref().unwrap().awaiting_base);
        // Twins: a roll with its base asks for none and reads its own, and no slide or digital photo asks.
        let based = with(&|_| ());
        assert!(!apart(&based) && light(&based).is_some() && light(&based) != film);
        for mode in [ConversionMode::Positive, ConversionMode::Digital] {
            let other = PipelineSettings { mode, ..skipped.clone() };
            assert!(!apart(&other) && light(&other).is_none(), "{mode:?}");
        }
        // Twin: a light of nothing measures no silver.
        assert!(light(&PipelineSettings { clear_film: Some([0.5, 0.0, 0.3]), ..skipped }).is_none());
    }

    #[test]
    fn a_pick_reads_the_light_the_decode_holds_whatever_the_frames_gains_and_capture() {
        let held = [0.43, 0.36, 0.29];
        let start = PipelineSettings { capture_stops: 0.6, ..PipelineSettings::rest(ConversionMode::Negative, true) };
        let limits = Limits { gain: [1.0; 3], ..Limits::of(&start) };
        // What the pick reads: the decode with the capture's exposure taken off, on the graduation, at no gain.
        let evened = held.map(|l: f32| l / start.capture_stops.exp2());
        let span = graduation::value(1.0, start.mode) - graduation::value(0.0, start.mode);
        let read = [0, 1, 2].map(|c| (limits.density(&[evened[0], evened[1], evened[2], 1.0], c) - graduation::value(0.0, start.mode)) / span);
        let off = |light: [f32; 3]| light.iter().zip(held).map(|(l, h)| (l - h).abs()).fold(0.0, f32::max);
        assert!(off(picked(&start, read).unwrap()) < 1e-4, "{:?}", picked(&start, read));
        // The light read back gives the pick again.
        assert!(fractions(&start, held).iter().zip(read).all(|(f, r)| (f - r).abs() < 1e-4), "{:?}", fractions(&start, held));
        // Twin: the capture's exposure left out reads another light.
        assert!(off(picked(&PipelineSettings { capture_stops: 0.0, ..start }, read).unwrap()) > 0.1);
    }

    #[test]
    fn a_frame_read_again_measures_its_scratches_on_the_film_as_its_decode_holds_it() {
        let old = [0.2, 0.3, 0.4];
        let scratched = |s: PipelineSettings| PipelineSettings { scratches: vec![Scratch::new(vec![Point::new(0.1, 0.5), Point::new(0.9, 0.5)], old)], ..s };
        let based = reread(scratched(frame()), None);
        assert_eq!(Some(based.scratches[0].base), light(&frame()));
        // A roll with no base: the clear film, at this frame's own exposure.
        let mut skipped = PipelineSettings { clear_film: Some(old), ..scratched(frame()) };
        skipped.roll_reference.as_mut().unwrap().base = None;
        let moved = reread(skipped.clone(), Some([0.1, 0.2, 0.3]));
        assert_eq!(moved.clear_film, Some([0.1, 0.2, 0.3].map(|l: f32| l * 0.6f32.exp2())));
        assert_eq!(Some(moved.scratches[0].base), moved.clear_film);
        // Twins: a film found nowhere is asked again and leaves the scratches as they were; a frame that held none takes none.
        let lost = reread(skipped, None);
        assert_eq!((lost.clear_film, lost.scratches[0].base), (None, old));
        assert_eq!(reread(frame(), Some([0.1, 0.2, 0.3])).clear_film, None);
    }
    #[test]
    fn only_a_scratch_measured_on_another_reading_follows_the_film_and_a_hands_clear_film_is_kept() {
        let (old, film, mine) = ([0.2, 0.3, 0.4], [0.5, 0.4, 0.3], [0.45, 0.35, 0.25]);
        let mut s = frame();
        s.roll_reference.as_mut().unwrap().base = None;
        let on = |reading| Scratch { reading: Some(reading), ..Scratch::new(vec![Point::new(0.1, 0.5), Point::new(0.9, 0.5)], old) };
        let here = s.film_reading();
        s.scratches = vec![on(here), on(here ^ 1)];
        let moved = followed(&s, film);
        assert_eq!((moved.clear_film, moved.scratches[1].base, moved.scratches[1].reading), (Some(film), film, Some(here)));
        assert_ne!(moved.scratches[1].id, s.scratches[1].id, "another base is another repair, its patches made again");
        // Twin: the one measured on this reading stands as its Repair left it.
        assert_eq!(moved.scratches[0], s.scratches[0]);
        assert_eq!(followed(&PipelineSettings { clear_film: Some(mine), ..s.clone() }, film).clear_film, Some(mine));
        // A roll's base serves it: no clear film of its own.
        let based = followed(&PipelineSettings { scratches: s.scratches.clone(), ..frame() }, film);
        assert_eq!((based.clear_film, based.scratches[1].base), (None, film));
        // With no film known, a scratch of another reading waits on it; what is known is a scratch's own base first.
        assert_eq!(measured(s.clone()).scratches, s.scratches);
        assert_eq!((known(&s), known(&PipelineSettings { scratches: Vec::new(), ..s })), (Some(old), None));
    }
}
