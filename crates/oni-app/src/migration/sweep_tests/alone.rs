//! A folder an index names, not a place the person keeps, is swept without what lies below it, at the first sweep and
//! at every one that takes it again.

use super::*;
use oni_library::Entry;
use oni_library::index::LibraryIndex;

/// Two photos in a folder of `root` the library's index names, and two in a folder below it; the folder and their sidecars.
fn named(place: &Place, root: &Path) -> (String, Vec<PathBuf>, Vec<PathBuf>) {
    let files = library(root, 1, 2);
    let folder = files[0].parent().unwrap();
    let below = library(&folder.join("Backup"), 1, 2);
    let photo = oni_library::paths::canonical(&folder.join("DSC_0000.NEF"));
    LibraryIndex::open(&LibraryIndex::default_path(&place.caches)).unwrap().upsert(&Entry::new(&photo, oni_settings::Date::now(), "x")).unwrap();
    (oni_library::paths::canonical(folder), files, below)
}

/// The places the ledger owes as trees, and those it owes alone.
fn owed(place: &Place) -> (Vec<String>, Vec<String>) {
    let ledger = ledger::read(&place.support).unwrap();
    assert_eq!(ledger.sidecars, oni_settings::document::VERSION, "the sweep ended");
    (ledger.pending, ledger.alone)
}

#[test]
fn a_folder_alone_on_a_disk_away_stays_alone_once_it_answers() {
    let scratch = Scratch::new("alone-away");
    let place = scratch.place();
    let (disk, away) = (scratch.0.join("Volumes/T7"), scratch.0.join("T7 away"));
    let (folder, files, below) = named(&place, &disk);
    std::fs::rename(&disk, &away).unwrap();
    swept(&place);
    assert_eq!(owed(&place), (vec![], vec![folder.clone()]));
    std::fs::rename(&away, &disk).unwrap();
    assert_eq!((swept(&place), current(&files), current(&below)), (2, 2, 0));
    assert!(sweep::start(place.clone()).is_none(), "it owes nothing more");
    // Twin: the same folder owed as a tree takes what lies below it.
    ledger::update(&place.support, |l| l.pending = vec![folder]).unwrap();
    assert_eq!((swept(&place), current(&below)), (2, 2));
}

#[test]
fn a_folder_alone_whose_sweep_panics_stays_alone_at_the_next_launch() {
    use std::sync::{Arc, atomic::AtomicBool};
    let _installed = crate::migration::facts::INSTALLED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    for refused in [false, true] {
        let scratch = Scratch::new("alone-panicked");
        let place = scratch.place();
        let (folder, files, below) = named(&place, &scratch.0.join("Desktop"));
        migrate::install(Some(Arc::new(|p: &Path, _: Option<bool>, _: &mut dyn FnMut(&migrate::Facts)| {
            assert!(!p.to_string_lossy().contains("oni-app-sweep-alone-panicked-"), "the volume's sweep fails");
        })));
        // Refused its thread, the volume is swept, and panics, where it was asked.
        let refusing = refused.then(|| oni_settings::threads::refuse(|name| name == "migration volume"));
        sweep::swept(&place, &ledger::read(&place.support).unwrap(), &Arc::default(), &Arc::new(AtomicBool::new(true)));
        drop(refusing);
        migrate::install(None);
        assert_eq!((current(&files), owed(&place)), (0, (vec![], vec![folder])));
        assert_eq!((swept(&place), current(&files), current(&below)), (2, 2, 0));
        // Twin: brought, it is owed no more.
        assert_eq!(owed(&place), (vec![], vec![]));
    }
}

#[test]
fn an_older_build_reads_this_ledger_as_its_own_and_drops_the_folders_alone() {
    use oni_library::state::{self, Read};
    /// The ledger's version of the builds before `alone`.
    const BEFORE: i64 = 3;
    let scratch = Scratch::new("alone-ledger");
    let support = scratch.0.join("Support");
    let path = ledger::path(&support);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, format!(r#"{{"version": {BEFORE}, "support": 2, "sidecars": 95, "pending": ["/Volumes/T7"], "left": {{}}, "told": 95}}"#)).unwrap();
    let older = ledger::read(&support).unwrap();
    assert_eq!((older.pending, older.alone, older.sidecars), (vec!["/Volumes/T7".to_string()], vec![], 95));
    ledger::update(&support, |l| l.alone = vec!["/Users/me/Desktop".into()]).unwrap();
    let Read::Current(as_before) = state::read::<serde_json::Value>(&path, BEFORE) else { panic!("an older build does its own steps on it") };
    assert_eq!((as_before["pending"].clone(), as_before["support"].clone()), (serde_json::json!(["/Volumes/T7"]), 2.into()));
    assert_eq!(ledger::read(&support).unwrap().alone, ["/Users/me/Desktop"]);
    // Twin: a ledger of a later version is newer to it, which holds back its import, its presets and its sweeps.
    std::fs::write(&path, serde_json::json!({ "version": BEFORE + 1 }).to_string()).unwrap();
    assert!(matches!(state::read::<serde_json::Value>(&path, BEFORE), Read::Newer(..)));
}

#[test]
fn a_sweep_that_panics_runs_no_more() {
    let ran = |work: fn()| {
        let sweep = sweep::around(work);
        let started = std::time::Instant::now();
        while sweep.running() && started.elapsed() < std::time::Duration::from_millis(1500) {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        sweep.running()
    };
    assert!(!ran(|| panic!("the sweep fails")));
    // Twin: one at work reads as running.
    assert!(ran(|| std::thread::sleep(std::time::Duration::from_secs(3))));
}
