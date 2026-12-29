use super::*;

#[test]
fn a_tile_shows_the_frame_at_rest_on_the_rolls_film_and_flat_field() {
    let mut base = PipelineSettings::rest(ConversionMode::Negative, true);
    base.levels.red.black = 0.3;
    let flat = FlatField { mask: oni_settings::frame::FlatFieldMask::ValoiEasy35V1, ..FlatField::default() };
    let s = rendered(&base, &Look { film: ConversionMode::Positive, flat: Some(flat.clone()) });
    assert_eq!((s.mode, s.flat_field.clone()), (ConversionMode::Positive, flat));
    // Twin: no flat-field on the look leaves the frame's own.
    let own = rendered(&base, &Look { film: ConversionMode::Negative, flat: None });
    assert_eq!(own.flat_field, base.flat_field);
}

#[test]
fn the_card_comes_first_and_a_new_look_waits_for_the_grids_pause() {
    let mut q = Queue::default();
    let s = PipelineSettings::rest(ConversionMode::Negative, true);
    let source = Arc::new(Source { linear: Linear { width: 1, height: 1, pixels: vec![[0.5; 4]] }, full_width: 1.0 });
    q.settings.insert("a".into(), s.clone());
    q.sources.insert("a".into(), source);
    q.look = Some(Look { film: ConversionMode::Negative, flat: None });
    q.shown = Some("a".into());
    q.card_now = true;
    q.decode.push_back("b".into());
    let now = Instant::now();
    assert!(matches!(q.next(now), Ok(Work::Card(p, ..)) if p == "a"));
    assert!(matches!(q.next(now), Ok(Work::Decode(p)) if p == "b"));
    q.retile_at = Some(now + GRID_PAUSE);
    // Twin: before the pause no tile is rendered again; after it, every source is.
    assert!(matches!(q.next(now), Err(Some(_))));
    assert!(matches!(q.next(now + GRID_PAUSE), Ok(Work::Tile(p, ..)) if p == "a"));
}

#[test]
fn a_preview_that_panics_leaves_the_next_ones_made() {
    let (tx, landed) = std::sync::mpsc::channel();
    // The first picture's hand-over fails, as its drawing would, on the same thread.
    let previews = Previews::start(move |session, _| {
        tx.send(session).unwrap();
        assert_ne!(session, 1, "the first preview fails");
    });
    let shown = |session| {
        let source = Arc::new(Source { linear: Linear { width: 8, height: 8, pixels: vec![[0.5; 4]; 64] }, full_width: 8.0 });
        previews.with(|q| {
            *q = Queue { session, shown: Some("a".into()), card_now: true, look: Some(Look { film: ConversionMode::Negative, flat: None }), ..Queue::default() };
            q.settings.insert("a".into(), PipelineSettings::rest(ConversionMode::Negative, true));
            q.sources.insert("a".into(), source);
        });
        landed.recv_timeout(Duration::from_secs(60))
    };
    if render::graph().is_none() {
        return eprintln!("no adapter: a preview's panic is not exercised");
    }
    assert_eq!((shown(1), shown(2)), (Ok(1), Ok(2)));
    // Twin: a thread handing them over bare ends on the first.
    assert!(std::thread::spawn(|| (1..=2).for_each(|session| assert_ne!(session, 1))).join().is_err());
}
