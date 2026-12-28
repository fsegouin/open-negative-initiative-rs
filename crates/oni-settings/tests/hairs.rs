//! A photo's repaired hairs in its sidecar, from format 10098: kept whole among its scratches, a file of the format before
//! read with every scratch it holds, and a file of a format to come left as it is. Each verdict has a twin.

use oni_fixtures::scratch;
use oni_settings::cg::Point;
use oni_settings::document::{self, VERSION};
use oni_settings::frame::{RollReference, Scratch};
use oni_settings::migrate::{self, Facts, Outcome, Refusal, chain, origin};
use oni_settings::sidecar::{self, WriteOptions, url_for};
use oni_settings::{ConversionMode, Document, Id, PipelineSettings};
use serde_json::{Value, json};

fn line() -> Scratch {
    Scratch { reading: Some(7), ..Scratch::new(vec![Point::new(0.02, 0.221), Point::new(0.98, 0.229)], [0.41, 0.36, 0.29]) }
}

fn hair() -> Scratch {
    Scratch::hair((0..30).map(f64::from).map(|i| Point::new(0.3 + 0.003 * i, 0.2 + 0.01 * (i / 4.0).sin())).collect())
}

fn photo_with(scratches: Vec<Scratch>) -> PipelineSettings {
    let roll = RollReference { id: Id::new(), stops: [0.4, 0.0, -0.3], black: [0.19; 3], white: [0.6; 3], base: None, median: None, awaiting_base: false, camera_channels: false };
    let mut s = PipelineSettings { roll_reference: Some(roll), scratches, clear_film: Some([0.41, 0.36, 0.29]), ..PipelineSettings::rest(ConversionMode::Negative, false) };
    s.print.exposure = 0.5;
    s
}

fn stored(settings: &PipelineSettings, version: i64) -> Value {
    let mut stored: Value = serde_json::from_slice(&document::encode(&Document::of(settings.clone())).unwrap()).unwrap();
    stored["version"] = json!(version);
    stored
}

#[test]
fn a_file_of_the_format_before_hairs_comes_through_with_every_scratch_it_holds() {
    assert!(chain::HAIRS_VERSION == origin::FIRST_VERSION + 1 && VERSION >= chain::HAIRS_VERSION);
    let dir = scratch("hairs-before");
    let settings = photo_with(vec![line(), line()]);
    let photo = dir.join("before.tif");
    std::fs::write(&photo, b"").unwrap();
    let before = stored(&settings, origin::FIRST_VERSION);
    // Nothing a build of that format did not write.
    assert!(before["settings"]["scratches"].as_array().unwrap().iter().all(|s| s.get("hair").is_none() && s.get("base").is_some()));
    std::fs::write(url_for(&photo), serde_json::to_vec(&before).unwrap()).unwrap();
    assert_eq!(migrate::file_with(&photo, &Facts::bare(false)), Ok(Outcome::Migrated { from: origin::FIRST_VERSION }));
    let read = sidecar::read(&photo, false).unwrap();
    assert!(read.writable);
    assert_eq!(read.settings, settings, "every scratch by its name, path, base and reading, and the edits beside them");
    let mut filed: Value = serde_json::from_slice(&std::fs::read(url_for(&photo)).unwrap()).unwrap();
    assert_eq!(filed["version"], json!(VERSION));
    filed["version"] = before["version"].clone();
    assert_eq!(filed["settings"], before["settings"], "key for key");
    // Twin: a scratch lost on the way is seen.
    assert_ne!(read.settings, photo_with(vec![line()]));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_photos_hairs_are_read_whole_and_written_again_equal() {
    let dir = scratch("hairs-kept");
    let settings = photo_with(vec![line(), hair(), line(), hair()]);
    let photo = dir.join("kept.tif");
    std::fs::write(&photo, b"").unwrap();
    sidecar::write(&settings, &photo, WriteOptions::default()).unwrap();
    let first = std::fs::read(url_for(&photo)).unwrap();
    assert_eq!(migrate::file_with(&photo, &Facts::bare(false)), Ok(Outcome::Current));
    let read = sidecar::read(&photo, false).unwrap();
    assert_eq!(read.settings, settings);
    sidecar::write(&read.settings, &photo, WriteOptions::default()).unwrap();
    let again: Value = serde_json::from_slice(&std::fs::read(url_for(&photo)).unwrap()).unwrap();
    let first: Value = serde_json::from_slice(&first).unwrap();
    assert_eq!(again["settings"], first["settings"]);
    let kinds: Vec<bool> = first["settings"]["scratches"].as_array().unwrap().iter().map(|s| s["hair"] == json!(true)).collect();
    assert_eq!(kinds, [false, true, false, true], "in the order they were repaired");
    // Twin: without its kind, a hair reads as a scratch.
    let mut lost = first.clone();
    lost["settings"]["scratches"][1].as_object_mut().unwrap().remove("hair");
    std::fs::write(url_for(&photo), serde_json::to_vec(&lost).unwrap()).unwrap();
    assert_ne!(sidecar::read(&photo, false).unwrap().settings, settings);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_with_hairs_of_a_format_to_come_is_shown_and_never_rewritten() {
    let dir = scratch("hairs-newer");
    let settings = photo_with(vec![line(), hair()]);
    let photo = dir.join("newer.tif");
    std::fs::write(&photo, b"").unwrap();
    for (version, writable) in [(VERSION + 1, false), (VERSION, true)] {
        let bytes = serde_json::to_vec(&stored(&settings, version)).unwrap();
        std::fs::write(url_for(&photo), &bytes).unwrap();
        let read = sidecar::read(&photo, false).unwrap();
        assert_eq!((read.writable, &read.settings), (writable, &settings), "{version}");
        // Twin: this format's own takes a write.
        assert_eq!(sidecar::write(&photo_with(Vec::new()), &photo, WriteOptions::default()).is_ok(), writable, "{version}");
        assert_eq!(std::fs::read(url_for(&photo)).unwrap() == bytes, !writable, "{version}");
        if !writable {
            assert_eq!(migrate::file_with(&photo, &Facts::bare(false)), Err(Refusal::Newer(version)));
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_hairs_parts_follow_it_past_both_ends_and_a_film_read_otherwise_never_moves_it() {
    let one = Scratch::hair((0..50).map(|i| Point::new(0.2 + 0.012 * f64::from(i), 0.5)).collect());
    let parts: Vec<_> = one.parts().collect();
    assert_eq!(parts.len(), 3);
    // Twenty steps a part, each starting where the last ends, and three quarters of a step past each end.
    assert!(parts.windows(2).all(|w| w[0].stroke.last() == w[1].stroke.first()));
    let (first, last) = (parts[0].stroke[0].x, parts[2].stroke.last().unwrap().x);
    assert!((first - (0.2 - 0.009)).abs() < 1e-9 && (last - (0.788 + 0.009)).abs() < 1e-9, "{first} {last}");
    assert!(parts.iter().all(|p| p.gesture == Some(one.id)) && parts[0].id != parts[1].id);
    let edge = Scratch::hair(vec![Point::new(0.0, 0.5), Point::new(0.012, 0.5), Point::new(0.024, 0.5)]);
    assert!(edge.parts().flat_map(|p| p.stroke).all(|p| p.x >= 0.0), "never off the scan");
    // Twin: a scratch, which runs as far as its path does, stops where it does.
    let scratch = Scratch { hair: false, ..one.clone() };
    assert_eq!(scratch.parts().next().unwrap().stroke[0], one.path[0]);
    let s = photo_with(vec![line(), one.clone()]);
    let moved = s.measured_on([0.9; 3]);
    assert_eq!(moved.scratches[1], one);
    // Twin: the scratch beside it is measured on the new light.
    assert_eq!(moved.scratches[0].base, [0.9; 3]);
}
