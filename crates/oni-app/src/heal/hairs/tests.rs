use super::*;
use crate::heal::scratches::{Part, patches, window};
use oni_fixtures::hair::{Film, film, hair as bent};
use oni_pipeline::corrections::{self, PatchKey};
use oni_settings::{ConversionMode, PipelineSettings, SourceEncoding};

/// A third of it is whole pixels, so a patch and the scan are reduced on one grid.
const SIZE: (usize, usize) = (702, 420);
/// The light bare film lets through on the synthetic film, which its silver is read under.
const BASE: [f32; 3] = [0.9, 0.7, 0.5];

fn fractions() -> (f64, f64) {
    (SIZE.0 as f64, SIZE.1 as f64)
}

fn hair_on(path: &[At]) -> Scratch {
    Scratch::hair(curve::resampled(path, Scratch::BEND).into_iter().map(|p| kept(p, fractions())).collect())
}

/// The patches of `one` measured on `scan`, and `scan` with them copied over it; the pixels two of them hold otherwise
/// than each other counted.
fn repaired_on(one: &Scratch, scan: &[[f32; 4]]) -> Option<(Vec<Part>, Vec<[f32; 4]>, usize)> {
    let window = window(one, fractions())?;
    let [x, y, w, h] = window.map(|v| v as usize);
    let read = (y..y + h).flat_map(|r| (x..x + w).map(move |c| r * SIZE.0 + c)).map(|i| scan[i]).collect();
    let parts = patches(one, fractions(), window, read)?;
    let (mut out, mut held, mut apart) = (scan.to_vec(), vec![false; scan.len()], 0);
    for part in &parts {
        let [x, y, w, _] = corrections::patch_rect(&part.correction, [0.0, 0.0, fractions().0, fractions().1]).map(|v| v as usize);
        for (k, p) in part.pixels.iter().enumerate() {
            let at = (y + k / w) * SIZE.0 + x + k % w;
            apart += usize::from(held[at] && out[at] != *p);
            (out[at], held[at]) = (*p, true);
        }
    }
    Some((parts, out, apart))
}

/// How far `scan` stands from the clean film along a path, by runs of 30 pixels, in natural log light.
fn left(scan: &[[f32; 4]], clean: &Film, path: &[At]) -> f64 {
    let at = |p: &At| p.1.round() as usize * SIZE.0 + p.0.round() as usize;
    let runs: Vec<f64> = path.chunks_exact(30).map(|run| run.iter().map(|p| f64::from(scan[at(p)][1]).ln() - clean.log[at(p)][1]).sum::<f64>() / 30.0).collect();
    (runs.iter().map(|r| r * r).sum::<f64>() / runs.len() as f64).sqrt()
}

#[test]
fn a_hairs_patches_give_its_light_back_with_no_seam_in_colour_and_in_grey() {
    let colour = film(SIZE, 21);
    let grey = Film { size: SIZE, log: colour.log.iter().map(|v| [v[1]; 3]).collect() };
    let path = bent((160.0, 120.0), 0.4);
    for clean in [&colour, &grey] {
        let hurt = clean.under(&path, |_| 0.4).light();
        let (parts, out, apart) = repaired_on(&hair_on(&path), &hurt).unwrap();
        assert!(parts.len() > 1 && apart == 0, "{} parts, {apart} pixels apart", parts.len());
        assert!(left(&hurt, clean, &path) > 0.35 && left(&out, clean, &path) < 0.06, "{}", left(&out, clean, &path));
        // Off the hair every pixel is the scan's, to the bit.
        let far = |i: usize| path.iter().all(|p| (p.0 - (i % SIZE.0) as f64).hypot(p.1 - (i / SIZE.0) as f64) > 32.0);
        assert!((0..out.len()).filter(|i| far(*i)).all(|i| out[i] == hurt[i]));
    }
}

#[test]
fn a_hair_and_a_scratch_that_cross_are_each_repaired_over_the_other_whichever_comes_first() {
    let clean = film(SIZE, 21);
    let path = bent((160.0, 120.0), 0.4);
    let row = path[150].1;
    let along: Vec<At> = (0..SIZE.0).map(|x| (x as f64, row)).collect();
    // The scratch lets light through: a share of the silver under it gone.
    let mut hurt = clean.under(&path, |_| 0.4).light();
    for (i, p) in hurt.iter_mut().enumerate() {
        let d = (i / SIZE.0) as f64 - row;
        for c in 0..3 {
            let silver = f64::from(BASE[c]).ln() - clean.log[i][c];
            p[c] *= (0.3 * silver * (-d * d / 2.0).exp()).exp() as f32;
        }
    }
    let steps = (SIZE.0 as f64 / Scratch::STEP) as usize;
    let scratch = Scratch::new((0..=steps).map(|i| Point::new(i as f64 / steps as f64, (row + 0.5) / fractions().1)).collect(), BASE);
    let hair = hair_on(&path);
    let clear = |scan: &[[f32; 4]]| (left(scan, &clean, &path), left(scan, &clean, &along[20..680]));
    let before = clear(&hurt);
    for order in [[&hair, &scratch], [&scratch, &hair]] {
        let first = repaired_on(order[0], &hurt).unwrap().1;
        let both = repaired_on(order[1], &first).unwrap().1;
        let after = clear(&both);
        println!("hair first {}: {before:.3?} to {after:.3?}", order[0].hair);
        assert!(after.0 < 0.08 && after.1 < 0.08, "{after:?}");
        // Twin: the first alone leaves the other.
        let one = clear(&first);
        assert!(one.0.max(one.1) > 0.15, "{one:?}");
    }
    assert!(before.0 > 0.3 && before.1 > 0.2, "{before:?}");
}

#[test]
fn a_hair_to_the_scans_edge_is_repaired_to_its_last_pixel() {
    let clean = film(SIZE, 22);
    let whole = bent((-20.0, 200.0), 0.2);
    let path: Vec<At> = whole.iter().filter(|p| p.0 >= 3.0).copied().collect();
    let hurt = clean.under(&whole, |_| 0.5).light();
    let (_, out, _) = repaired_on(&hair_on(&path), &hurt).unwrap();
    // The hair's first columns, past where the path starts, by the pixels nearest it.
    let edge = |scan: &[[f32; 4]]| {
        let near = whole.iter().filter(|p| (0.0..8.0).contains(&p.0)).map(|p| p.1.round() as usize * SIZE.0 + p.0.round() as usize);
        let off: Vec<f64> = near.map(|i| f64::from(scan[i][1]).ln() - clean.log[i][1]).collect();
        off.iter().sum::<f64>() / off.len() as f64
    };
    assert!(edge(&out).abs() < 0.15, "{}", edge(&out));
    // Twin: the scan as it was.
    assert!(edge(&hurt) < -0.4);
}

#[test]
fn a_hair_that_lets_nothing_through_is_filled_the_same_each_time_and_film_with_none_is_left() {
    let clean = film(SIZE, 23);
    let path = bent((160.0, 120.0), 0.4);
    let one = hair_on(&path);
    let dense = clean.under(&path, |_| 5.0).light();
    let (_, out, apart) = repaired_on(&one, &dense).unwrap();
    println!("{} left", left(&out, &clean, &path));
    assert!(apart == 0 && left(&dense, &clean, &path) > 4.0 && left(&out, &clean, &path) < 0.08);
    // Another pass on the same scan lays the same pixels, whatever threads made them.
    assert!(repaired_on(&one, &dense).unwrap().1 == out);
    // Twin: the same path on film no hair lies on changes nothing.
    assert!(repaired_on(&one, &clean.light()).unwrap().1 == clean.light());
}

#[test]
fn hairs_that_cross_are_each_repaired_over_the_other_dense_or_not() {
    let clean = film(SIZE, 21);
    let path = bent((160.0, 120.0), 0.4);
    let other: Vec<At> = (0..200).map(f64::from).map(|i| (path[150].0 + 50.0 - 0.5 * i, path[150].1 - 86.0 + 0.866 * i)).collect();
    for amount in [0.4, 5.0] {
        let hurt = clean.under(&path, |_| 0.5).under(&other, |_| amount).light();
        let first = repaired_on(&hair_on(&path), &hurt).unwrap().1;
        let both = repaired_on(&hair_on(&other), &first).unwrap().1;
        let after = [left(&both, &clean, &path), left(&both, &clean, &other)];
        println!("{amount}: {after:.3?}");
        assert!(after.iter().all(|l| *l < 0.1), "{amount}: {after:?}");
        // Twin: the first alone leaves the second.
        assert!(left(&first, &clean, &other) > 0.3);
    }
}

#[test]
fn a_hairs_patches_are_named_by_its_decode_and_the_repairs_before_it_and_by_no_film_base() {
    let (hair, scratch) = (hair_on(&bent((160.0, 120.0), 0.4)), Scratch::new(vec![Point::new(0.0, 0.5), Point::new(1.0, 0.5)], BASE));
    let s = PipelineSettings { scratches: vec![hair.clone(), scratch.clone()], ..PipelineSettings::rest(ConversionMode::Negative, false) };
    let names = |s: &PipelineSettings, one: &Scratch| one.parts().map(|part| PatchKey::of(s, &part)).collect::<Vec<_>>();
    let cleared = PipelineSettings { clear_film: Some([0.5; 3]), ..s.clone() };
    assert_eq!(names(&cleared, &hair), names(&s, &hair));
    // Twins: on another decode, or once a repair is laid under it, it is measured again, and so is a scratch over a hair.
    let read = PipelineSettings { source_encoding: Some(SourceEncoding::Linear), ..s.clone() };
    let after = PipelineSettings { scratches: vec![scratch.clone(), hair.clone()], ..s.clone() };
    for other in [&read, &after] {
        assert!(names(other, &hair).iter().zip(names(&s, &hair)).all(|(a, b)| *a != b));
        assert!(names(other, &scratch).iter().zip(names(&s, &scratch)).all(|(a, b)| *a != b));
    }
}

#[test]
fn the_pipeline_lays_a_hair_as_its_repair_at_every_scale_and_framing() {
    use oni_graph::{Image, Source};
    use oni_pipeline::{Inputs, Pipeline};
    let Some(mut g) = crate::render::graph() else {
        println!("SKIPPED the_pipeline_lays_a_hair_as_its_repair_at_every_scale_and_framing: no GPU");
        return;
    };
    let path = bent((160.0, 120.0), 0.4);
    let hurt = film(SIZE, 21).under(&path, |_| 0.4).light();
    let one = hair_on(&path);
    let (parts, whole, _) = repaired_on(&one, &hurt).unwrap();
    let sources: Vec<(oni_settings::id::Id, Source)> = parts.iter().map(|p| (p.correction.id, g.upload(p.width, p.height, &p.pixels).unwrap())).collect();
    let [scan, whole] = [&hurt, &whole].map(|v| g.upload(SIZE.0 as u32, SIZE.1 as u32, v).unwrap());
    let bare = PipelineSettings::default();
    let s = PipelineSettings { scratches: vec![one], ..bare.clone() };
    let mut pipeline = Pipeline::new();
    let off = |a: &[[f32; 4]], b: &[[f32; 4]]| a.iter().zip(b).map(|(a, b)| (a[1] / b[1] - 1.0).abs()).fold(0.0f32, f32::max);
    for (scale, most) in [(1.0, 1e-3), (1.0 / 3.0, 5e-3)] {
        let shown = |source: &Source| if scale == 1.0 { Image::new(source) } else { Image::new(source).lanczos(scale) };
        let inputs = Inputs { patches: sources.iter().map(|(id, p)| (*id, p)).collect(), ..Inputs::default() };
        let image = pipeline.patched(&mut g, shown(&scan), &s, scale, &inputs).unwrap();
        let mut read = |image: &Image| g.render(image, image.extent(), None).unwrap();
        let (got, want, before) = (read(&image), read(&shown(&whole)), read(&shown(&scan)));
        assert!(off(&got, &want) < most, "scale {scale}: {}", off(&got, &want));
        // Twin: the scan as it was is far from its repair.
        assert!(off(&before, &want) > 20.0 * most, "scale {scale}: {}", off(&before, &want));
    }
    let mut turned = oni_settings::frame::Geometry { crop: oni_settings::cg::Rect::new(0.1, 0.1, 0.8, 0.8), ..Default::default() };
    turned.rotate(1, fractions());
    for geometry in [turned, turned.straightened(3.0, fractions())] {
        let inputs = Inputs { patches: sources.iter().map(|(id, p)| (*id, p)).collect(), ..Inputs::default() };
        let mut framed = |source: &Source, s: &PipelineSettings| {
            let image = pipeline.framed(&mut g, Image::new(source), &PipelineSettings { geometry, ..s.clone() }, 1.0, &inputs).unwrap();
            g.render(&image, image.extent(), None).unwrap()
        };
        let (got, want, before) = (framed(&scan, &s), framed(&whole, &bare), framed(&scan, &bare));
        assert!(got.len() == want.len() && off(&got, &want) < 2e-3, "{}", off(&got, &want));
        // Twin: the same framing of the scan as it was holds the hair.
        assert!(off(&before, &want) > 0.1, "{}", off(&before, &want));
    }
}

#[test]
fn a_long_line_aslant_reads_the_film_about_it_alone_and_is_repaired_as_on_its_whole_box() {
    use crate::heal::scratches::pixels;
    let path: Vec<At> = (0..600).map(f64::from).map(|i| (60.0 + 0.9 * i, 40.0 + 0.55 * i)).collect();
    let (one, scan) = (hair_on(&path), film(SIZE, 21).under(&path, |_| 0.4).light());
    let read = |[x, y, w, h]: [u32; 4]| Ok((y..y + h).flat_map(|r| (x..x + w).map(move |c| r as usize * SIZE.0 + c as usize)).map(|i| scan[i]).collect());
    let at = window(&one, fractions()).unwrap();
    let made = |pixels: Vec<[f32; 4]>| patches(&one, fractions(), at, pixels).unwrap().into_iter().map(|part| part.pixels).collect::<Vec<_>>();
    assert!(made(pixels(&one, fractions(), at, read).unwrap()) == made(read(at).unwrap()));
    // On a larger scan, what is asked is a small share of the box.
    let size = (2000.0, 1500.0);
    let long: Vec<At> = (0..2300).map(f64::from).map(|i| (40.0 + 0.8 * i, 40.0 + 0.6 * i)).collect();
    let points = |path: &[At]| curve::resampled(path, Scratch::BEND).into_iter().map(|p| kept(p, size)).collect::<Vec<_>>();
    let asked = |one: &Scratch| {
        let (at, sum) = (window(one, size).unwrap(), std::cell::Cell::new(0));
        let blank = |[_, _, w, h]: [u32; 4]| {
            sum.set(sum.get() + w * h);
            Ok(vec![[0.5; 4]; (w * h) as usize])
        };
        pixels(one, size, at, blank).unwrap();
        f64::from(sum.get()) / f64::from(at[2] * at[3])
    };
    assert!(asked(&Scratch::hair(points(&long))) < 0.35);
    // Twin: a scratch, whose repair reads its whole box, asks for all of it.
    assert_eq!(asked(&Scratch::new(points(&long), BASE)), 1.0);
}
