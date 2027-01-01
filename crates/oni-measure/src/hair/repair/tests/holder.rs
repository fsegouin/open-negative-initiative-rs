//! A hair that meets the holder: repaired to its edge, and nothing of the holder taken for film.

use super::*;

#[test]
fn a_hair_that_leaves_under_the_holder_is_repaired_to_its_edge_and_the_holder_kept() {
    let (clean, path) = (film(SIZE, 7), hair((20.0, 90.0), 0.5));
    let mut hurt = clean.under(&path, |_| 0.4);
    let holder = 60;
    let cover = |on: &mut Film| on.log.iter_mut().enumerate().filter(|(i, _)| i % SIZE.0 < holder).for_each(|(_, v)| *v = [-6.0; 3]);
    cover(&mut hurt);
    let one = repair(&hurt, &path, [true, true]);
    assert!(one.iter().all(|(at, _)| at % SIZE.0 >= holder), "the holder is no film");
    let film: Vec<At> = path.iter().filter(|p| p.0 > holder as f64 + 6.0).copied().collect();
    let left = line(&lifted(&hurt, &one), &clean, &film);
    assert!(left < 0.05, "{left}");
    // Twin: the hair as it was, to the holder's edge.
    assert!(line(&hurt, &clean, &film) > 0.3);
}

#[test]
fn a_hair_that_lets_nothing_through_is_filled_to_the_holder_and_the_holder_kept() {
    let (clean, path) = (film(SIZE, 7), hair((20.0, 90.0), 0.5));
    let mut hurt = clean.under(&path, |_| 5.0);
    let holder = 60;
    hurt.log.iter_mut().enumerate().filter(|(i, _)| i % SIZE.0 < holder).for_each(|(_, v)| *v = [-6.0; 3]);
    let one = repair(&hurt, &path, [true, true]);
    assert!(one.iter().all(|(at, _)| at % SIZE.0 >= holder), "the holder is no film");
    // Past where the film on both its sides is clear of the holder, which it meets aslant.
    let film: Vec<At> = path.iter().filter(|p| p.0 > holder as f64 + FLANK.1).copied().collect();
    let left = line(&lifted(&hurt, &one), &clean, &film);
    println!("{left:.3} left");
    // Twin: as scanned, the hair is black there.
    assert!(left < 0.2 && line(&hurt, &clean, &film) > 3.0, "{left}");
}

#[test]
fn a_dark_tone_of_the_picture_under_a_hair_is_no_holder() {
    let (clean, path) = (film(SIZE, 7), hair((20.0, 90.0), 0.5));
    let dark = |i: usize| i % SIZE.0 < 60;
    // The film left of a column darker by as much as a shadow of a slide is, then by as much as a holder.
    for by in [2.5, 4.5] {
        let darker = |on: &Film| Film { size: SIZE, log: on.log.iter().enumerate().map(|(i, v)| if dark(i) { v.map(|v| v - by) } else { *v }).collect() };
        let (still, hurt) = (darker(&clean), darker(&clean.under(&path, |_| 0.4)));
        let left = line(&lifted(&hurt, &repair(&hurt, &path, [true, true])), &still, &path[..30]);
        assert!(left < 0.12 && line(&hurt, &still, &path[..30]) > 0.3, "{by}: {left}");
        // Twin: as dark with no hair to see there, it is the holder and stays as it was.
        let covered = Film { size: SIZE, log: (0..hurt.log.len()).map(|i| if dark(i) { still.log[i] } else { hurt.log[i] }).collect() };
        assert!(repair(&covered, &path, [true, true]).iter().all(|(at, _)| !dark(*at)), "{by}");
    }
}

#[test]
fn a_hair_whose_path_stops_short_of_the_holder_is_repaired_to_its_edge() {
    let (clean, path) = (film(SIZE, 7), hair((20.0, 90.0), 0.5));
    let mut hurt = clean.under(&path, |_| 0.4);
    hurt.log.iter_mut().enumerate().filter(|(i, _)| i % SIZE.0 < 60).for_each(|(_, v)| *v = [-6.0; 3]);
    let from = |x: f64| path.iter().filter(|p| p.0 > x).copied().collect::<Vec<At>>();
    let one = repair(&hurt, &from(76.0), [true, true]);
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
    let one = repair(&hurt, &path, [true, true]);
    let after = left(&lifted(&hurt, &one));
    println!("{:.3} before, {after:.3} left", left(&hurt));
    assert!(after.abs() < 0.35, "{after}");
    // Twins: the hair as scanned, and the holder kept.
    assert!(left(&hurt) < -1.0 && one.iter().all(|(at, _)| at % SIZE.0 >= 60));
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
        let lifted = lifted(&hurt, &repair(&hurt, &path[50..], [true, true]));
        // How much 6 pixels of the hair's middle are brightened, at the most.
        let most = |run: &[At]| run.windows(6).map(|run| line(&lifted, &hurt, &run.repeat(5))).fold(0.0, f64::max);
        let under = path.iter().take_while(|p| dark(p.0, p.1) > 0.5).count();
        let raised = most(&path[20..under]);
        println!("{amount}: {raised:.3} raised under the holder");
        // Twin: past its edge the hair is given its light back.
        assert!(raised < 0.2 && most(&path[60..90]) > 0.8 * amount, "{amount}: {raised}");
    }
}
