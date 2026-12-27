//! Two builds write sidecars of near numbers: this one's own are brought with all they hold, the other's are read and
//! never rewritten, whichever gesture asks.

use oni_fixtures::scratch;
use oni_settings::cg::Point;
use oni_settings::document::{self, VERSION};
use oni_settings::frame::{RollReference, Scratch};
use oni_settings::migrate::{self, Facts, Outcome, Refusal};
use oni_settings::sidecar::{self, url_for};
use oni_settings::{ConversionMode, Date, Document, Id, Medal, PipelineSettings, Version};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

fn edited() -> PipelineSettings {
    let roll = RollReference { id: Id::new(), stops: [0.4, 0.0, -0.3], black: [0.19; 3], white: [0.6; 3], base: None, median: None, awaiting_base: false, camera_channels: false };
    let line = Scratch::new(vec![Point::new(0.02, 0.221), Point::new(0.98, 0.229)], [0.41, 0.36, 0.29]);
    let mut s = PipelineSettings { roll_reference: Some(roll), scratches: vec![line], clear_film: Some([0.41, 0.36, 0.29]), ..PipelineSettings::rest(ConversionMode::Negative, false) };
    s.print.exposure = 0.5;
    s
}

/// A document of `version` holding an edit, a scratch, a medal and a version kept, `change` made to its text.
fn stored(version: i64, change: impl Fn(&mut Value)) -> Vec<u8> {
    let kept = Version { name: "Version 1".into(), kept_at: Date::from_unix_seconds(10.0), settings: edited() };
    let document = Document { versions: vec![kept], label: Medal::Gold, ..Document::of(edited()) };
    let mut stored: Value = serde_json::from_slice(&document::encode(&document).unwrap()).unwrap();
    stored["version"] = json!(version);
    change(&mut stored);
    serde_json::to_vec(&stored).unwrap()
}

fn photo(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let photo = dir.join(format!("{name}.tif"));
    std::fs::write(&photo, b"").unwrap();
    std::fs::write(url_for(&photo), bytes).unwrap();
    photo
}

fn on_disk(photo: &Path) -> Vec<u8> {
    std::fs::read(url_for(photo)).unwrap()
}

#[test]
fn a_sidecar_this_build_wrote_is_brought_with_every_edit_it_holds() {
    let dir = scratch("two-builds-own");
    for version in [95, 97] {
        let bytes = stored(version, |_| ());
        let photo = photo(&dir, &version.to_string(), &bytes);
        let read_before = sidecar::read(&photo, false).unwrap();
        assert!(read_before.writable && on_disk(&photo) == bytes, "{version}: a read writes nothing");
        assert_eq!(migrate::file_with(&photo, &Facts::bare(false)), Ok(Outcome::Migrated { from: version }));
        let read = sidecar::read(&photo, false).unwrap();
        assert_eq!((read.settings.print.exposure, read.settings.clear_film, read.label), (0.5, Some([0.41, 0.36, 0.29]), Medal::Gold), "{version}");
        assert_eq!((read.versions.len(), read.versions[0].settings.print.exposure), (1, 0.5), "{version}");
        // Each scratch, a version's included, on the reading its photo takes.
        for s in [&read.settings, &read.versions[0].settings] {
            assert_eq!((s.scratches.len(), s.scratches[0].base, s.scratches[0].reading), (1, [0.41, 0.36, 0.29], Some(s.film_reading())), "{version}");
        }
        let filed: Value = serde_json::from_slice(&on_disk(&photo)).unwrap();
        assert_eq!(filed["version"], json!(VERSION));
    }
    // This format's own is left as it is, and takes a hand's gesture.
    let bytes = stored(VERSION, |_| ());
    let photo = photo(&dir, "current", &bytes);
    assert_eq!(migrate::file_with(&photo, &Facts::bare(false)), Ok(Outcome::Current));
    assert_eq!(on_disk(&photo), bytes);
    sidecar::set_label(Medal::Silver, &photo, false).unwrap();
    assert_eq!(sidecar::read(&photo, false).unwrap().label, Medal::Silver);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_sidecar_of_the_other_build_or_a_newer_one_is_read_and_never_rewritten() {
    let dir = scratch("two-builds-other");
    let keyed = |key: &'static str| {
        move |v: &mut Value| v["settings"]["rollReference"][key] = json!([0.1, 0.2, 0.3])
    };
    let mut cases = vec![
        ("97 film", stored(97, keyed("film"))),
        ("97 lights", stored(97, keyed("lights"))),
        ("97 whites", stored(97, keyed("whites"))),
        ("97 flat-field", stored(97, |v| v["settings"]["flatField"] = json!({"mask": "None", "kept": {"mask": "None"}}))),
        ("97 version", stored(97, |v| v["versions"][0]["settings"]["rollReference"]["lights"] = json!([0.1, 0.2, 0.3]))),
        ("97 balance", stored(97, |v| {
            v["autoBalance"] = json!({"fingerprint": "0", "filters": [0.0, 0.0, 0.0], "reference": v["settings"]["rollReference"].clone()});
            v["autoBalance"]["reference"]["film"] = json!([0.1, 0.2, 0.3]);
        })),
    ];
    cases.extend([(96, "96"), (98, "98"), (108, "108"), (10096, "10096"), (VERSION + 1, "newer")].map(|(version, name)| (name, stored(version, |_| ()))));
    for (name, bytes) in &cases {
        let photo = photo(&dir, name, bytes);
        let version = document::version_of(bytes).unwrap();
        assert_eq!(migrate::file_with(&photo, &Facts::bare(false)), Err(Refusal::Newer(version)), "{name}");
        let read = sidecar::read(&photo, false).unwrap();
        assert!(!read.writable && read.settings.print.exposure == 0.5 && read.settings.scratches.len() == 1, "{name}: shown as it is, read-only");
        let mut moved = read.settings.clone();
        moved.print.exposure = 1.0;
        assert!(sidecar::write(&moved, &photo, Default::default()).is_err(), "{name}");
        assert!(sidecar::set_label(Medal::Silver, &photo, false).is_err(), "{name}");
        assert_eq!(&on_disk(&photo), bytes, "{name}: byte for byte");
    }
    // Twin: the number both builds gave, on a roll and a flat-field holding none of the other's keys, is this build's.
    let ours = photo(&dir, "ours", &stored(97, |v| v["settings"]["flatField"] = json!({"mask": "None"})));
    assert_eq!(migrate::file_with(&ours, &Facts::bare(false)), Ok(Outcome::Migrated { from: 97 }));
    assert!(sidecar::read(&ours, false).unwrap().writable);
    let _ = std::fs::remove_dir_all(&dir);
}
