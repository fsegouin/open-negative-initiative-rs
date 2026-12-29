use super::*;

/// A frame edited while its disk is away keeps its edits, nothing written beside an original out of sight, and writes
/// them once it is back.
#[test]
fn edits_a_refused_write_left_are_written_once_the_original_is_back() {
    let dir = std::env::temp_dir().join(format!("oni-core-store-unwritten-{}", std::process::id()));
    let (folder, away) = (dir.join("Roll"), dir.join("Roll away"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&folder).unwrap();
    let photo = folder.join("P1.RW2").to_string_lossy().into_owned();
    std::fs::write(&photo, b"raw").unwrap();
    let filed = || sidecar::read(Path::new(&photo), true).map(|l| Knob::Vignette.get(&l.settings)).ok();
    let mut store = EditorStore::new(Archive::new(vec![photo.clone()], |_: &Path| true));
    store.open(&photo).unwrap();
    std::fs::rename(&folder, &away).unwrap();
    store.apply_at(Command::Set { knob: Knob::Vignette, value: 0.5 }, 0.0);
    assert!(store.flush().is_some(), "the write is refused while the disk is away");
    // Twin: the folder put back where the original was not, it stays out of sight and takes nothing.
    std::fs::create_dir_all(&folder).unwrap();
    assert!(store.flush().is_some() && !sidecar::url_for(Path::new(&photo)).exists(), "nothing beside an original out of sight");
    std::fs::remove_dir_all(&folder).unwrap();
    std::fs::rename(&away, &folder).unwrap();
    assert_eq!(store.flush(), None);
    assert_eq!(filed(), Some(0.5), "back, the edit is written");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Edits kept while their card is away never land on another card of the same name: a retry over the other photo at
/// their path leaves its sidecar as it is, the edits kept and said as another file's, and that photo opens on its own
/// settings; the same card back takes them.
#[test]
fn edits_kept_for_a_card_away_never_land_on_another_card_of_the_same_name() {
    use super::super::opening::{ANOTHER, UNSEEN};
    let dir = std::env::temp_dir().join(format!("oni-core-store-another-card-{}", std::process::id()));
    let (card, away) = (dir.join("LUMIX"), dir.join("LUMIX away"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&card).unwrap();
    let a = card.join("P1.RW2").to_string_lossy().into_owned();
    let other = dir.join("P2.RW2").to_string_lossy().into_owned();
    std::fs::write(&a, b"card one's photo").unwrap();
    std::fs::write(&other, b"raw").unwrap();
    let vignette = |p: &str| sidecar::read(Path::new(p), true).map(|l| Knob::Vignette.get(&l.settings)).ok();
    let kept = |store: &EditorStore| store.unsaved().into_iter().map(|u| (u.message, Knob::Vignette.get(&u.settings))).collect::<Vec<_>>();
    let mut store = EditorStore::new(Archive::new(vec![a.clone(), other.clone()], |_: &Path| true));
    let writer = oni_settings::sidecar::writer::Writer::new(|_| None, || {});
    store.attach_writer(writer.clone());
    store.open(&a).unwrap();
    store.apply_at(Command::Set { knob: Knob::Vignette, value: 0.5 }, 0.0);
    std::fs::rename(&card, &away).unwrap();
    store.open(&other).unwrap();
    writer.settle(&[Path::new(&a)]);
    assert_eq!(kept(&store), [(tr(UNSEEN).to_string(), 0.5)], "kept while the card is away");
    // Another card of the same name, its own P1.RW2 beside its own sidecar.
    std::fs::create_dir_all(&card).unwrap();
    std::fs::write(&a, b"card two's photo, another").unwrap();
    let theirs = Knob::Vignette.set(&PipelineSettings::rest(ConversionMode::Negative, true), 0.2);
    sidecar::write(&theirs, Path::new(&a), WriteOptions::default()).unwrap();
    store.retry_unsaved(None);
    writer.settle(&[Path::new(&a)]);
    assert_eq!(vignette(&a), Some(0.2), "the other card's sidecar stands");
    assert_eq!(kept(&store), [(tr(ANOTHER).to_string(), 0.5)], "the edits stay kept, said as another file's");
    store.open(&a).unwrap();
    assert_eq!(Knob::Vignette.get(store.settings()), 0.2, "the other card's photo opens on its own settings");
    store.open(&other).unwrap();
    writer.settle(&[Path::new(&a)]);
    assert_eq!((vignette(&a), kept(&store).len()), (Some(0.2), 1));
    // Twin: the same card back, the retry lays the kept edits.
    std::fs::remove_dir_all(&card).unwrap();
    std::fs::rename(&away, &card).unwrap();
    store.retry_unsaved(None);
    writer.settle(&[Path::new(&a)]);
    assert!(store.unsaved().is_empty());
    assert_eq!(vignette(&a), Some(0.5));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A photo left whose write panics is told as any refused one: counted, named among the unsaved with its edits, its words
/// in every language, and a retry lays them.
#[test]
fn a_photo_whose_write_panics_is_told_and_a_retry_lays_it() {
    use oni_settings::sidecar::writer::{Disk, Snapshot, Writer, land};
    use std::sync::atomic::{AtomicBool, Ordering};
    let (dir, paths) = super::written_off::photos("panicked", &["A.tif", "B.tif"]);
    let (a, b) = (&paths[0], &paths[1]);
    let panicked = AtomicBool::new(false);
    let disk: std::sync::Arc<Disk> = std::sync::Arc::new(move |s: &Snapshot| {
        assert!(panicked.swap(true, Ordering::Relaxed), "a disk call fails");
        land(s)
    });
    let writer = Writer::on(disk, |_| None, || {});
    let mut store = EditorStore::new(Archive::new(paths.clone(), |_: &Path| false));
    store.attach_writer(writer.clone());
    store.open(a).unwrap();
    store.apply_at(Command::Set { knob: Knob::Vignette, value: 0.5 }, 0.0);
    store.open(b).unwrap();
    writer.settle(&[Path::new(a)]);
    assert_eq!(store.take_heard().stranded, 1);
    let unsaved = store.unsaved();
    assert_eq!(unsaved.iter().map(|u| (&u.path, Knob::Vignette.get(&u.settings))).collect::<Vec<_>>(), [(a, 0.5)]);
    for language in [oni_i18n::Language::French, oni_i18n::Language::Spanish] {
        assert!(oni_i18n::translated(language, &unsaved[0].message, None).is_some(), "{language:?} lacks its words");
    }
    assert!(!super::written_off::on_disk(a));
    store.retry_unsaved(None);
    writer.settle(&[Path::new(a)]);
    assert_eq!(Knob::Vignette.get(&super::written_off::filed(a)), 0.5);
    // Twin: laid, it is told no more.
    assert!(store.unsaved().is_empty() && store.take_heard().stranded == 0);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A panic's refusal, kept in English by the writer, reads in the person's language; the host's own words pass.
#[test]
fn a_write_that_panicked_is_refused_in_the_reader_s_language() {
    use super::super::posting::worded;
    use oni_i18n::Language;
    let unwritten = "The file could not be written.";
    assert_eq!(worded(Language::French, unwritten), "Le fichier n’a pas pu être écrit.");
    assert_eq!(worded(Language::Spanish, unwritten), "No se pudo escribir el archivo.");
    // Twin: words no catalogue holds come through as they were laid.
    assert_eq!(worded(Language::French, "Le disque est parti."), "Le disque est parti.");
}

/// The open frame's edits refused by its disk, said in the reader's words whether the store writes them itself or posts
/// its versions.
#[cfg(unix)]
#[test]
fn a_refused_settings_file_is_told_in_words_of_oni_s() {
    use std::os::unix::fs::PermissionsExt;
    let (mut store, dir) = fresh("refused-words");
    let locked = |mode: u32| std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(mode)).unwrap();
    store.apply_at(Command::Set { knob: Knob::Vignette, value: 0.5 }, 0.0);
    locked(0o555);
    let told = store.flush();
    let raw = sidecar::flush(store.settings(), store.path().map(Path::new), None, true);
    locked(0o755);
    assert_eq!(told.as_deref(), Some("Not saved: it cannot be written to."));
    // Twin: the settings crate alone gives the system's own words.
    assert!(raw.is_some_and(|raw| raw.contains("os error")));
    let _ = std::fs::remove_dir_all(&dir);
}
