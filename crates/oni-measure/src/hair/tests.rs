//! A hair followed from a click and between two on film with grain, each verdict with film that holds none as its twin.

use super::evidence::Evidence;
use super::follow::{Followed, asked, extended, followed, joined, met};
use super::scan::Scan;
use super::{At, curve, evidence, straight};
use oni_fixtures::hair::{Film, film, hair, off};

const SIZE: (usize, usize) = (420, 380);

fn click(on: &Film, at: At) -> Option<Followed> {
    followed(&mut Evidence::new(Scan::new(on.size, &|window| on.mean(window))), at, asked(0.5)).unwrap()
}

fn beside(p: At) -> At {
    (p.0 + 3.0, p.1 - 2.0)
}

/// The share of `path` a line `found` covers, and how far off it the found line runs, nineteen points in twenty.
fn read(found: &[At], path: &[At]) -> (f64, f64) {
    let covered = off(path, found).iter().filter(|d| **d < 3.0).count() as f64 / path.len() as f64;
    let mut strays = off(found, path);
    strays.sort_by(f64::total_cmp);
    (covered, strays[strays.len() * 19 / 20])
}

#[test]
fn a_click_follows_a_hair_along_its_curve_and_finds_none_on_film_that_holds_none() {
    let clean = film(SIZE, 7);
    let path = hair((60.0, 90.0), 0.5);
    for amount in [0.15, 0.26, 0.5] {
        let hurt = clean.under(&path, |_| amount);
        let found = click(&hurt, beside(path[150])).unwrap_or_else(|| panic!("{amount}: none"));
        let (covered, strays) = read(&found.path, &path);
        println!("{amount}: strength {:.1}, {covered:.2} covered, {strays:.2} px off", found.strength);
        assert!(covered > 0.93 && strays < 1.5, "{amount}: {covered:.2} covered, {strays:.2} off");
        assert!(found.path.windows(2).all(|w| (0.7..1.3).contains(&(w[1].0 - w[0].0).hypot(w[1].1 - w[0].1))), "a point a pixel");
        // Twins: the same click on the film as it was, and one well off the hair.
        assert!(click(&hurt, (path[150].0 - 40.0, path[150].1 + 60.0)).is_none(), "{amount}: off the hair");
    }
    assert!([path[150], (320.0, 90.0), (90.0, 300.0)].iter().all(|at| click(&clean, *at).is_none()));
}

#[test]
fn two_clicks_join_a_hair_too_faint_for_one_and_never_join_grain() {
    let (clean, path) = (film(SIZE, 7), hair((60.0, 90.0), 0.5));
    let between = |on: &Film, a: At, b: At| joined(&mut Evidence::new(Scan::new(on.size, &|window| on.mean(window))), a, b).unwrap();
    let hurt = clean.under(&path, |_| 0.12);
    let found = between(&hurt, beside(path[20]), beside(path[270])).expect("the two joined");
    let (covered, strays) = read(&found.path, &path[20..270]);
    assert!(covered > 0.95 && strays < 2.0, "{covered:.2} covered, {strays:.2} off");
    // Twin: the same two clicks on the film as it was.
    assert!(between(&clean, beside(path[20]), beside(path[270])).is_none());
}

#[test]
fn two_hairs_are_never_joined_over_the_grain_between_them() {
    let clean = film((700, 420), 9);
    let (one, other) = (hair((40.0, 60.0), 0.1), hair((380.0, 330.0), 0.0));
    let hurt = clean.under(&one, |_| 0.4).under(&other, |_| 0.4);
    let between = |a: At, b: At| joined(&mut Evidence::new(Scan::new(hurt.size, &|window| hurt.mean(window))), a, b).unwrap();
    assert!(between(one[299], other[150]).is_none() && between(one[100], other[150]).is_none());
    // Twin: two places of one hair are joined.
    assert!(between(one[100], one[280]).is_some() && between(other[20], other[150]).is_some());
}

#[test]
fn a_further_click_carries_a_hair_on_over_its_faint_end_and_not_over_grain() {
    let (clean, path) = (film(SIZE, 7), hair((60.0, 90.0), 0.5));
    // Strong for its first two thirds, then a fifth as dark.
    let hurt = clean.under(&path, |s| if s < 0.66 { 0.4 } else { 0.1 });
    let first = click(&hurt, beside(path[80])).expect("its strong part");
    let end = |p: &[At]| off(&path[280..281], p)[0];
    assert!(end(&first.path) > 10.0, "one click stops short: {}", end(&first.path));
    let light = |window: [usize; 4]| hurt.mean(window);
    let scan = || Evidence::new(Scan::new(hurt.size, &light));
    let whole = extended(&mut scan(), &first.path, path[285]).unwrap().expect("carried on");
    let (covered, strays) = read(&whole, &path);
    assert!(covered > 0.93 && strays < 2.0 && end(&whole) < 4.0, "{covered:.2} covered, {strays:.2} off");
    // A few pixels past an end, the line goes to the click.
    let near = extended(&mut scan(), &whole, path[299]).unwrap().expect("carried on");
    let (now, before) = (off(&path[299..], &near)[0], off(&path[299..], &whole)[0]);
    assert!(now < 6.0 && before > 12.0, "{now:.1} from {before:.1}");
    // Twin: a click as far from its end where no hair runs.
    let last = path[299];
    assert!(extended(&mut scan(), &first.path, (last.0 - 30.0, last.1 - 130.0)).unwrap().is_none());
}

#[test]
fn a_hair_is_followed_to_the_scans_edge() {
    let (clean, path) = (film(SIZE, 11), hair((-20.0, 120.0), 0.2));
    let found = click(&clean.under(&path, |_| 0.4), path[120]).expect("a hair");
    let first = found.path.iter().map(|p| p.0).fold(f64::MAX, f64::min);
    assert!((-1.0..7.0).contains(&first), "{first}");
    // Twin: one that ends within the film is not carried to the edge.
    let within: Vec<At> = path.iter().filter(|p| p.0 > 40.0).copied().collect();
    let found = click(&clean.under(&within, |_| 0.4), path[120]).expect("a hair");
    assert!(found.path.iter().all(|p| p.0 > 25.0));
}

#[test]
fn only_the_film_about_a_click_is_read_and_a_scan_unread_is_told() {
    let clean = film((1400, 900), 3);
    let read = std::cell::Cell::new(0);
    let counted = |window: [usize; 4]| {
        read.set(read.get() + window[2] * window[3]);
        clean.mean(window)
    };
    assert!(followed(&mut Evidence::new(Scan::new(clean.size, &counted)), (700.0, 450.0), asked(0.5)).unwrap().is_none());
    assert!(read.get() * 2 < 1400 * 900, "{} pixels read", read.get());
    let lost = |_: [usize; 4]| Err("unread".to_string());
    assert!(followed(&mut Evidence::new(Scan::new(clean.size, &lost)), (700.0, 450.0), asked(0.5)).is_err());
}

#[test]
fn a_path_kept_by_a_point_in_twelve_gives_its_curve_back() {
    let path = hair((60.0, 90.0), 0.5);
    let kept = curve::resampled(&path, 12.0);
    let back = curve::through(&kept);
    let worst = |p: &[At]| off(p, &path).into_iter().fold(0.0, f64::max);
    let lines = curve::resampled(&kept, 1.0);
    assert!(kept.len() < 28 && (back.len() as i32 - path.len() as i32).abs() <= 2);
    // Between two of its points a path is itself lines a pixel long, half of one off at the most.
    let square = |p: &[At]| path[20..280].iter().map(|a| p.windows(2).map(|w| away(*a, w[0], w[1])).fold(f64::MAX, f64::min)).fold(0.0, f64::max);
    assert!(square(&back) < 0.03 && worst(&back) < 0.6, "{}", square(&back));
    // Twin: joined by straight lines, the bends are cut.
    assert!(square(&lines) > 2.0 * square(&back), "{}", square(&lines));
}

fn away(p: At, a: At, b: At) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy).max(1e-12)).clamp(0.0, 1.0);
    (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy)
}

#[test]
fn a_dark_line_reads_in_its_own_direction_and_an_edge_does_not() {
    let size = (300, 300);
    let clean = film(size, 5);
    let line: Vec<At> = (0..300).map(|x| (f64::from(x), 150.0)).collect();
    let mut edge = film(size, 5);
    edge.log.iter_mut().enumerate().filter(|(i, _)| i / 300 >= 150).for_each(|(_, v)| v.iter_mut().for_each(|v| *v -= 0.6));
    let along = |on: &Film, way: usize| {
        let read = |window: [usize; 4]| on.mean(window);
        let mut e = Evidence::new(Scan::new(size, &read));
        (60..240).map(|x| f64::from(e.at(x, 150, way).unwrap())).sum::<f64>() / 180.0
    };
    let hurt = clean.under(&line, |_| 0.3);
    assert!(along(&hurt, 0) > 4.5 && along(&hurt, evidence::WAYS / 2) < 1.5, "{} {}", along(&hurt, 0), along(&hurt, 12));
    // Twins: the film alone holds none, and an edge, darker on one side, is no line.
    assert!(along(&clean, 0).abs() < 1.0 && along(&edge, 0) < 1.0, "{} {}", along(&clean, 0), along(&edge, 0));
}

/// A hair of 1100 pixels that winds over a film of 1300.
fn long() -> Vec<At> {
    let mut at = (60.0, 260.0);
    let way = |i: f64| 0.5 * (i / 70.0).sin() * (i / 200.0).cos();
    (0..1100).map(|i| way(f64::from(i))).map(|way: f64| { at = (at.0 + way.cos(), at.1 + way.sin()); at }).collect()
}

#[test]
fn a_long_hair_is_followed_to_both_ends_from_one_click() {
    let (clean, path) = (film((1300, 520), 7), long());
    for amount in [0.12, 0.4] {
        let found = click(&clean.under(&path, |_| amount), path[550]).expect("a hair");
        let ends = [&path[..1], &path[1099..]].map(|end| off(end, &found.path)[0]);
        assert!(read(&found.path, &path).0 > 0.95 && ends.iter().all(|end| *end < 20.0), "{amount}: {ends:?}");
        // Twin: the same line cut short does not cover it.
        assert!(read(&found.path[200..], &path).0 < 0.95);
    }
}

#[test]
fn a_hair_that_crosses_itself_is_carried_on_from_its_end() {
    let mut kept: Vec<At> = (0..=100).map(|i| (100.0 + f64::from(i), 200.0)).collect();
    kept.extend((1..=141).map(|a| f64::from(a) / 30.0).map(|t| (200.0 + 30.0 * t.sin(), 230.0 - 30.0 * t.cos())));
    let turned = kept.len();
    kept.extend((1..=28).map(|i| (170.0, 230.0 - f64::from(i))));
    assert!(met(&kept, (170.0, 200.0)) >= turned);
    // Twin: the point nearest of all lies on the stretch it crosses.
    let away = off(&kept, &[(170.0, 200.0)]);
    assert_eq!((0..kept.len()).min_by(|&a, &b| away[a].total_cmp(&away[b])), Some(70));
}

#[test]
fn two_clicks_too_far_apart_read_nothing_and_a_faint_hair_is_joined_over_most_of_that() {
    let (clean, path) = (film((1300, 520), 7), long());
    let hurt = clean.under(&path, |_| 0.12);
    let read = std::cell::Cell::new(false);
    let counted = |window: [usize; 4]| {
        read.set(true);
        hurt.mean(window)
    };
    let between = |a: At, b: At| joined(&mut Evidence::new(Scan::new(hurt.size, &counted)), a, b).unwrap();
    assert!(between(path[50], path[600]).is_none() && !read.get());
    // Twin: the same hair within reach is joined, and its film read.
    assert!(between(path[50], path[440]).is_some() && read.get());
}

#[test]
fn a_search_left_behind_over_film_already_read_stops() {
    let (clean, path) = (film((1300, 520), 7), long());
    let hurt = clean.under(&path, |_| 0.4);
    // Every page reads; only the question of whether the search is still wanted is answered no.
    let read = |window: [usize; 4]| if window[2] == 0 { Err("no longer asked".to_string()) } else { hurt.mean(window) };
    assert!(followed(&mut Evidence::new(Scan::new(hurt.size, &read)), path[20], asked(0.5)).is_err());
    assert!(straight::followed(&mut Scan::new(hurt.size, &read), path[20], asked(0.5)).is_err());
    // Twin: still wanted, the same search goes on to its hair.
    assert!(click(&hurt, path[20]).is_some());
}

#[test]
fn a_long_hair_is_followed_on_the_film_about_it_alone() {
    let (clean, path) = (film((1300, 1100), 7), long());
    let hurt = clean.under(&path, |_| 0.4);
    let lowest = std::cell::Cell::new(0);
    let read = |window: [usize; 4]| {
        lowest.set(lowest.get().max(window[1] + window[3]));
        hurt.mean(window)
    };
    let found = followed(&mut Evidence::new(Scan::new(hurt.size, &read)), path[20], asked(0.5)).unwrap().expect("a hair");
    assert!(off(&path[1099..], &found.path)[0] < 20.0);
    // The hair never passes row 328: a search that left it over the grain would read to the film's foot.
    println!("read to row {}", lowest.get());
    assert!(lowest.get() <= 768, "{}", lowest.get());
}

#[test]
fn a_short_mark_is_taken_whole_from_a_click_and_none_on_clean_film_nor_under_a_soft_shade() {
    let marked = |on: &Film, at: At| super::mark::found(&mut Scan::new(on.size, &|window| on.mean(window)), at, None).unwrap();
    let path = hair((200.0, 190.0), 0.5);
    for length in [6, 12, 22] {
        let clean = film(SIZE, 7);
        let found = marked(&clean.under(&path[..length], |_| 0.9), beside(path[length / 2])).unwrap_or_else(|| panic!("{length}: none"));
        assert!(found.strength >= asked(0.5) && off(&path[..length], &found.path).iter().all(|d| *d < 4.0), "{length}");
    }
    // A faint line followed there, its mark away from the click, is taken for its whole length; twin: with no mark on it, none.
    let (clean, line) = (film(SIZE, 7), Followed { path: path[..36].to_vec(), strength: 1.0 });
    let taken = |on: &Film| super::mark::found(&mut Scan::new(on.size, &|window| on.mean(window)), path[4], Some(&line)).unwrap();
    assert!(taken(&clean.under(&path[20..34], |_| 0.9)).is_some_and(|one| one.path == line.path && one.strength >= asked(0.5)));
    assert!(taken(&clean).is_none());
    // Twins: clicks over clean film, and on a shade 30 pixels wide, as a picture's own tone falls.
    let shade = |on: &Film| Film {
        size: SIZE,
        log: on.log.iter().enumerate().map(|(i, v)| v.map(|v| v - 0.8 * (-((i % SIZE.0) as f64 - 200.0).powi(2) / 450.0).exp())).collect(),
    };
    for seed in 7..11 {
        let clean = film(SIZE, seed);
        for at in (0..12).map(f64::from).map(|k| (40.0 + 28.0 * k, 60.0 + 23.0 * k)) {
            assert!(marked(&clean, at).is_none(), "{seed}: {at:?}");
        }
        assert!(marked(&shade(&clean), (200.0, 190.0)).is_none(), "{seed}");
    }
}

#[test]
fn a_mark_across_a_faint_line_away_from_the_click_is_not_taken() {
    let (clean, path) = (film(SIZE, 7), hair((200.0, 190.0), 0.5));
    let line = Followed { path: path[..36].to_vec(), strength: 1.0 };
    let (at, way) = (path[27], (path[28].0 - path[27].0, path[28].1 - path[27].1));
    let across: Vec<At> = (-9..=9).map(f64::from).map(|k| (at.0 - way.1 * k, at.1 + way.0 * k)).collect();
    let hurt = clean.under(&across, |_| 0.9);
    let taken = |click: At| super::mark::found(&mut Scan::new(hurt.size, &|window| hurt.mean(window)), click, Some(&line)).unwrap();
    assert!(taken(path[2]).is_none());
    // Twin: clicked itself, it is.
    assert!(taken(at).is_some());
}
