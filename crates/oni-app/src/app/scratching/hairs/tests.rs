use super::*;
use oni_fixtures::hair::{Film, film, hair};
use oni_settings::ConversionMode;

const SIZE: (usize, usize) = (420, 380);

fn sought(on: &Film, click: At, line: Option<Vec<At>>, before: Option<At>) -> Answer {
    answered(on.size, &Asked { click, line, before, shown: follow::asked(0.5) }, &|window| on.mean(window)).unwrap()
}

fn path_of(answer: Answer) -> Vec<At> {
    let Answer::Line { path, .. } = answer else { panic!("no line: {answer:?}") };
    path
}

fn off(path: &[At], at: At) -> f64 {
    path.iter().map(|p| (p.0 - at.0).hypot(p.1 - at.1)).fold(f64::MAX, f64::min)
}

#[test]
fn a_click_follows_a_hair_a_further_one_carries_it_on_and_one_apart_leaves_it() {
    let clean = film(SIZE, 7);
    let path = hair((60.0, 90.0), 0.5);
    let hurt = clean.under(&path, |s| if s < 0.66 { 0.4 } else { 0.1 });
    let first = path_of(sought(&hurt, path[80], None, None));
    assert!(off(&first, path[285]) > 10.0, "short of its faint end");
    let answer = sought(&hurt, path[285], Some(first.clone()), None);
    assert!(matches!(answer, Answer::Line { carried: true, .. }), "it is the one standing");
    let whole = path_of(answer);
    assert!(off(&whole, path[285]) < 4.0 && off(&whole, path[10]) < 4.0, "both its ends");
    // On the line itself, the hair is followed anew from there.
    let anew = sought(&hurt, path[100], Some(whole.clone()), None);
    assert!(matches!(anew, Answer::Line { carried: true, .. }), "it is still the one standing");
    assert!(off(&path_of(anew), path[285]) > 10.0);
    // Twins: where no hair runs, the line standing is kept, and with none there is nothing.
    let nowhere = (path[299].0 - 30.0, path[299].1 - 130.0);
    assert_eq!(sought(&hurt, nowhere, Some(whole), None), Answer::Apart);
    assert_eq!(sought(&clean, nowhere, None, None), Answer::Nothing);
}

#[test]
fn a_faint_straight_line_takes_one_click_and_a_further_one_past_a_stretch_that_does_not_show() {
    let clean = film((900, 420), 9);
    let path: Vec<At> = (0..700).map(f64::from).map(|x| (100.0 + x, 180.0 + 0.1 * x)).collect();
    let faint = clean.under(&path, |_| 0.09);
    let answer = sought(&faint, (path[300].0, path[300].1 + 4.0), None, None);
    assert!(matches!(answer, Answer::Line { strength, carried: false, .. } if strength >= follow::asked(0.5)), "at rest: {answer:?}");
    let whole = path_of(answer);
    assert!(off(&whole, path[5]) < 6.0 && off(&whole, path[695]) < 6.0, "both its ends");
    // Shown at its start, then too faint for one click: a further one carries it on.
    let hurt = clean.under(&path, |s| if s < 0.55 { 0.12 } else { 0.05 });
    let first = path_of(sought(&hurt, path[150], None, None));
    let answer = sought(&hurt, path[695], Some(path[..390].to_vec()), None);
    assert!(off(&first, path[20]) < 6.0 && matches!(answer, Answer::Line { carried: true, .. }), "{answer:?}");
    assert!(off(&path_of(answer), path[540]) < 5.0);
    // Twin: the same clicks where no line runs.
    assert_eq!(sought(&clean, path[300], None, None), Answer::Nothing);
    assert_eq!(sought(&clean, path[695], Some(path[..390].to_vec()), None), Answer::Apart);
}

#[test]
fn a_click_on_another_hair_follows_that_one() {
    let clean = film((700, 420), 9);
    let (one, other) = (hair((40.0, 60.0), 0.1), hair((380.0, 330.0), 0.0));
    let hurt = clean.under(&one, |_| 0.4).under(&other, |_| 0.4);
    let first = path_of(sought(&hurt, one[150], None, None));
    let answer = sought(&hurt, other[150], Some(first.clone()), None);
    assert!(matches!(answer, Answer::Line { carried: false, .. }), "it is not the first one");
    let second = path_of(answer);
    assert!(off(&second, other[150]) < 3.0 && off(&second, one[40]) > 30.0);
    // Twin: the first line is the first hair's.
    assert!(off(&first, one[40]) < 3.0);
}

#[test]
fn two_clicks_that_each_find_none_join_a_hair_between_them() {
    let clean = film(SIZE, 7);
    let path = hair((60.0, 90.0), 0.5);
    let hurt = clean.under(&path, |_| 0.1);
    // More than the faint hair adds up to from one click.
    let least = 40.0;
    let strict = |on: &Film, click, before| answered(on.size, &Asked { click, line: None, before, shown: least }, &|window| on.mean(window)).unwrap();
    let alone = strict(&hurt, path[270], None);
    assert!(!matches!(alone, Answer::Line { strength, .. } if strength >= least), "{alone:?}");
    let Answer::Line { path: joined, strength, .. } = strict(&hurt, path[270], Some(path[20])) else { panic!("not joined") };
    assert!(strength == f64::INFINITY && off(&joined, path[150]) < 4.0 && off(&joined, path[20]) < 9.0);
    // Twin: the same two clicks on the film with no hair.
    assert_eq!(strict(&clean, path[270], Some(path[20])), Answer::Nothing);
    // A click on the line two clicks joined leaves it standing.
    let on = Asked { click: path[150], line: Some(joined.clone()), before: None, shown: least };
    assert_eq!(answered(hurt.size, &on, &|window| hurt.mean(window)).unwrap(), Answer::Line { path: joined, strength: f64::INFINITY, carried: true });
}

#[test]
fn a_click_that_finds_nothing_reads_each_place_of_the_film_once() {
    let clean = film((900, 420), 9);
    let path = hair((40.0, 60.0), 0.1);
    let hurt = clean.under(&path, |_| 0.4);
    let seen = std::cell::RefCell::new(vec![0; 900 * 420]);
    let read = |window: [usize; 4]| {
        let [x, y, w, h] = window;
        (y..y + h).for_each(|r| seen.borrow_mut()[r * 900 + x..][..w].iter_mut().for_each(|n| *n += 1));
        hurt.mean(window)
    };
    // Off the line standing, off a click before and on no hair: the three searches run.
    let (click, before) = ((600.0, 330.0), (420.0, 330.0));
    let asked = Asked { click, line: Some(path), before: Some(before), shown: follow::asked(0.5) };
    assert_eq!(answered((900, 420), &asked, &read).unwrap(), Answer::Apart);
    assert_eq!(seen.borrow().iter().max(), Some(&1));
    // Twin: a search of its own reads there again.
    follow::followed(&mut Evidence::new(Scan::new((900, 420), &read)), click, 1.0).unwrap();
    assert_eq!(seen.borrow().iter().max(), Some(&2));
}

#[test]
fn a_search_left_behind_reads_no_further() {
    let clean = film(SIZE, 7);
    let path = hair((60.0, 90.0), 0.5);
    let hurt = clean.under(&path, |_| 0.4);
    let lets_go: [fn(&mut Scratching); 2] = [Scratching::let_go, Scratching::leave];
    // Twin: one still waited on reads on to its line.
    for go in lets_go.map(Some).into_iter().chain([None]) {
        let held = Arc::new(());
        let wanted = Arc::downgrade(&held);
        let t = std::cell::RefCell::new(Scratching { hair: true, seeking: Some(held), ..Default::default() });
        let reads = std::cell::Cell::new(0);
        let read = |window: [usize; 4]| {
            still(&wanted)?;
            reads.set(reads.get() + 1);
            go.iter().for_each(|go| go(&mut t.borrow_mut()));
            hurt.mean(window)
        };
        let found = answered(SIZE, &Asked { click: path[150], line: None, before: None, shown: 1.0 }, &read);
        assert_eq!((found.is_err(), reads.get() == 1), (go.is_some(), go.is_some()));
    }
}

#[test]
fn a_line_that_gives_nothing_back_is_told_for_what_it_is() {
    let shown = follow::asked(0.5);
    let (faint, strong) = (shown / 2.0, shown * 2.0);
    for unfit in [Unfit::Short, Unfit::Wide] {
        assert_eq!(landed(faint, None, shown, Err(unfit)), (Said::Nothing, None), "nothing the slider shows");
    }
    assert_eq!(landed(strong, None, shown, Err(Unfit::Short)), (Said::Short, None));
    assert_eq!(landed(strong, None, shown, Err(Unfit::Wide)), (Said::Blocked, None));
    let t = Scratching { hair: true, said: Said::Short, ..Default::default() };
    assert!(t.words().contains("too short") && !t.words().contains("dense"));
    // Twin: a faint line that can be repaired is kept, for the slider to show.
    let one = Scratch::hair(Vec::new());
    assert_eq!(landed(faint, None, shown, Ok((one.clone(), Blocked::None))), (Said::Found, Some((one, faint, Blocked::None))));
}

#[test]
fn a_line_standing_outlives_a_click_that_gives_nothing_back() {
    let one = Scratch::hair(Vec::new());
    let standing = || Scratching { hair: true, followed: Some((one.clone(), f64::INFINITY)), sensitivity: 0.5, ..Default::default() };
    // Carried on, or another hair: each told of the one the click lies on.
    for (carried, said) in [(true, Said::Stopped), (false, Said::Other)] {
        for unfit in [Unfit::Short, Unfit::Wide] {
            let mut t = standing();
            t.land(0, Ok(landed(f64::INFINITY, Some(carried), 8.0, Err(unfit))));
            assert_eq!((t.found(), t.said), (Some(&one), said));
            assert!(t.words().contains("De-dust") && t.words().contains("this hair") == carried, "{}", t.words());
        }
    }
    // Twin: a click that finds nothing lets it go.
    let mut t = standing();
    t.land(0, Ok((Said::Nothing, None)));
    assert_eq!(t.found(), None);
}

#[test]
fn a_search_answers_the_click_it_was_asked_for_and_no_later_one() {
    let one = Scratch::hair(Vec::new());
    let found = || Ok((Said::Found, Some((one.clone(), f64::INFINITY, Blocked::None))));
    let mut t = Scratching { hair: true, ask: 4, said: Said::Reading, ..Default::default() };
    for stale in [found(), Err("no longer asked".into())] {
        t.land(3, stale);
        assert_eq!((t.found(), t.said), (None, Said::Reading), "the later click is still looked for");
    }
    // Twin: its own answer lands.
    t.land(4, found());
    assert_eq!((t.found(), t.said), (Some(&one), Said::Found));
}

#[test]
fn hair_asks_for_no_film_base_and_says_what_to_do() {
    for mode in [ConversionMode::Negative, ConversionMode::Positive, ConversionMode::Monochrome] {
        let s = PipelineSettings::rest(mode, true);
        assert_eq!(refusal(&s, true), None, "{mode:?}");
        // Twin: a scratch there has nothing to be measured against.
        assert!(refusal(&s, false).is_some(), "{mode:?}");
    }
    assert!(refusal(&PipelineSettings::rest(ConversionMode::Digital, true), true).is_some());
    // The part a repair left is told while that repair stands, and no longer once it is undone.
    let one = Scratch::hair(Vec::new());
    let mut t = Scratching { hair: true, left: Some(one.id), ..Default::default() };
    let bare = PipelineSettings::rest(ConversionMode::Negative, true);
    assert!(t.left_on(&PipelineSettings { scratches: vec![one], ..bare.clone() }) && !t.left_on(&bare) && left().contains("De-dust"));
    t.said = Said::Blocked;
    assert!(t.words().contains("De-dust"));
    t.leave();
    assert!(t.hair && t.words() == "Click a hair or a fine line on the photo.", "the side of the tool stays: {}", t.words());
    // Twin: the other side speaks of scratches.
    t.hair = false;
    assert!(t.words().contains("scratch"));
}

#[test]
fn repairs_are_named_by_their_kind_and_their_place_among_it() {
    let (hair, scratch) = (Scratch::hair(Vec::new()), Scratch::new(Vec::new(), [0.4; 3]));
    let list = [scratch.clone(), hair.clone(), hair, scratch];
    let names: Vec<String> = (0..4).map(|i| named(&list[..=i])).collect();
    assert_eq!(names, ["Scratch 1", "Hair 1", "Hair 2", "Scratch 2"]);
    // A hair keeps no base; a scratch is measured against the film's.
    let s = PipelineSettings { clear_film: Some([0.3; 3]), ..PipelineSettings::rest(ConversionMode::Monochrome, false) };
    let kept = |one: &Scratch| keeping(&s, one.clone()).unwrap().scratches[0].clone();
    assert_eq!((kept(&list[1]).base, kept(&list[1]).reading), ([0.0; 3], None));
    assert_eq!((kept(&list[0]).base, kept(&list[0]).reading), ([0.3; 3], Some(s.film_reading())));
}

#[test]
fn a_click_on_the_line_standing_keeps_it_where_it_is_too_faint_to_be_followed_anew() {
    let clean = film(SIZE, 7);
    let path = hair((60.0, 90.0), 0.5);
    let hurt = clean.under(&path, |_| 0.1);
    let standing = path[20..270].to_vec();
    // More than any line adds up to from one click.
    let ask = |click: At| answered(SIZE, &Asked { click, line: Some(standing.clone()), before: None, shown: f64::MAX }, &|window| hurt.mean(window)).unwrap();
    assert_eq!(ask(standing[120]), Answer::Line { path: standing.clone(), strength: f64::INFINITY, carried: true });
    // Twin: a click off it, where no hair runs, is told so.
    assert_eq!(ask((path[299].0 - 30.0, path[299].1 - 130.0)), Answer::Apart);
}

#[test]
fn what_is_said_of_the_line_standing_goes_once_the_slider_hides_it() {
    let light = f64::midpoint(follow::asked(0.5), follow::asked(0.8));
    for said in [Said::Apart, Said::Stopped, Said::Other] {
        let mut t = Scratching { hair: true, said, followed: Some((Scratch::hair(Vec::new()), light)), sensitivity: 0.8, ..Default::default() };
        // Twin: shown, the line is spoken of.
        assert!(t.found().is_some() && !t.words().starts_with("No hair"));
        t.sensitivity = 0.5;
        assert!(t.found().is_none() && t.words().starts_with("No hair"), "{}", t.words());
    }
}
