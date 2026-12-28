//! Lines too faint and too straight for a hair's own follower, on film with grain, each verdict with its twin.

use super::super::evidence::Evidence;
use super::super::follow::{asked, extended, joined};
use super::super::{follow, followed};
use super::*;
use oni_fixtures::hair::{Film, film, hair, off};

const SIZE: (usize, usize) = (760, 760);

/// A line of `long` pixels about `middle`, at `turn` degrees, bent as a scratch is.
fn line(middle: At, turn: f64, long: isize) -> Vec<At> {
    let (sin, cos) = turn.to_radians().sin_cos();
    let at = |s: f64| (s, 0.0001 * s * s);
    (-long / 2..long / 2).map(|i| at(i as f64)).map(|(u, v)| (middle.0 + u * cos - v * sin, middle.1 + u * sin + v * cos)).collect()
}

/// A place `by` pixels off the middle of `path`.
fn beside(path: &[At], by: f64) -> At {
    let (at, (nx, ny)) = across(path)[path.len() / 2];
    (at.0 + nx * by, at.1 + ny * by)
}

fn click(on: &Film, at: At) -> Option<Followed> {
    followed(&mut Evidence::new(Scan::new(on.size, &|window| on.mean(window))), at, asked(0.5)).unwrap()
}

/// The share of `path` that `found` covers, and the most of `found` runs past it.
fn read(found: &[At], path: &[At]) -> (f64, f64) {
    let covered = off(path, found).iter().filter(|d| **d < 3.0).count() as f64 / path.len() as f64;
    (covered, off(found, path).into_iter().fold(0.0, f64::max))
}

#[test]
fn a_faint_straight_line_is_followed_to_both_ends_from_one_click_at_any_turn() {
    let mut others = Vec::new();
    for (seed, turn) in [0.0, 21.0, 45.0, 68.0, 90.0, 124.0, 159.0].into_iter().enumerate() {
        let (clean, path) = (film(SIZE, 21 + seed as u64), line((380.0, 380.0), turn, 560));
        let hurt = clean.under(&path, |_| 0.08);
        let found = click(&hurt, beside(&path, 4.0)).unwrap_or_else(|| panic!("{turn}: none"));
        let (covered, past) = read(&found.path, &path);
        let read_scan = |window: [usize; 4]| hurt.mean(window);
        let bent = follow::followed(&mut Evidence::new(Scan::new(SIZE, &read_scan)), beside(&path, 4.0), asked(1.0)).unwrap();
        let alone = bent.map_or(0.0, |bent| read(&bent.path, &path).0);
        println!("{turn}: strength {:.1}, {covered:.2} covered, {past:.1} px past it, {alone:.2} by the other way", found.strength);
        assert!(covered > 0.9 && past < 40.0, "{turn}: {covered:.2} covered, {past:.1} past");
        // As the tool asks it: every faint path takes part, and the slider only tells what shows.
        let shown = followed(&mut Evidence::new(Scan::new(SIZE, &read_scan)), beside(&path, 4.0), asked(1.0)).unwrap().expect("a line");
        assert!(shown.strength >= asked(0.5) && read(&shown.path, &path).0 > 0.9, "{turn}: {:.2}", read(&shown.path, &path).0);
        others.push(alone);
        // Twin: the film as it was holds none.
        assert!(click(&clean, beside(&path, 4.0)).is_none(), "{turn}: on clean film");
    }
    // Twin: a hair's own follower loses most of them on the way.
    assert!(others.iter().filter(|alone| **alone < 0.6).count() >= 4, "{others:.2?}");
}

#[test]
fn a_line_is_carried_over_a_stretch_that_does_not_show_and_not_over_a_long_one() {
    let (clean, path) = (film(SIZE, 5), line((380.0, 380.0), 12.0, 640));
    let end = |found: &Followed| off(&path[600..601], &found.path)[0];
    let gap = |from: f64, to: f64| clean.under(&path, |s| if (from..to).contains(&s) { 0.0 } else { 0.16 });
    let over = click(&gap(0.5, 0.58), path[200]).expect("a line");
    assert!(end(&over) < 4.0, "{}", end(&over));
    // A longer one, which a line less sure of itself would stop at.
    let turned = line((380.0, 380.0), 71.0, 640);
    let over = click(&clean.under(&turned, |s| if (0.5..0.62).contains(&s) { 0.0 } else { 0.16 }), turned[200]).expect("a line");
    assert!(off(&turned[600..601], &over.path)[0] < 4.0);
    // Twin: over 190 pixels of film nothing tells it is the same one.
    let short = click(&gap(0.35, 0.65), path[120]).expect("a line");
    assert!(end(&short) > 100.0, "{}", end(&short));
}

#[test]
fn a_line_runs_to_the_scans_edge_where_that_cuts_it() {
    for turn in [0.0, 30.0, 90.0] {
        let (clean, whole) = (film(SIZE, 13), line((380.0, 380.0), turn, 1200));
        let on = |p: &&At| p.0 > -0.5 && p.1 > -0.5 && p.0 < 759.5 && p.1 < 759.5;
        let path: Vec<At> = whole.iter().filter(on).copied().collect();
        let hurt = clean.under(&whole, |_| 0.12);
        // By this way alone too, on a darker one, as the other also runs to the edge.
        let darker = clean.under(&whole, |_| 0.2);
        let alone = super::followed(&mut Scan::new(SIZE, &|window| darker.mean(window)), path[path.len() / 3], asked(0.5)).unwrap();
        for found in [click(&hurt, path[path.len() / 3]), alone] {
            let found = found.expect("a line");
            let ends = [&path[..1], &path[path.len() - 1..]].map(|end| off(end, &found.path)[0]);
            assert!(ends.iter().all(|end| *end < 14.0), "{turn}: {ends:?}");
        }
        // Twin: one that ends within the film is not carried to the edge.
        let within = line((380.0, 380.0), turn, 400);
        let found = click(&clean.under(&within, |_| 0.12), within[200]).expect("a line");
        assert!(read(&found.path, &within).1 < 40.0, "{turn}");
    }
}

#[test]
fn two_lines_that_nearly_meet_stay_two() {
    let clean = film((1100, 380), 17);
    let one: Vec<At> = (120..420).map(|x| (f64::from(x), 200.0)).collect();
    // The other starts far back or past the first's end, and crosses the first's own run 60 to 130 pixels past it.
    for (from, side, turn) in [(60, 8.0, 0.06), (60, 10.0, 0.05), (60, 9.0, 0.12), (430, 8.0, 0.13), (480, 6.0, 0.1)] {
        let other: Vec<At> = (from..1000).map(|x| (f64::from(x), 200.0 + side - turn * f64::from(x - 420))).collect();
        let hurt = clean.under(&one, |_| 0.4).under(&other, |_| 0.4);
        for x in [170.0, 260.0] {
            let found = super::followed(&mut Scan::new(hurt.size, &|window| hurt.mean(window)), (x, 199.0), asked(0.5)).unwrap().expect("the first");
            let far = found.path.iter().map(|p| p.0).fold(0.0, f64::max);
            println!("{from} {side} {turn} {x}: to {far:.0}");
            assert!(read(&found.path, &one).0 > 0.8 && far < 560.0, "{from}, {side} off, {turn}: to {far:.0}");
        }
    }
    // Twin: a line that goes on past as long a stretch is one.
    let on = clean.under(&(120..1000).map(|x| (f64::from(x), 200.0)).collect::<Vec<_>>(), |s| if (0.34..0.42).contains(&s) { 0.0 } else { 0.14 });
    assert!(click(&on, (260.0, 201.0)).expect("a line").path.iter().any(|p| p.0 > 900.0));
}

#[test]
fn a_tone_edge_and_a_soft_rim_are_no_line() {
    let clean = film(SIZE, 3);
    let lay = |light: &dyn Fn(f64) -> f64| {
        let mut on = clean.under(&line((380.0, 380.0), 35.0, 560), |_| 0.0);
        let (sin, cos) = 35.0f64.to_radians().sin_cos();
        for (i, v) in on.log.iter_mut().enumerate() {
            let (x, y) = ((i % SIZE.0) as f64 - 380.0, (i / SIZE.0) as f64 - 380.0);
            let less = light(y * cos - x * sin);
            v.iter_mut().for_each(|v| *v -= less);
        }
        on
    };
    let edge = |step: f64, soft: f64| move |d: f64| step / (1.0 + (-d / soft).exp());
    let rim = |sigma: f64| move |d: f64| 0.3 * (-d * d / 2.0 / (sigma * sigma)).exp();
    let straight = |on: &Film, at: At| super::followed(&mut Scan::new(SIZE, &|window| on.mean(window)), at, asked(0.5)).unwrap();
    for (step, soft) in [(0.3, 0.6), (1.0, 0.6), (1.0, 3.0), (3.0, 1.0), (0.12, 0.3)] {
        let on = lay(&edge(step, soft));
        assert!([(380.0, 381.0), (383.0, 379.0)].iter().all(|at| straight(&on, *at).is_none()), "an edge of {step} over {soft}");
    }
    assert!(straight(&lay(&rim(5.0)), (380.0, 381.0)).is_none());
    // Twin: as dark a line a scratch's width is one.
    assert!(straight(&lay(&rim(1.1)), (380.0, 381.0)).is_some());
}

#[test]
fn a_click_answers_with_the_line_it_lies_on_alone() {
    let (clean, path) = (film(SIZE, 29), line((330.0, 380.0), 0.0, 400));
    let hurt = clean.under(&path, |_| 0.14);
    let straight = |at: At| super::followed(&mut Scan::new(SIZE, &|window| hurt.mean(window)), at, asked(0.5)).unwrap().is_some();
    assert!([0.0, 4.0, -4.0, 6.0, -6.0].iter().all(|by| straight(beside(&path, *by))));
    // Twins: farther off it, and on its own run past where it ends.
    let last = path[path.len() - 1];
    assert!([12.0, -12.0].iter().all(|by| !straight(beside(&path, *by))));
    assert!([35.0, 45.0, 60.0].iter().all(|past| !straight((last.0 + past, last.1)) && !straight((path[0].0 - past, path[0].1))));
    assert!(click(&hurt, beside(&path, 20.0)).is_none() && click(&hurt, (last.0 + 90.0, last.1)).is_none());
}

#[test]
fn a_line_stops_at_a_holder_and_a_holders_edge_is_none() {
    let (clean, path) = (film(SIZE, 41), line((300.0, 380.0), 4.0, 700));
    let mut hurt = clean.under(&path, |_| 0.12);
    hurt.log.iter_mut().enumerate().filter(|(i, _)| i % SIZE.0 >= 560).for_each(|(_, v)| *v = [-4.2; 3]);
    let found = click(&hurt, path[250]).expect("a line");
    let last = found.path.iter().map(|p| p.0).fold(0.0, f64::max);
    assert!((530.0..575.0).contains(&last), "{last}");
    assert!([100.0, 300.0, 650.0].iter().all(|y| click(&hurt, (556.0, *y)).is_none()));
    // Twin: with no holder it runs on.
    let found = click(&clean.under(&path, |_| 0.12), path[250]).expect("a line");
    assert!(found.path.iter().any(|p| p.0 > 620.0));
}

#[test]
fn of_the_two_ways_the_one_that_holds_more_is_kept() {
    let clean = film(SIZE, 7);
    let bent = hair((160.0, 290.0), 0.5);
    let hurt = clean.under(&bent, |_| 0.4);
    let own = follow::followed(&mut Evidence::new(Scan::new(SIZE, &|window| hurt.mean(window))), bent[150], asked(0.5)).unwrap().expect("a hair");
    assert_eq!(click(&hurt, bent[150]).expect("a hair").path, own.path);
    // Twin: a line strong at the click and faint past it, which the other way leaves there.
    let path = line((380.0, 380.0), 8.0, 640);
    let hurt = clean.under(&path, |s| if s < 0.35 { 0.35 } else { 0.08 });
    let own = follow::followed(&mut Evidence::new(Scan::new(SIZE, &|window| hurt.mean(window))), path[100], asked(0.5)).unwrap().expect("its strong part");
    let found = click(&hurt, path[100]).expect("a line");
    assert!(read(&own.path, &path).0 < 0.6 && read(&found.path, &path).0 > 0.9 && found.strength >= own.strength);
}

#[test]
fn a_further_click_carries_a_faint_line_on_and_two_join_one_on_no_clean_film() {
    let (clean, path) = (film(SIZE, 9), line((380.0, 380.0), 17.0, 640));
    let hurt = clean.under(&path, |s| if s < 0.5 { 0.2 } else { 0.07 });
    let read_hurt = |window: [usize; 4]| hurt.mean(window);
    let mut e = Evidence::new(Scan::new(SIZE, &read_hurt));
    let whole = extended(&mut e, &path[..320], path[630]).unwrap().expect("carried on");
    assert!(read(&whole, &path[..631]).0 > 0.95 && read(&whole, &path).1 < 4.0, "{:?}", read(&whole, &path));
    assert!(joined(&mut e, path[330], path[630]).unwrap().is_some());
    // Twin: the same clicks on the film as it was.
    let read_clean = |window: [usize; 4]| clean.mean(window);
    let mut e = Evidence::new(Scan::new(SIZE, &read_clean));
    assert!(extended(&mut e, &path[..320], path[630]).unwrap().is_none() && joined(&mut e, path[330], path[630]).unwrap().is_none());
}

#[test]
fn about_a_speck_no_line_is_drawn_over_bare_film() {
    let mut taken_in = 0;
    for seed in 60..72 {
        let clean = film((400, 400), seed);
        let speck: Vec<At> = (0..14).map(|i| (195.0 + f64::from(i), 200.0 + 0.4 * f64::from(i))).collect();
        let hurt = clean.under(&speck, |_| 1.2);
        let read_hurt = |window: [usize; 4]| hurt.mean(window);
        let mut e = Evidence::new(Scan::new(hurt.size, &read_hurt));
        let (at, all) = ((201.0, 202.0), asked(1.0));
        let own = follow::followed(&mut e, at, all).unwrap();
        let found = followed(&mut e, at, all).unwrap();
        assert!(own.is_some() && found.as_ref().map(|f| &f.path) == own.as_ref().map(|f| &f.path), "{seed}");
        // Twin: some straight way through it holds more, over film alone.
        let straight = super::followed(&mut e.scan, at, all).unwrap();
        let (own, straight) = (own.unwrap(), straight.map_or(Vec::new(), |f| f.path));
        taken_in += usize::from(straight.len() > 40 + own.path.len() && held(&mut e.scan, &straight).unwrap() > held(&mut e.scan, &own.path).unwrap());
    }
    assert!(taken_in > 0);
}

#[test]
fn a_hair_clicked_beside_a_long_line_that_crosses_it_is_the_one_followed() {
    let size = (1100, 760);
    let bent = hair((400.0, 290.0), 0.5);
    let across = line(bent[156], 0.0, 1000);
    let hurt = film(size, 7).under(&across, |_| 0.14).under(&bent, |_| 0.3);
    let own = follow::followed(&mut Evidence::new(Scan::new(size, &|window| hurt.mean(window))), bent[150], asked(0.5)).unwrap().expect("a hair");
    assert!(read(&own.path, &bent).0 > 0.9, "the hair's own follower takes the hair");
    assert_eq!(click(&hurt, bent[150]).expect("a hair"), own);
    // Twin: clicked away from the hair, the line is.
    assert!(read(&click(&hurt, across[200]).expect("the line").path, &across).0 > 0.8);
}

#[test]
fn a_straight_way_that_is_not_kept_lends_no_strength() {
    let path = line((200.0, 200.0), 320.0, 160);
    let hurt = film((400, 400), 142).under(&path, |_| 0.03);
    let read_hurt = |window: [usize; 4]| hurt.mean(window);
    let mut e = Evidence::new(Scan::new(hurt.size, &read_hurt));
    let (at, all) = (path[112], asked(1.0));
    let own = follow::followed(&mut e, at, all).unwrap().expect("a faint path");
    let straight = super::followed(&mut e.scan, at, all).unwrap().expect("another");
    assert_eq!(followed(&mut e, at, all).unwrap(), Some(own.clone()));
    // Twin: the other is the stronger, and leaves the path kept.
    assert!(straight.strength > own.strength && beyond(&mut e.scan, &straight.path, &own.path).unwrap() > 0.0);
}
