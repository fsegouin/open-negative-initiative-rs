//! Presets of earlier versions: a file of format 21 and under read through the settings' chain and
//! brought to this format in place, the single-file list of earlier versions taken over once.

use super::*;
use oni_settings::atomic;
use oni_settings::migrate::{Standing, origin};

/// The old per-tab groups, read off what applying them did then.
pub(super) fn legacy_rows(group: &str) -> &'static [&'static str] {
    match group {
        "convert" => &["gains", "levelsPerChannel"],
        "look" => &["levelsGlobal", "curves", "spectrogram", "saturation"],
        "detail" => &["chroma", "sharpen"],
        _ => &[],
    }
}

/// A preset file of format 21 and under: its settings through the chain, its block beside them or
/// at the top, its retired rows renamed; a newer one is skipped.
pub(super) fn earlier(data: &[u8], object: &Value) -> Option<Preset> {
    let settings = oni_settings::migrate::document(data).ok()?.document.settings;
    let meta = object.get("preset").filter(|m| m.is_object()).unwrap_or(object);
    let name = meta.get("name")?.as_str()?.trim_matches(is_blank).to_string();
    if name.is_empty() {
        return None;
    }
    let id = meta.get("id").and_then(Value::as_str).and_then(Id::parse).unwrap_or_else(|| Id::of_bytes(data));
    let parameters = match meta.get("parameters").and_then(Value::as_array) {
        // Rows naming stages that no longer render go; the two saturation zones are one curve.
        Some(written) => parameters::without_retired_methods(
            written
                .iter()
                .filter_map(Value::as_str)
                .filter(|p| !["contrast", "fade", "toneBalance", "colorCast"].contains(p))
                .map(|p| if p == "saturation.shadows" || p == "saturation.highlights" { "saturation" } else { p })
                .map(str::to_string)
                .collect(),
        ),
        None => meta
            .get("groups")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .flat_map(|g| legacy_rows(g).iter().map(|r| r.to_string()))
            .collect(),
    };
    let parameters = one_face(parameters, object);
    let tint = meta.get("tint").and_then(Value::as_str).and_then(Tint::from_raw).unwrap_or_default();
    let note = meta.get("note").and_then(Value::as_str).unwrap_or_default().to_string();
    Some(Preset { id, name, parameters, tint, note, settings })
}

/// The rows a Scanner face's keypad stood for, as the one face lays its edit: Lighting with its machine's 1.6 paper, the
/// filters at rest, Colour Density and the face's own finishing.
const KEYPAD_ROWS: [&str; 12] = [
    "levelsGlobal",
    "print.red",
    "print.green",
    "print.blue",
    "balanceFilters",
    "density",
    "manualCurves",
    "manualContrast",
    "spectrogram",
    "saturation",
    "vignette",
    "secretSauce",
];

/// A preset written before the Scanner face left: its keypad's row, saved off the Scanner face, carries what that face
/// rendered; the face's row and a keypad saved off Pro, which no photo renders now, go.
fn one_face(parameters: BTreeSet<String>, object: &Value) -> BTreeSet<String> {
    let scanner = object.get("settings").and_then(|s| s.get("face")).and_then(Value::as_str) == Some("scanner");
    let keypad = parameters.contains("scanner");
    let mut out: BTreeSet<String> = parameters.into_iter().filter(|p| p != "scanner" && p != "face").collect();
    if keypad && scanner {
        out.extend(KEYPAD_ROWS.iter().map(|r| r.to_string()));
    }
    out
}

/// Every preset file of `directory` an earlier version wrote, rewritten in this format: read back
/// and compared before one rename, left as it was on any refusal. How many were brought.
pub fn brought(directory: &Path) -> usize {
    let mut count = 0;
    for path in files(directory) {
        let Ok(old) = std::fs::read(&path) else { continue };
        let stored = serde_json::from_slice::<Value>(&old).ok();
        let named = stored.as_ref().is_some_and(|v| v.get("format").and_then(Value::as_str) == Some(FORMAT));
        let version = oni_settings::document::version_of(&old).unwrap_or(0);
        if !matches!(origin::classified(version, named, || stored), Standing::Older(_)) {
            continue;
        }
        let Some(preset) = decode(&old) else { continue };
        let Ok(text) = encode(&preset) else { continue };
        let verify = |back: &[u8]| decode(back).as_ref() == Some(&preset);
        let unmoved = || std::fs::read(&path).is_ok_and(|now| now == old);
        if atomic::write_verified(&path, text.as_bytes(), &verify, &unmoved, true).is_ok() {
            count += 1;
        }
    }
    count
}

/// The single-file list of earlier versions, archived whole by the takeover; it holds afterwards
/// only what the takeover could not save.
pub fn legacy_file(support: &Path) -> PathBuf {
    support.join("presets.json")
}

/// Takes the single-file list over. Only adds: an id on the shelf is left as the person keeps it,
/// and what fails to save goes back to the list for the next pass alone.
pub fn migrate(legacy: &Path, directory: &Path) -> usize {
    taken_over(legacy, directory, &atomic::renamed, &atomic::write_atomically)
}

/// `migrate` through its own rename and write, which a check refuses. The list leaves its place in
/// one rename before any preset is taken, so a refusal later can never bring a taken one back.
pub(in crate::presets) fn taken_over(legacy: &Path, directory: &Path, rename: &dyn Fn(&Path, &Path) -> io::Result<()>, write: &dyn Fn(&Path, &[u8]) -> io::Result<()>) -> usize {
    // What an earlier pass could not settle is taken up where it stands, before the list in its place.
    let mut migrated = staged(legacy).iter().map(|list| settled(list, directory, write)).sum();
    // The first list stays whole as the archive. A later one, written back by a pass or again by an
    // earlier version, is read then removed: the archive keeps the first.
    let archive = beside(legacy, "migrated");
    let first = !archive.exists();
    let from = if first { archive } else { free(legacy) };
    if rename(legacy, &from).is_err() {
        return migrated;
    }
    let Ok(bytes) = std::fs::read(&from) else {
        // Unread, it goes back to its place for the next pass.
        let _ = rename(&from, legacy);
        return migrated;
    };
    if !first {
        return migrated + settled(&from, directory, write);
    }
    let list = serde_json::from_slice::<Vec<Value>>(&bytes).unwrap_or_default();
    let taken = shelved(&list, directory);
    migrated += taken.migrated;
    if !taken.failed.is_empty()
        && let Ok(bytes) = serde_json::to_vec(&taken.failed)
    {
        // A refused write leaves them in the archive alone.
        let _ = write(legacy, &bytes);
    }
    migrated
}

/// Takes a later list up where it stands. It goes once each of its presets is on the shelf, else it
/// keeps those that are not; one that does not read or parse is left as it is.
fn settled(staged: &Path, directory: &Path, write: &dyn Fn(&Path, &[u8]) -> io::Result<()>) -> usize {
    let Some(list) = std::fs::read(staged).ok().and_then(|b| serde_json::from_slice::<Vec<Value>>(&b).ok()) else { return 0 };
    let taken = shelved(&list, directory);
    let left: Vec<&Value> = taken.failed.into_iter().chain(taken.unknown).collect();
    if left.is_empty() {
        let _ = std::fs::remove_file(staged);
    } else if left.len() < list.len()
        && let Ok(bytes) = serde_json::to_vec(&left)
    {
        // Without the presets taken, or the next pass would bring back one deleted since.
        let _ = write(staged, &bytes);
    }
    taken.migrated
}

/// What came of a list: the presets saved, those the disk refused, the elements no preset is read from.
#[derive(Default)]
struct Shelved<'a> {
    migrated: usize,
    failed: Vec<&'a Value>,
    unknown: Vec<&'a Value>,
}

/// Saves each preset of a list the shelf does not hold.
fn shelved<'a>(list: &'a [Value], directory: &Path) -> Shelved<'a> {
    let held: Vec<Id> = load(directory).into_iter().map(|p| p.id).collect();
    let mut out = Shelved::default();
    for element in list {
        match serde_json::to_vec(element).ok().and_then(|b| decode(&b)) {
            None => out.unknown.push(element),
            Some(preset) if held.contains(&preset.id) => {}
            Some(preset) if save(&preset, directory).is_ok() => out.migrated += 1,
            Some(_) => out.failed.push(element),
        }
    }
    out
}

/// A name for a later list where none stands, so it is never written over one still unsettled.
fn free(legacy: &Path) -> PathBuf {
    let mut name = beside(legacy, "taking");
    let mut n = 1;
    while name.exists() {
        n += 1;
        name = beside(legacy, &format!("taking-{n}"));
    }
    name
}

/// The later lists still unsettled.
fn staged(legacy: &Path) -> Vec<PathBuf> {
    let taking = beside(legacy, "taking");
    let (Some(folder), Some(taking)) = (legacy.parent(), taking.file_name().and_then(|n| n.to_str())) else { return Vec::new() };
    let mut found: Vec<PathBuf> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| {
            let name = e.file_name();
            let rest = name.to_str().and_then(|n| n.strip_prefix(taking));
            rest.is_some_and(|r| r.is_empty() || r.strip_prefix('-').is_some_and(|n| n.parse::<u32>().is_ok()))
        })
        .map(|e| e.path())
        .collect();
    found.sort();
    found
}

/// `<legacy>.<suffix>`, beside it.
fn beside(legacy: &Path, suffix: &str) -> PathBuf {
    let mut name = legacy.as_os_str().to_owned();
    name.push(".");
    name.push(suffix);
    PathBuf::from(name)
}
