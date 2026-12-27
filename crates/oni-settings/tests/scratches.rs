//! A photo's scratches in its sidecar: written only where one is repaired and read back as stored, none in a photo of an
//! earlier format, and a photo without one read as before. Each verdict has a twin.

use oni_fixtures::scratch;
use oni_settings::cg::Point;
use oni_settings::document::{self, VERSION};
use oni_settings::frame::Scratch;
use oni_settings::migrate::{self, Facts, Outcome, chain, origin};
use oni_settings::{ConversionMode, Date, Document, PipelineSettings, Version, sidecar};
use serde_json::{Value, json};

fn stored(settings: &PipelineSettings) -> Value {
    migrate::reshape::as_stored(&Document::of(settings.clone()), VERSION)
}

fn read(document: &Value) -> PipelineSettings {
    migrate::document(&serde_json::to_vec(document).unwrap()).unwrap().document.settings
}

#[test]
fn a_scratch_is_written_with_its_path_and_base_and_a_photo_storing_none_reads_none_whatever_its_format() {
    let rest = PipelineSettings::rest(ConversionMode::Negative, true);
    let line = Scratch::new(vec![Point::new(0.02, 0.221), Point::new(0.98, 0.229)], [0.41, 0.36, 0.29]);
    let repaired = PipelineSettings { scratches: vec![Scratch { reading: Some(rest.film_reading()), ..line }], ..rest.clone() };
    let written = stored(&repaired);
    assert_eq!(read(&written).scratches, repaired.scratches, "its name, its path, the base it was measured on and the reading that base is light in");
    assert!(VERSION >= chain::SCRATCH_READINGS_VERSION && written["version"] == json!(VERSION));
    let bare = stored(&rest);
    assert!(bare["settings"].get("scratches").is_none(), "none is written without a scratch");
    for version in [origin::SHARED_VERSION, origin::TWICE_GIVEN_VERSION, VERSION] {
        let mut older = bare.clone();
        older["version"] = json!(version);
        assert_eq!(read(&older), rest, "{version}");
    }
    // Twin: the same photo storing one no longer reads as one storing none.
    assert!(written["settings"].get("scratches").is_some() && read(&written) != rest);
}

#[test]
fn a_clear_film_is_written_only_once_picked_and_a_photo_of_this_format_without_one_reads_none() {
    let rest = PipelineSettings::rest(ConversionMode::Monochrome, false);
    let bare = stored(&rest);
    assert!(bare["settings"].get("clearFilm").is_none() && bare["version"] == json!(VERSION));
    assert_eq!(read(&bare).clear_film, None);
    let picked = PipelineSettings { clear_film: Some([0.41, 0.36, 0.29]), ..rest.clone() };
    let written = stored(&picked);
    assert_eq!(read(&written), picked);
    // Twin: the same photo with one no longer reads as one without.
    assert!(written["settings"].get("clearFilm").is_some() && read(&written) != rest);
}

/// Format 95 holds the versions a photo keeps in one build and its scratches in another: a sidecar of either, or of both,
/// is brought to this format with all it stores.
#[test]
fn a_sidecar_of_format_95_keeps_its_versions_and_its_scratches_whichever_build_wrote_it() {
    let dir = scratch("format-95");
    let rest = PipelineSettings::rest(ConversionMode::Negative, false);
    let line = Scratch::new(vec![Point::new(0.02, 0.221), Point::new(0.98, 0.229)], [0.41, 0.36, 0.29]);
    let repaired = PipelineSettings { scratches: vec![line], clear_film: Some([0.41, 0.36, 0.29]), ..rest.clone() };
    let mut exposed = rest.clone();
    exposed.print.exposure = 0.5;
    let kept = |settings: &PipelineSettings| vec![Version { name: "Version 1".into(), kept_at: Date::from_unix_seconds(10.0), settings: settings.clone() }];
    let cases = [("versions", exposed.clone(), kept(&rest)), ("scratches", repaired.clone(), Vec::new()), ("both", repaired.clone(), kept(&repaired))];
    for (name, settings, versions) in cases {
        let photo = dir.join(format!("{name}.tif"));
        std::fs::write(&photo, b"").unwrap();
        let document = Document { versions: versions.clone(), ..Document::of(settings.clone()) };
        // What it reads back as: each base kept as light on the photo's own reading.
        let on_reading = |mut s: PipelineSettings| {
            let now = s.film_reading();
            s.scratches.iter_mut().for_each(|one| one.reading = Some(now));
            s
        };
        let mut stored: Value = serde_json::from_slice(&document::encode(&document).unwrap()).unwrap();
        stored["version"] = json!(95);
        std::fs::write(sidecar::url_for(&photo), serde_json::to_vec(&stored).unwrap()).unwrap();
        assert!(matches!(migrate::file_with(&photo, &Facts::bare(false)), Ok(Outcome::Migrated { .. })), "{name}");
        let filed: Value = serde_json::from_slice(&std::fs::read(sidecar::url_for(&photo)).unwrap()).unwrap();
        assert_eq!(filed["version"], json!(VERSION), "{name}");
        let read = sidecar::read(&photo, false).unwrap();
        let settings = on_reading(settings);
        let versions: Vec<Version> = versions.into_iter().map(|v| Version { settings: on_reading(v.settings), ..v }).collect();
        assert_eq!((&read.settings, &read.versions), (&settings, &versions), "{name}");
        // Twin: the same file without what its build added reads as another photo.
        stored["settings"].as_object_mut().unwrap().remove("scratches");
        stored.as_object_mut().unwrap().remove("versions");
        std::fs::write(sidecar::url_for(&photo), serde_json::to_vec(&stored).unwrap()).unwrap();
        let bare = sidecar::read(&photo, false).unwrap();
        assert_ne!((&bare.settings, &bare.versions), (&settings, &versions), "{name}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// A file of this build's first format is brought by its own steps from that number: a step it holds never runs on it again,
/// whatever format comes next.
#[test]
fn a_file_of_this_builds_first_format_takes_no_step_it_already_holds() {
    let rest = PipelineSettings::rest(ConversionMode::Monochrome, false);
    let line = Scratch::new(vec![Point::new(0.02, 0.221), Point::new(0.98, 0.229)], [0.41, 0.36, 0.29]);
    let unstamped = PipelineSettings { scratches: vec![line], ..rest.clone() };
    let mut file: Value = serde_json::from_slice(&document::encode(&Document::of(unstamped)).unwrap()).unwrap();
    // Without its name, a file of the current format takes the steps as an older one does.
    file.as_object_mut().unwrap().remove("format");
    let stamps = |version: i64| {
        let mut file = file.clone();
        file["version"] = json!(version);
        let bytes = serde_json::to_vec(&file).unwrap();
        let sidecar = migrate::reading(&bytes, &Facts::bare(false), false).unwrap().0.document;
        [read(&file), sidecar.settings].map(|s| s.scratches[0].reading)
    };
    assert_eq!(stamps(origin::FIRST_VERSION), [None; 2]);
    // Twins: a file either build wrote before it takes the step.
    for version in [origin::SHARED_VERSION, origin::TWICE_GIVEN_VERSION] {
        assert_eq!(stamps(version), [Some(rest.film_reading()); 2], "{version}");
    }
}
