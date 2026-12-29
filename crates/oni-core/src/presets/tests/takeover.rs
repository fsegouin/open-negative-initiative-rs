//! The single-file list of earlier versions taken over: once, whole in its archive, never twice.

use super::*;

#[test]
fn the_single_file_list_is_taken_over_once_then_archived() {
    let support = folder("migrate");
    std::fs::create_dir_all(&support).unwrap();
    let mut element: Value = serde_json::from_str(&oni_settings::document::encode_settings(&PipelineSettings::default()).unwrap()).unwrap();
    element["name"] = "Old one".into();
    element["groups"] = serde_json::json!(["detail"]);
    std::fs::write(legacy_file(&support), serde_json::to_vec(&serde_json::json!([element, {"nothing": 1}])).unwrap()).unwrap();
    let shelf = load_shelf(&support);
    assert_eq!(shelf.len(), 1);
    assert_eq!(shelf[0].parameters, BTreeSet::from(["chroma".to_string(), "sharpen".to_string()]));
    assert!(!legacy_file(&support).exists() && support.join("presets.json.migrated").exists());
    // Twin: a second load finds no list and keeps the one file.
    assert_eq!(load_shelf(&support).len(), 1);
    assert_eq!(files(&directory(&support)).len(), 1);
    let _ = std::fs::remove_dir_all(&support);
}

fn named(name: &str) -> Preset {
    Preset::new(name, BTreeSet::from(["sharpen".to_string()]), Tint::Moss, PipelineSettings::default())
}

#[test]
fn a_failed_takeover_keeps_the_list() {
    let support = folder("takeover");
    std::fs::create_dir_all(&support).unwrap();
    std::fs::write(directory(&support), b"a file where the folder goes").unwrap();
    let element: Value = serde_json::from_str(&encode(&sample()).unwrap()).unwrap();
    std::fs::write(legacy_file(&support), serde_json::to_vec(&serde_json::json!([element])).unwrap()).unwrap();
    assert!(load_shelf(&support).is_empty());
    assert!(listed(&legacy_file(&support)) == [element.clone()] && listed(&support.join("presets.json.migrated")) == [element.clone()]);
    // Twin: with the folder writable the preset comes in and the list goes, its archive kept.
    std::fs::remove_file(directory(&support)).unwrap();
    assert_eq!(load_shelf(&support).len(), 1);
    assert!(!legacy_file(&support).exists() && listed(&support.join("presets.json.migrated")) == [element]);
    let _ = std::fs::remove_dir_all(&support);
}

#[test]
fn a_takeover_rerun_keeps_the_edits_and_deletions_made_since() {
    let support = folder("rerun");
    let shelf = directory(&support);
    let (a, b, c) = (named("A"), named("B"), named("C"));
    let blocked = shelf.join(file_name(&c));
    std::fs::create_dir_all(&blocked).unwrap();
    let list: Vec<Value> = [&a, &b, &c].iter().map(|p| serde_json::from_str(&encode(p).unwrap()).unwrap()).collect();
    std::fs::write(legacy_file(&support), serde_json::to_vec(&list).unwrap()).unwrap();
    assert_eq!(load_shelf(&support).len(), 2);
    save(&Preset { name: "A edited".into(), ..a.clone() }, &shelf).unwrap();
    delete(&b, &shelf, &mut |f| std::fs::remove_file(f));
    let names = |s: &Path| load_shelf(s).into_iter().map(|p| p.name).collect::<Vec<_>>();
    assert_eq!(names(&support), ["A edited"]);
    // Twin: what never reached the shelf still comes in once the way is clear, and the list goes.
    std::fs::remove_dir(&blocked).unwrap();
    assert_eq!(names(&support), ["A edited", "C"]);
    assert!(!legacy_file(&support).exists());
    let _ = std::fs::remove_dir_all(&support);
}

fn elements(presets: &[&Preset]) -> Vec<Value> {
    presets.iter().map(|p| serde_json::from_str(&encode(p).unwrap()).unwrap()).collect()
}

/// The list a file holds, or none.
fn listed(path: &Path) -> Vec<Value> {
    std::fs::read(path).ok().and_then(|d| serde_json::from_slice(&d).ok()).unwrap_or_default()
}

type Rename<'a> = &'a dyn Fn(&Path, &Path) -> io::Result<()>;
type Write<'a> = &'a dyn Fn(&Path, &[u8]) -> io::Result<()>;

/// A takeover of `[A, B, C]` refused somewhere, every preset it showed then deleted.
struct Refused {
    support: PathBuf,
    blocked: PathBuf,
    list: Vec<Value>,
    deleted: Vec<String>,
    after: Vec<String>,
}

/// `[A, B, C]` taken over through `rename` and `write`, C's path blocked if asked; then every preset
/// shown is deleted and the shelf reloaded as the app does.
fn refused_pass(label: &str, block_c: bool, rename: Rename, write: Write) -> Refused {
    let support = folder(label);
    let shelf = directory(&support);
    let (a, b, c) = (named("A"), named("B"), named("C"));
    let blocked = shelf.join(file_name(&c));
    std::fs::create_dir_all(if block_c { &blocked } else { &shelf }).unwrap();
    let list = elements(&[&a, &b, &c]);
    std::fs::write(legacy_file(&support), serde_json::to_vec(&list).unwrap()).unwrap();
    migrate::taken_over(&legacy_file(&support), &shelf, rename, write);
    let shown = load(&shelf);
    for preset in &shown {
        delete(preset, &shelf, &mut |f| std::fs::remove_file(f));
    }
    let after = load_shelf(&support).into_iter().map(|p| p.name).collect();
    Refused { support, blocked, list, deleted: shown.into_iter().map(|p| p.name).collect(), after }
}

#[test]
fn a_preset_taken_then_deleted_stays_deleted_when_the_disk_refuses_the_rest() {
    let full = |_: &Path, _: &[u8]| Err(io::Error::other("disk full"));
    let held = |_: &Path, _: &Path| Err(io::Error::from_raw_os_error(32));
    let archive = |s: &Path| s.join("presets.json.migrated");
    // Disk full: C's save and the list's rewrite refused. Then the list held open, its rename refused.
    for (label, block_c, rename, write) in [("full", true, &oni_settings::atomic::renamed as Rename, &full as Write), ("held", false, &held, &oni_settings::atomic::write_atomically)] {
        let run = refused_pass(label, block_c, rename, write);
        assert!(run.after.iter().all(|n| !run.deleted.contains(n)), "{label}: deleted {:?}, back {:?}", run.deleted, run.after);
        assert!(listed(&legacy_file(&run.support)) == run.list || listed(&archive(&run.support)) == run.list, "{label}: the list kept whole");
        let _ = std::fs::remove_dir_all(&run.support);
    }
    // Twin: with the rewrite allowed, C is kept for a later run and comes in once its path is clear.
    let run = refused_pass("rewritten", true, &oni_settings::atomic::renamed, &oni_settings::atomic::write_atomically);
    assert_eq!((run.deleted, run.after), (vec!["A".to_string(), "B".into()], vec![]));
    std::fs::remove_dir(&run.blocked).unwrap();
    assert_eq!(load_shelf(&run.support).into_iter().map(|p| p.name).collect::<Vec<_>>(), ["C"]);
    assert!(listed(&archive(&run.support)) == run.list, "the archive holds the list as it came");
    let _ = std::fs::remove_dir_all(&run.support);
}

#[test]
fn an_element_the_takeover_cannot_read_stays_in_the_archive() {
    let support = folder("unreadable");
    let shelf = directory(&support);
    let (a, c) = (named("A"), named("C"));
    let blocked = shelf.join(file_name(&c));
    std::fs::create_dir_all(&blocked).unwrap();
    let [a_element, c_element] = <[Value; 2]>::try_from(elements(&[&a, &c])).unwrap();
    let list = vec![a_element, serde_json::json!({"nothing": 1}), c_element.clone()];
    std::fs::write(legacy_file(&support), serde_json::to_vec(&list).unwrap()).unwrap();
    assert_eq!(load_shelf(&support).len(), 1);
    // Twin: what goes back to the list is what failed alone, never the element no build has read yet.
    assert!(listed(&legacy_file(&support)) == [c_element], "the list holds C alone");
    std::fs::remove_dir(&blocked).unwrap();
    assert_eq!(load_shelf(&support).into_iter().map(|p| p.name).collect::<Vec<_>>(), ["A", "C"]);
    assert!(!legacy_file(&support).exists());
    assert!(listed(&support.join("presets.json.migrated")) == list, "the archive holds the list as it came");
    let _ = std::fs::remove_dir_all(&support);
}

#[test]
fn a_list_written_again_only_adds_to_the_shelf() {
    let support = folder("again");
    std::fs::create_dir_all(&support).unwrap();
    let (a, d) = (named("A"), named("D"));
    let first = elements(&[&a]);
    std::fs::write(legacy_file(&support), serde_json::to_vec(&first).unwrap()).unwrap();
    assert_eq!(load_shelf(&support).len(), 1);
    save(&Preset { name: "A edited".into(), ..a.clone() }, &directory(&support)).unwrap();
    std::fs::write(legacy_file(&support), serde_json::to_vec(&elements(&[&a, &d])).unwrap()).unwrap();
    assert_eq!(load_shelf(&support).into_iter().map(|p| p.name).collect::<Vec<_>>(), ["A edited", "D"]);
    // Twin: the list taken goes, and the archive keeps the first list as it came.
    assert!(!legacy_file(&support).exists() && !support.join("presets.json.taking").exists());
    assert!(listed(&support.join("presets.json.migrated")) == first, "the archive holds the first list");
    let _ = std::fs::remove_dir_all(&support);
}

/// A later list, the archive standing already, goes only once each of its presets is on the shelf: unread it is put
/// back, and one the shelf or its own rewrite refuses is kept whole.
#[test]
fn a_later_list_the_disk_will_not_give_or_take_back_is_kept() {
    let (support, preset) = (folder("later"), named("Later"));
    let (legacy, shelf) = (legacy_file(&support), directory(&support));
    let staged = support.join("presets.json.taking");
    std::fs::create_dir_all(&support).unwrap();
    std::fs::write(support.join("presets.json.migrated"), b"[]").unwrap();
    // A folder standing there is not read, as a list the disk refuses.
    std::fs::create_dir(&legacy).unwrap();
    assert_eq!(migrate::taken_over(&legacy, &shelf, &oni_settings::atomic::renamed, &oni_settings::atomic::write_atomically), 0);
    assert!(legacy.exists() && !staged.exists(), "back in its place for the next pass");
    std::fs::remove_dir(&legacy).unwrap();
    // The shelf refuses the preset: the list just taken still holds it.
    std::fs::write(&legacy, serde_json::to_vec(&elements(&[&preset])).unwrap()).unwrap();
    std::fs::write(&shelf, b"a file where the folder goes").unwrap();
    migrate(&legacy, &shelf);
    assert_eq!(listed(&staged), elements(&[&preset]));
    // Twin: with the shelf writable the preset comes in and no list is left.
    std::fs::remove_file(&shelf).unwrap();
    std::fs::rename(&staged, &legacy).unwrap();
    assert_eq!(load_shelf(&support).into_iter().map(|p| p.name).collect::<Vec<_>>(), ["Later"]);
    assert!(!legacy.exists() && !staged.exists());
    // One preset taken, the other's place blocked, then the list's rewrite refused: it holds both still.
    let (taken, blocked) = (named("Taken"), named("Blocked"));
    std::fs::create_dir(shelf.join(file_name(&blocked))).unwrap();
    std::fs::write(&legacy, serde_json::to_vec(&elements(&[&taken, &blocked])).unwrap()).unwrap();
    let full = |_: &Path, _: &[u8]| Err(io::Error::other("disk full"));
    assert_eq!(migrate::taken_over(&legacy, &shelf, &oni_settings::atomic::renamed, &full), 1);
    assert_eq!(listed(&staged), elements(&[&taken, &blocked]));
    // Twin: the rewrite allowed, it holds the blocked one alone.
    migrate(&legacy, &shelf);
    assert_eq!(listed(&staged), elements(&[&blocked]));
    let _ = std::fs::remove_dir_all(&support);
}

/// A support folder whose archive stands, so any list is a later one; its shelf, list and list being taken.
fn later(label: &str) -> (PathBuf, PathBuf, PathBuf, PathBuf) {
    let support = folder(label);
    std::fs::create_dir_all(&support).unwrap();
    std::fs::write(support.join("presets.json.migrated"), b"[]").unwrap();
    let (shelf, legacy, staged) = (directory(&support), legacy_file(&support), support.join("presets.json.taking"));
    (support, shelf, legacy, staged)
}

fn names(support: &Path) -> Vec<String> {
    load_shelf(support).into_iter().map(|p| p.name).collect()
}

#[test]
fn a_list_left_half_taken_is_taken_up_first_and_never_written_over() {
    let (support, shelf, legacy, staged) = later("left");
    let (a, b) = (named("A"), named("B"));
    std::fs::write(&legacy, serde_json::to_vec(&elements(&[&a])).unwrap()).unwrap();
    std::fs::write(&shelf, b"a file where the folder goes").unwrap();
    migrate(&legacy, &shelf);
    // A second list comes while the first still waits, the shelf still refused: each is kept whole.
    std::fs::write(&legacy, serde_json::to_vec(&elements(&[&b])).unwrap()).unwrap();
    assert!(names(&support).is_empty());
    assert_eq!(listed(&staged), elements(&[&a]));
    assert_eq!(listed(&support.join("presets.json.taking-2")), elements(&[&b]));
    // Twin: the shelf writable, the next pass brings both in with no list in its place, and none is left.
    std::fs::remove_file(&shelf).unwrap();
    assert!(!legacy.exists());
    assert_eq!(names(&support), ["A", "B"]);
    assert!(!staged.exists() && !support.join("presets.json.taking-2").exists());
    let _ = std::fs::remove_dir_all(&support);
}

#[test]
fn a_later_list_keeps_the_elements_no_preset_is_read_from() {
    let (support, shelf, legacy, staged) = later("unknown");
    let (a, b, unknown) = (named("A"), named("B"), serde_json::json!({"nothing": 1}));
    let mut list = elements(&[&a]);
    list.push(unknown.clone());
    std::fs::write(&legacy, serde_json::to_vec(&list).unwrap()).unwrap();
    assert_eq!(names(&support), ["A"]);
    assert_eq!(listed(&staged), [unknown], "kept alone");
    // Deleted, the preset taken stays so, and a list coming next is still taken.
    delete(&a, &shelf, &mut |f| std::fs::remove_file(f));
    std::fs::write(&legacy, serde_json::to_vec(&elements(&[&b])).unwrap()).unwrap();
    assert_eq!(names(&support), ["B"]);
    // Twin: a list whose every preset is read leaves nothing behind.
    assert!(!legacy.exists() && !support.join("presets.json.taking-2").exists());
    let _ = std::fs::remove_dir_all(&support);
}

#[test]
fn a_later_list_that_does_not_parse_stays_and_holds_back_no_other() {
    let (support, _, legacy, staged) = later("garbled");
    std::fs::write(&legacy, b"[{").unwrap();
    assert!(names(&support).is_empty());
    std::fs::write(&legacy, serde_json::to_vec(&elements(&[&named("B")])).unwrap()).unwrap();
    assert_eq!(names(&support), ["B"]);
    assert_eq!(std::fs::read(&staged).unwrap(), b"[{");
    // Twin: made whole, it comes in where it stands.
    std::fs::write(&staged, serde_json::to_vec(&elements(&[&named("A")])).unwrap()).unwrap();
    assert_eq!(names(&support), ["A", "B"]);
    assert!(!staged.exists());
    let _ = std::fs::remove_dir_all(&support);
}
