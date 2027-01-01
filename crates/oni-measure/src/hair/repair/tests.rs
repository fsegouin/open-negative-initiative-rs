//! A hair laid on known film and repaired: what is left of it against that film, and what the repair must leave alone.

use super::*;
use oni_fixtures::hair::{Film, film, hair};

mod holder;

const SIZE: (usize, usize) = (420, 380);

fn repair(on: &Film, path: &[At], open: [bool; 2]) -> Lit {
    repaired(&Window { pixels: &on.light(), width: on.size.0 }, path, open)
}

/// `on` with the light its repair lays.
fn lifted(on: &Film, repair: &Lit) -> Film {
    let mut log = on.log.clone();
    repair.iter().for_each(|(at, light)| log[*at] = light.map(|v| f64::from(v).ln()));
    Film { size: on.size, log }
}

/// `on` under a hair along `path` as wide as `wide` tells at each place of it, that blocks `amount` over its whole width.
fn flat(on: &Film, path: &[At], amount: f64, wide: impl Fn(f64) -> f64) -> Film {
    let mut log = on.log.clone();
    for (i, v) in log.iter_mut().enumerate() {
        let (x, y) = ((i % on.size.0) as f64, (i / on.size.0) as f64);
        let (off, k) = path.iter().enumerate().map(|(k, p)| ((p.0 - x).hypot(p.1 - y), k)).min_by(|a, b| a.0.total_cmp(&b.0)).expect("a path");
        let share = 1.0 / (1.0 + ((off - wide(k as f64 / path.len() as f64) / 2.0) / 0.3).exp());
        v.iter_mut().for_each(|v| *v -= amount * share);
    }
    Film { size: on.size, log }
}

/// How far `on` stands from `clean` within `reach` of the path, over what stands there by its own grain, at each pixel.
fn about(on: &Film, clean: &Film, path: &[At], reach: f64) -> f64 {
    let near = |i: usize| path.iter().any(|p| (p.0 - (i % SIZE.0) as f64).hypot(p.1 - (i / SIZE.0) as f64) <= reach);
    let at: Vec<usize> = (0..on.log.len()).filter(|&i| near(i)).collect();
    let grey = |film: &Film, i: usize| film.log[i].iter().sum::<f64>() / 3.0;
    (at.iter().map(|&i| (grey(on, i) - grey(clean, i)).powi(2)).sum::<f64>() / at.len() as f64).sqrt()
}

/// What shows as a line: how far `on` stands from `clean` on the path, by stretches of 30 pixels, a channel at a time.
fn line(on: &Film, clean: &Film, path: &[At]) -> f64 {
    let at = |p: &At, c: usize| {
        let i = p.1.round() as usize * on.size.0 + p.0.round() as usize;
        on.log[i][c] - clean.log[i][c]
    };
    let runs: Vec<f64> = (0..3).flat_map(|c| path.chunks_exact(30).map(move |run| run.iter().map(|p| at(p, c)).sum::<f64>() / 30.0)).collect();
    (runs.iter().map(|r| r * r).sum::<f64>() / runs.len() as f64).sqrt()
}

/// What the film's own grain adds up to on the path, which nothing tells from a hair as faint: no repair does better.
fn grain(clean: &Film, path: &[At]) -> f64 {
    line(clean, &clean.smooth(), path)
}

#[test]
fn a_hairs_light_is_given_back_whatever_it_blocks_and_nothing_far_from_it_moves() {
    let (clean, path) = (film(SIZE, 7), hair((60.0, 90.0), 0.5));
    for amount in [0.15, 0.26, 0.5] {
        let hurt = clean.under(&path, |s| amount * (1.0 + 0.3 * (s * 9.0).sin()));
        let repair = repair(&hurt, &path, [true, true]);
        let (before, after) = (line(&hurt, &clean, &path), line(&lifted(&hurt, &repair), &clean, &path));
        println!("{amount}: {before:.4} to {after:.4}");
        assert!(before > 0.8 * amount && after < grain(&clean, &path), "{amount}: {before:.4} to {after:.4}");
        // Off the hair by more than a repair reaches, every pixel is the scan's.
        let reach = |at: usize| path.iter().map(|p| (p.0 - (at % SIZE.0) as f64).hypot(p.1 - (at / SIZE.0) as f64)).fold(f64::MAX, f64::min);
        assert!(repair.iter().all(|(at, _)| reach(*at) < 14.0 + OVER as f64 + 1.0));
    }
}

#[test]
fn film_with_no_hair_is_left_as_it_is() {
    let path = hair((60.0, 90.0), 0.5);
    // How much the light is raised along the path, whether its ends lie within the film or are taken as they are.
    let raised = |on: &Film, open: [bool; 2]| line(&lifted(on, &repair(on, &path, open)), on, &path);
    let clean: Vec<Film> = (7..13).map(|seed| film(SIZE, seed)).collect();
    let read: Vec<f64> = clean.iter().flat_map(|on| [[true; 2], [false; 2]].map(|open| raised(on, open))).collect();
    assert!(read.iter().all(|r| *r < 0.02), "{read:.4?}");
    // Twin: the same path over a hair is given its light back.
    assert!(raised(&clean[0].under(&path, |_| 0.26), [true; 2]) > 0.2);
}

#[test]
fn a_channel_is_measured_alone() {
    let (clean, path) = (film(SIZE, 7), hair((60.0, 90.0), 0.5));
    let grey = clean.under(&path, |_| 0.4);
    // A hair that blocks less red than blue, as a fibre of one colour does.
    let share = [0.4, 1.0, 1.5];
    let log = grey.log.iter().zip(&clean.log).map(|(h, c)| [0, 1, 2].map(|k| c[k] + (h[k] - c[k]) * share[k])).collect();
    let hurt = Film { size: SIZE, log };
    let repair = repair(&hurt, &path, [true, true]);
    assert!(line(&lifted(&hurt, &repair), &clean, &path) < grain(&clean, &path));
    // Twin: every channel given what the green blocks leaves the others off.
    let green = |at: usize, light: [f32; 3]| (f64::from(light[1]).ln() - hurt.log[at][1]).exp();
    let even: Lit = repair.iter().map(|(at, light)| (*at, hurt.log[*at].map(|v| (v.exp() * green(*at, *light)) as f32))).collect();
    assert!(line(&lifted(&hurt, &even), &clean, &path) > 0.12);
}

#[test]
fn a_stretch_that_lets_nothing_through_is_filled_with_the_films_own_tone_and_grain() {
    let (clean, path) = (film(SIZE, 7), hair((60.0, 90.0), 0.5));
    let hurt = clean.under(&path, |s| if (0.4..0.6).contains(&s) { 5.0 } else { 0.3 });
    let after = lifted(&hurt, &repair(&hurt, &path, [true, true]));
    for rest in [&path[..100], &path[200..]] {
        assert!(line(&after, &clean, rest) < 0.06, "{}", line(&after, &clean, rest));
    }
    // The deviation of a film from its tone on the filled stretch, each channel, and the tone's own error there.
    let (smooth, dense) = (clean.smooth(), &path[125..175]);
    let at = |on: &Film, c: usize| dense.iter().map(|p| p.1.round() as usize * SIZE.0 + p.0.round() as usize).map(|i| on.log[i][c] - smooth.log[i][c]).collect::<Vec<_>>();
    let told = |on: &Film| {
        [0, 1, 2].map(|c| {
            let v = at(on, c);
            let mean = v.iter().sum::<f64>() / v.len() as f64;
            (mean, (v.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / v.len() as f64).sqrt())
        })
    };
    let (made, film, scanned) = (told(&after), told(&clean), told(&hurt));
    println!("{made:.3?} of {film:.3?}");
    for c in 0..3 {
        assert!(made[c].0.abs() < 0.09 && (0.7..1.4).contains(&(made[c].1 / film[c].1)), "{c}: {made:.3?} {film:.3?}");
        // Twin: as scanned, the stretch is black.
        assert!(scanned[c].0 < -3.0);
    }
}

#[test]
fn a_hair_flat_across_its_width_is_given_back_whole_whatever_that_width() {
    let (clean, path) = (film(SIZE, 7), hair((60.0, 90.0), 0.5));
    for (amount, wide) in [(1.6, 5.5), (0.9, 5.5), (0.5, 4.0)] {
        // As wide all along, then thinner at one end.
        for taper in [0.0, 0.5] {
            let hurt = flat(&clean, &path, amount, |s| wide * (1.0 - taper * s));
            let after = lifted(&hurt, &repair(&hurt, &path, [true, true]));
            let (left, before) = (about(&after, &clean, &path, wide / 2.0), about(&hurt, &clean, &path, wide / 2.0));
            println!("{amount} on {wide}, taper {taper}: {before:.3} to {left:.3}, line {:.3}", line(&after, &clean, &path));
            assert!(left < 0.16 && line(&after, &clean, &path) < 0.09, "{amount} on {wide}: {left:.3}");
            // Twin: as scanned.
            assert!(before > 0.6 * amount);
        }
    }
}

#[test]
fn a_hair_on_a_slides_deep_tones_is_repaired_on_every_channel() {
    let path = hair((60.0, 90.0), 0.5);
    let deep = |on: Film| Film { size: SIZE, log: on.log.iter().map(|v| [v[0] - 2.0, v[1] - 2.6, v[2] - 3.1]).collect() };
    let clean = deep(film(SIZE, 11));
    let hurt = flat(&clean, &path, 1.2, |_| 4.0);
    let after = lifted(&hurt, &repair(&hurt, &path, [true, true]));
    for c in 0..3 {
        let alone = |on: &Film| Film { size: SIZE, log: on.log.iter().map(|v| [v[c]; 3]).collect() };
        // Twin: as scanned.
        assert!(line(&alone(&after), &alone(&clean), &path) < 0.09 && line(&alone(&hurt), &alone(&clean), &path) > 1.0, "{c}");
    }
}

#[test]
fn a_strand_that_leaves_a_hair_goes_with_it_and_one_apart_stays() {
    let (clean, path) = (film(SIZE, 7), hair((60.0, 90.0), 0.5));
    let way = |k: usize| (path[k + 1].0 - path[k].0, path[k + 1].1 - path[k].1);
    // From the hair's middle, off it by a third of its length, to 7 pixels.
    let strand = |from: usize, off: f64| {
        let (at, t) = (path[from], way(from));
        let place = |i: f64| (at.0 + t.0 * i - t.1 * (off + i / 3.0), at.1 + t.1 * i + t.0 * (off + i / 3.0));
        (0..16).map(f64::from).map(place).collect::<Vec<At>>()
    };
    let (joined, apart) = (strand(150, 0.0), strand(60, 32.0));
    let hurt = clean.under(&path, |_| 0.9).under(&joined, |_| 0.8).under(&apart, |_| 0.8);
    let after = lifted(&hurt, &repair(&hurt, &path, [true, true]));
    let left = |on: &Film, p: &[At]| about(on, &clean, p, 1.0);
    println!("{:.3} to {:.3}", left(&hurt, &joined[9..]), left(&after, &joined[9..]));
    assert!(left(&after, &joined[9..]) < 0.4 * left(&hurt, &joined[9..]));
    // Twin: the strand past the hair's reach is no part of it.
    assert!(about(&after, &hurt, &apart, 1.0) == 0.0);
}

#[test]
fn a_mark_too_short_to_be_measured_and_a_bundle_wider_than_a_curve_are_repaired() {
    let (clean, path) = (film(SIZE, 7), hair((60.0, 90.0), 0.5));
    let mark = &path[140..152];
    let hurt = clean.under(mark, |_| 0.8);
    // On its own length, and on the longer path a line followed through it may take.
    for on in [mark, &path[126..166]] {
        let left = about(&lifted(&hurt, &repair(&hurt, on, [true, true])), &clean, mark, 2.0);
        println!("mark of {}: {left:.3}", on.len());
        assert!(left < 0.2 && about(&hurt, &clean, mark, 2.0) > 0.4, "{left}");
    }
    // Hairs side by side over 15 pixels, some darker than others.
    let mut hurt = Film { size: SIZE, log: clean.log.clone() };
    for (by, amount) in [(-7.0, 0.3), (-4.0, 0.5), (-1.0, 0.7), (1.5, 0.6), (4.0, 0.5), (7.5, 0.3)] {
        hurt = hurt.under(&path[40..260].iter().map(|p| (p.0 - by * 0.6, p.1 + by * 0.8)).collect::<Vec<_>>(), |_| amount);
    }
    let after = lifted(&hurt, &repair(&hurt, &path[40..260], [true, true]));
    let (before, left) = (about(&hurt, &clean, &path[60..240], 9.0), about(&after, &clean, &path[60..240], 9.0));
    println!("bundle {before:.3} to {left:.3}");
    // Twin: as scanned.
    assert!(before > 0.35 && left < 0.45 * before);
    // Each strand alone, so one left as it was does not hide among the others.
    for by in [-7.0, -4.0, -1.0, 1.5, 4.0, 7.5] {
        let strand: Vec<At> = path[60..240].iter().map(|p| (p.0 - by * 0.6, p.1 + by * 0.8)).collect();
        let (before, left) = (line(&hurt, &clean, &strand), line(&after, &clean, &strand));
        println!("strand {by}: {before:.3} to {left:.3}, {:.3}", left / before);
        assert!(left < 0.3 * before, "{by}: {before:.3} to {left:.3}");
    }
}

#[test]
fn a_bundle_goes_on_a_stretch_past_where_its_width_tells_it() {
    let places = || (0..320).flat_map(|along| (-12..=12).map(move |off| (f64::from(along), f64::from(off))));
    let near: Vec<Near> = places().enumerate().map(|(at, (along, off))| Near { at, along, off }).collect();
    // Strands 4 pixels wide as a curve's, thinned to one line from 160 on.
    let dark = |(along, off): (f64, f64)| -0.6 * (-off * off / 2.0 / if along < 160.0 { 16.0f64 } else { 1.0 }).exp();
    let told = kinds(&places().map(dark).collect::<Vec<_>>(), &near, 320);
    assert!(told[..195].iter().all(|kind| *kind == Kind::Wide));
    // Twin: farther on, the line is a line.
    assert!(told[240..].iter().all(|kind| *kind == Kind::Line));
}

#[test]
fn a_hair_curled_on_itself_is_given_its_light_back() {
    let clean = film(SIZE, 7);
    // A straight run, one turn of a loop 14 pixels in radius, and on.
    let mut path: Vec<At> = (0..60).map(|i| (140.0 + f64::from(i), 200.0)).collect();
    path.extend((1..88).map(|i| f64::from(i) / 14.0).map(|a| (199.0 + 14.0 * a.sin(), 214.0 - 14.0 * a.cos())));
    path.extend((0..60).map(|i| (200.0 + f64::from(i), 200.0)));
    let hurt = clean.under(&path, |_| 0.6);
    let after = lifted(&hurt, &repair(&hurt, &path, [true, true]));
    println!("{:.3} to {:.3}", about(&hurt, &clean, &path, 1.0), about(&after, &clean, &path, 1.0));
    assert!(about(&after, &clean, &path, 1.0) < 0.16);
    // Twin: as scanned.
    assert!(about(&hurt, &clean, &path, 1.0) > 0.5);
}

#[test]
fn a_faint_hair_over_hard_detail_is_left_no_worse() {
    let (clean, path) = (film(SIZE, 7), hair((60.0, 90.0), 0.5));
    // Hard strokes across the hair's way, 0.9 of log light from dark to light.
    let stroke = |i: usize| 0.45 * (((i % SIZE.0) as f64 + 0.5 * (i / SIZE.0) as f64) / 3.0).sin().signum();
    let hard = Film { size: SIZE, log: clean.log.iter().enumerate().map(|(i, v)| v.map(|v| v + stroke(i))).collect() };
    for amount in [0.05, 0.15] {
        let hurt = hard.under(&path, |_| amount);
        let one = repair(&hurt, &path, [true, true]);
        let (before, after) = (about(&hurt, &hard, &path, 5.5), about(&lifted(&hurt, &one), &hard, &path, 5.5));
        println!("{amount}: {before:.3} to {after:.3}");
        assert!(after < before + 0.02, "{amount}: {before:.3} to {after:.3}");
    }
    // Twin: the detail taken for the hair and evened out would be far off it.
    assert!(about(&clean, &hard, &path, 5.5) > 0.4);
}

#[test]
fn a_repair_gives_the_same_pixels_every_time() {
    let (clean, path) = (film(SIZE, 7), hair((60.0, 90.0), 0.5));
    let hurt = clean.under(&path, |_| 3.5);
    let one = repair(&hurt, &path, [true, true]);
    assert!(!one.is_empty() && one == repair(&hurt, &path, [true, true]));
    // Twin: another grain fills it otherwise.
    assert!(one != repair(&film(SIZE, 8).under(&path, |_| 3.5), &path, [true, true]));
}

#[test]
fn a_repair_stops_where_its_hair_does() {
    let (clean, path) = (film(SIZE, 7), hair((60.0, 90.0), 0.5));
    let hurt = clean.under(&path[30..270], |_| 0.4);
    let one = repair(&hurt, &path[30..270], [true, true]);
    let after = lifted(&hurt, &one);
    let moved = |p: &[At]| line(&after, &hurt, p);
    assert!(line(&after, &clean, &path[30..60]) < 0.06 && line(&after, &clean, &path[240..270]) < 0.06);
    // The path runs 30 pixels on past the hair either way: a line drawn over clean film would show there.
    let far = repair(&hurt, &path, [true, true]);
    let spilt = lifted(&hurt, &far);
    assert!(line(&spilt, &clean, &path[..30]) < 0.1 && line(&spilt, &clean, &path[270..]) < 0.1);
    // Twin: on the hair, the same repair moves the film by what it blocked, four times as much.
    assert!(moved(&path[60..240]) > 0.36);
}

#[test]
fn a_dense_hair_with_no_clean_film_in_reach_takes_the_films_tone() {
    // A strip its hair nearly covers: no shift lands a run on film alone.
    let size = (300, 14);
    let (clean, path) = (film(size, 7), (20..280).map(|x| (f64::from(x), 7.0)).collect::<Vec<At>>());
    let hurt = clean.under(&path, |_| 5.0);
    let after = lifted(&hurt, &repair(&hurt, &path, [true, true]));
    let left = |on: &Film| (40..260).map(|x| 7 * size.0 + x).map(|i| (on.log[i][1] - clean.log[i][1]).abs()).sum::<f64>() / 220.0;
    println!("{:.3} to {:.3}", left(&hurt), left(&after));
    // Twin: as scanned, the strip is black.
    assert!(left(&after) < 0.5 && left(&hurt) > 4.0, "{}", left(&after));
}

#[test]
fn a_speck_on_a_hair_with_no_clean_film_in_reach_takes_the_films_tone() {
    // The strip its hair nearly covers again, a place of it far darker than the light a hair is given back.
    let size = (300, 14);
    let (clean, path) = (film(size, 7), (20..280).map(|x| (f64::from(x), 7.0)).collect::<Vec<At>>());
    let hurt = clean.under(&path, |_| 0.6).under(&path[128..133], |_| 5.0);
    let after = lifted(&hurt, &repair(&hurt, &path, [true, true]));
    let left = |on: &Film| (149..152).map(|x| 7 * size.0 + x).map(|i| (on.log[i][1] - clean.log[i][1]).abs()).sum::<f64>() / 3.0;
    println!("{:.3} to {:.3}", left(&hurt), left(&after));
    // Twin: as scanned, the speck is black.
    assert!(left(&after) < 0.5 && left(&hurt) > 4.0, "{}", left(&after));
}

#[test]
fn two_hairs_that_cross_are_each_given_their_light_back() {
    let (clean, one) = (film(SIZE, 7), hair((60.0, 90.0), 0.5));
    let other: Vec<At> = (0..260).map(|i| (one[150].0 + 60.0 - 0.46 * f64::from(i), one[150].1 - 115.0 + 0.888 * f64::from(i))).collect();
    let hurt = clean.under(&one, |_| 0.35).under(&other, |_| 0.35);
    let first = lifted(&hurt, &repair(&hurt, &one, [true, true]));
    let both = lifted(&first, &repair(&first, &other, [true, true]));
    let left = [line(&both, &clean, &one), line(&both, &clean, &other[10..250])];
    assert!(left.iter().all(|l| *l < 0.06), "{left:?}");
    // Twin: the first alone leaves the second.
    assert!(line(&first, &clean, &other[10..250]) > 0.25);
}
