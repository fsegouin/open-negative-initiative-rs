//! A repair made over another, whose patches go while its film is read.

use super::*;
use crate::render::{Device, Engine};
use oni_fixtures::hair::{film, hair};
use oni_settings::frame::Scratch;

#[test]
fn a_repair_over_one_taken_back_meanwhile_is_not_written() {
    let Ok(device) = Device::open() else {
        println!("SKIPPED a_repair_over_one_taken_back_meanwhile_is_not_written: no GPU");
        return;
    };
    let caches = std::env::temp_dir().join(format!("oni-taken-back-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&caches);
    let (one, other) = (hair((160.0, 120.0), 0.4), hair((160.0, 300.0), -0.6));
    let scan = film((702, 420), 21).under(&one, |_| 0.4).under(&other, |_| 0.4).light();
    let kept = |path: &[(f64, f64)]| {
        let points = oni_measure::hair::curve::resampled(path, Scratch::BEND);
        Scratch::hair(points.into_iter().map(|p| crate::heal::hair_kept(p, (702.0, 420.0))).collect())
    };
    let settings = PipelineSettings { scratches: vec![kept(&one), kept(&other)], ..PipelineSettings::default() };
    let engine = Engine::shared(&device);
    engine.lock().unwrap().caches = Some(caches.clone());
    let full = engine.lock().unwrap().parts().0.upload(702, 420, &scan).unwrap();
    let make = |at: usize| repaired(&engine, &full, &settings, at, &caches, &HashSet::new()).unwrap();
    for key in make(0) {
        std::fs::remove_file(crate::patches::file(&caches, key)).unwrap();
    }
    assert!(make(1).is_empty());
    assert!(settings.scratches[1].parts().all(|part| !crate::patches::file(&caches, PatchKey::of(&settings, &part)).exists()));
    // Twin: over the first one's patches it is written.
    make(0);
    assert!(!make(1).is_empty());
    let _ = std::fs::remove_dir_all(&caches);
}
