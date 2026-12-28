//! A hair laid on known film and repaired: what is left of it against that film, and what the repair must leave alone.

use super::*;
use oni_fixtures::hair::{Film, film, hair};

const SIZE: (usize, usize) = (420, 380);

fn repair(on: &Film, path: &[At], open: [bool; 2]) -> Result<Repair, Unfit> {
    repaired(&Window { pixels: &on.light(), width: on.size.0 }, path, open)
}

/// `on` with the repair's light given back.
fn lifted(on: &Film, repair: &Repair) -> Film {
    let mut log = on.log.clone();
    for (at, gain) in &repair.gains {
        log[*at].iter_mut().zip(gain).for_each(|(v, g)| *v += f64::from(*g).ln());
    }
    Film { size: on.size, log }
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
fn a_hairs_light_is_given_back_whatever_it_blocks_and_only_light_is_added() {
    let (clean, path) = (film(SIZE, 7), hair((60.0, 90.0), 0.5));
    for amount in [0.15, 0.26, 0.5] {
        let hurt = clean.under(&path, |s| amount * (1.0 + 0.3 * (s * 9.0).sin()));
        let repair = repair(&hurt, &path, [true, true]).unwrap();
        let (before, after) = (line(&hurt, &clean, &path), line(&lifted(&hurt, &repair), &clean, &path));
        println!("{amount}: {before:.4} to {after:.4}");
        assert!(before > 0.8 * amount && after < grain(&clean, &path), "{amount}: {before:.4} to {after:.4}");
        assert!(repair.blocked == 0.0 && repair.gains.iter().all(|(_, g)| g.iter().all(|g| *g >= 1.0)));
        // Off the hair by more than a repair reaches, every pixel is the scan's.
        let reach = |at: usize| path.iter().map(|p| (p.0 - (at % SIZE.0) as f64).hypot(p.1 - (at / SIZE.0) as f64)).fold(f64::MAX, f64::min);
        assert!(repair.gains.iter().all(|(at, _)| reach(*at) < REACH + OVER as f64 + 1.0));
    }
}

#[test]
fn film_with_no_hair_is_left_as_it_is() {
    let path = hair((60.0, 90.0), 0.5);
    // How much the light is raised along the path, whether its ends lie within the film or are taken as they are.
    let raised = |on: &Film, open: [bool; 2]| repair(on, &path, open).map_or(0.0, |r| line(&lifted(on, &r), on, &path));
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
    let repair = repair(&hurt, &path, [true, true]).unwrap();
    assert!(line(&lifted(&hurt, &repair), &clean, &path) < grain(&clean, &path));
    // Twin: every channel given what the green blocks leaves the others off.
    let even = Repair { gains: repair.gains.iter().map(|(at, g)| (*at, [g[1]; 3])).collect(), ..repair };
    assert!(line(&lifted(&hurt, &even), &clean, &path) > 0.12);
}

#[test]
fn a_stretch_that_lets_nothing_through_is_left_and_the_rest_repaired() {
    let (clean, path) = (film(SIZE, 7), hair((60.0, 90.0), 0.5));
    let dense = |s: f64| (0.4..0.6).contains(&s);
    let hurt = clean.under(&path, |s| if dense(s) { 3.5 } else { 0.3 });
    let one = repair(&hurt, &path, [true, true]).unwrap();
    assert!((0.1..0.4).contains(&one.blocked), "{}", one.blocked);
    let after = lifted(&hurt, &one);
    let still = |on: &Film| line(on, &hurt, &path[130..170]);
    assert!(still(&after) == 0.0, "left as scanned");
    for rest in [&path[..100], &path[200..]] {
        assert!(line(&after, &clean, rest) < 0.05, "{}", line(&after, &clean, rest));
    }
    // Twins: a hair that lets a third of the light through is given it back there, and one dense all along is left whole.
    let third = clean.under(&path, |s| if dense(s) { 1.1 } else { 0.3 });
    let given = repair(&third, &path, [true, true]).unwrap();
    assert!(given.blocked == 0.0 && line(&lifted(&third, &given), &third, &path[130..170]) > 0.9);
    let whole = repair(&clean.under(&path, |_| 3.5), &path, [true, true]).unwrap();
    assert!(whole.blocked == 1.0 && whole.gains.is_empty());
}

#[test]
fn a_repair_stops_where_its_hair_does() {
    let (clean, path) = (film(SIZE, 7), hair((60.0, 90.0), 0.5));
    let hurt = clean.under(&path[30..270], |_| 0.4);
    let one = repair(&hurt, &path[30..270], [true, true]).unwrap();
    let after = lifted(&hurt, &one);
    let moved = |p: &[At]| line(&after, &hurt, p);
    assert!(line(&after, &clean, &path[30..60]) < 0.06 && line(&after, &clean, &path[240..270]) < 0.06);
    // The path runs 30 pixels on past the hair either way: a line drawn over clean film would show there.
    let far = repair(&hurt, &path, [true, true]).unwrap();
    let spilt = lifted(&hurt, &far);
    assert!(line(&spilt, &clean, &path[..30]) < 0.1 && line(&spilt, &clean, &path[270..]) < 0.1);
    // Twin: on the hair, the same repair moves the film by what it blocked, four times as much.
    assert!(moved(&path[60..240]) > 0.36);
}

#[test]
fn a_hair_that_leaves_under_the_holder_is_repaired_to_its_edge_and_the_holder_kept() {
    let (clean, path) = (film(SIZE, 7), hair((20.0, 90.0), 0.5));
    let mut hurt = clean.under(&path, |_| 0.4);
    let holder = 60;
    let cover = |on: &mut Film| on.log.iter_mut().enumerate().filter(|(i, _)| i % SIZE.0 < holder).for_each(|(_, v)| *v = [-6.0; 3]);
    cover(&mut hurt);
    let one = repair(&hurt, &path, [true, true]).unwrap();
    assert!(one.gains.iter().all(|(at, _)| at % SIZE.0 >= holder), "the holder is no film");
    let film: Vec<At> = path.iter().filter(|p| p.0 > holder as f64 + 6.0).copied().collect();
    let left = line(&lifted(&hurt, &one), &clean, &film);
    assert!(left < 0.05, "{left}");
    // Twin: the hair as it was, to the holder's edge.
    assert!(line(&hurt, &clean, &film) > 0.3);
}

#[test]
fn two_hairs_that_cross_are_each_given_their_light_back() {
    let (clean, one) = (film(SIZE, 7), hair((60.0, 90.0), 0.5));
    let other: Vec<At> = (0..260).map(|i| (one[150].0 + 60.0 - 0.46 * f64::from(i), one[150].1 - 115.0 + 0.888 * f64::from(i))).collect();
    let hurt = clean.under(&one, |_| 0.35).under(&other, |_| 0.35);
    let first = lifted(&hurt, &repair(&hurt, &one, [true, true]).unwrap());
    let both = lifted(&first, &repair(&first, &other, [true, true]).unwrap());
    let left = [line(&both, &clean, &one), line(&both, &clean, &other[10..250])];
    assert!(left.iter().all(|l| *l < 0.06), "{left:?}");
    // Twin: the first alone leaves the second.
    assert!(line(&first, &clean, &other[10..250]) > 0.25);
}

#[test]
fn a_line_too_wide_or_too_short_is_refused() {
    let (clean, path) = (film(SIZE, 7), hair((60.0, 90.0), 0.5));
    let mut wide = film(SIZE, 7);
    for (i, v) in wide.log.iter_mut().enumerate() {
        let off = path.iter().map(|p| (p.0 - (i % SIZE.0) as f64).hypot(p.1 - (i / SIZE.0) as f64)).fold(f64::MAX, f64::min);
        v.iter_mut().for_each(|v| *v -= 0.5 * (-off * off / 2.0 / 16.0).exp());
    }
    assert_eq!(repair(&wide, &path, [true, true]), Err(Unfit::Wide));
    assert_eq!(repair(&clean, &path[..20], [true, true]), Err(Unfit::Short));
    // Twin: a hair of its own width is repaired on the same path.
    assert!(repair(&clean.under(&path, |_| 0.5), &path, [true, true]).is_ok());
}

#[test]
fn a_dark_tone_of_the_picture_under_a_hair_is_no_holder() {
    let (clean, path) = (film(SIZE, 7), hair((20.0, 90.0), 0.5));
    let dark = |i: usize| i % SIZE.0 < 60;
    // The film left of a column darker by as much as a shadow of a slide is, then by as much as a holder.
    for by in [2.5, 4.5] {
        let darker = |on: &Film| Film { size: SIZE, log: on.log.iter().enumerate().map(|(i, v)| if dark(i) { v.map(|v| v - by) } else { *v }).collect() };
        let (still, hurt) = (darker(&clean), darker(&clean.under(&path, |_| 0.4)));
        let left = line(&lifted(&hurt, &repair(&hurt, &path, [true, true]).unwrap()), &still, &path[..30]);
        assert!(left < 0.12 && line(&hurt, &still, &path[..30]) > 0.3, "{by}: {left}");
        // Twin: as dark with no hair to see there, it is the holder and stays as it was.
        let covered = Film { size: SIZE, log: (0..hurt.log.len()).map(|i| if dark(i) { still.log[i] } else { hurt.log[i] }).collect() };
        assert!(repair(&covered, &path, [true, true]).unwrap().gains.iter().all(|(at, _)| !dark(*at)), "{by}");
    }
}

#[test]
fn a_hair_whose_path_stops_short_of_the_holder_is_repaired_to_its_edge() {
    let (clean, path) = (film(SIZE, 7), hair((20.0, 90.0), 0.5));
    let mut hurt = clean.under(&path, |_| 0.4);
    hurt.log.iter_mut().enumerate().filter(|(i, _)| i % SIZE.0 < 60).for_each(|(_, v)| *v = [-6.0; 3]);
    let from = |x: f64| path.iter().filter(|p| p.0 > x).copied().collect::<Vec<At>>();
    let one = repair(&hurt, &from(76.0), [true, true]).unwrap();
    let edge = &from(64.0)[..30];
    let left = line(&lifted(&hurt, &one), &clean, edge);
    // Twin: the same stretch as scanned.
    assert!(left < 0.1 && line(&hurt, &clean, edge) > 0.3, "{left}");
}

#[test]
fn a_dense_hair_on_dark_film_beside_the_holder_is_given_its_light_back() {
    let (clean, path) = (film(SIZE, 7), hair((20.0, 90.0), 0.5));
    // The film above row 176 darker by 1.4, as a picture's own tone is, evened out by row 192.
    let by = |i: usize| 1.4 * ((192.0 - (i / SIZE.0) as f64) / 16.0).clamp(0.0, 1.0);
    let still = Film { size: SIZE, log: clean.log.iter().enumerate().map(|(i, v)| v.map(|v| v - by(i))).collect() };
    let mut hurt = still.under(&path, |_| 1.4);
    hurt.log.iter_mut().enumerate().filter(|(i, _)| i % SIZE.0 < 60).for_each(|(_, v)| *v = [-6.0; 3]);
    let on: Vec<usize> = path.iter().filter(|p| p.0 > 70.0 && p.1 < 172.0).map(|p| p.1.round() as usize * SIZE.0 + p.0.round() as usize).collect();
    let left = |now: &Film| on.iter().map(|&i| now.log[i][1] - still.log[i][1]).sum::<f64>() / on.len() as f64;
    let one = repair(&hurt, &path, [true, true]).unwrap();
    let after = left(&lifted(&hurt, &one));
    println!("{:.3} before, {after:.3} left", left(&hurt));
    assert!(after.abs() < 0.35, "{after}");
    // Twins: the hair as scanned, and the holder kept.
    assert!(left(&hurt) < -1.0 && one.gains.iter().all(|(at, _)| at % SIZE.0 >= 60));
}

#[test]
fn a_faint_holder_met_aslant_by_a_dense_hair_is_kept_to_its_edge() {
    let (clean, path) = (film(SIZE, 7), hair((20.0, 90.0), 0.5));
    // A holder the lamp's flare lights, its edge soft and 60 degrees off the hair's own way: no hair shows under it.
    let (at, on) = (path[45], path[47]);
    let edge = (on.1 - at.1).atan2(on.0 - at.0) + 60f64.to_radians();
    let dark = |x: f64, y: f64| 1.0 / (1.0 + (2.0 * ((x - at.0) * edge.sin() - (y - at.1) * edge.cos())).exp());
    for amount in [0.7, 1.0] {
        let hair = clean.under(&path, |_| amount);
        let mixed = |i: usize| {
            let share = dark((i % SIZE.0) as f64, (i / SIZE.0) as f64);
            [0, 1, 2].map(|c| hair.log[i][c] * (1.0 - share) + (clean.log[i][c] - 3.0) * share)
        };
        let log = (0..hair.log.len()).map(mixed).collect();
        let hurt = Film { size: SIZE, log };
        let lifted = lifted(&hurt, &repair(&hurt, &path[50..], [true, true]).unwrap());
        // How much 6 pixels of the hair's middle are brightened, at the most.
        let most = |run: &[At]| run.windows(6).map(|run| line(&lifted, &hurt, &run.repeat(5))).fold(0.0, f64::max);
        let under = path.iter().take_while(|p| dark(p.0, p.1) > 0.5).count();
        let raised = most(&path[20..under]);
        println!("{amount}: {raised:.3} raised under the holder");
        // Twin: past its edge the hair is given its light back.
        assert!(raised < 0.2 && most(&path[60..90]) > 0.8 * amount, "{amount}: {raised}");
    }
}
