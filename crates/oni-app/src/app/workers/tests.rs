//! The thumbnails' own engine: a thumbnail drawn on it leaves the editor's engine free, and draws the pixels the
//! editor's engine draws, its proof laid.

use super::*;
use crate::render::{Decoded, Device, Engine, Linear};
use std::sync::atomic::AtomicBool;

/// A half-size RAW's decode, 6 MP of saturated hues the sRGB proof clips.
fn decoded() -> Decoded {
    let (w, h) = (3000usize, 2000usize);
    let pixels = (0..w * h).map(|i| [0.05 + (i % w) as f32 / w as f32 * 0.9, 0.9 - (i / w) as f32 / h as f32 * 0.85, 0.08, 1.0]).collect();
    Decoded { linear: Linear { width: w, height: h, pixels }, full_width: w as f64, undeclared: None, seed: [0, 0] }
}

/// A thumbnail as the painter draws one: the decode laid and reduced, then rendered at the tile's side.
fn thumbnail(engine: &Shared, settings: &oni_settings::PipelineSettings) -> Linear {
    let negative = engine.prepare(decoded()).unwrap();
    engine.lock().unwrap().render(&negative, &settings.per_pixel_only(), Some(thumbnails::SIDE)).unwrap()
}

/// How often the editor's engine is found held, and how often it was looked at, every millisecond while `painting`
/// draws thumbnails on another thread.
fn found_held(editor: &Shared, painting: Shared) -> (usize, usize) {
    let done = Arc::new(AtomicBool::new(false));
    let flag = done.clone();
    let settings = crate::render::prewarm::busy();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(());
        for _ in 0..4 {
            thumbnail(&painting, &settings);
        }
        flag.store(true, Ordering::Release);
    });
    rx.recv().unwrap();
    let (mut held, mut looks) = (0, 0);
    while !done.load(Ordering::Acquire) {
        held += usize::from(editor.held());
        looks += 1;
        std::thread::sleep(Duration::from_millis(1));
    }
    (held, looks)
}

/// Thumbnails drawn on the painter's own engine never hold the editor's: it is never found held. The twin, the
/// painter drawing on the editor's engine as a shared one would, holds it a thumbnail's render at a time.
#[test]
fn a_thumbnail_drawn_on_the_painters_engine_leaves_the_editors_free() {
    let Ok(device) = Device::open() else {
        eprintln!("no adapter: the painter's engine is not exercised");
        return;
    };
    let editor = Engine::shared(&device);
    // Every kernel a thumbnail reaches compiled once, so neither run waits on Metal's compiler.
    thumbnail(&editor, &crate::render::prewarm::busy());
    let (apart, looks) = found_held(&editor, own_engine(&editor));
    let (shared, twin_looks) = found_held(&editor, editor.clone());
    println!("editor's engine held {apart} of {looks} looks beside the painter's engine; twin {shared} of {twin_looks} on its own");
    assert!(looks >= 20 && twin_looks >= 20, "the thumbnails were too short to judge");
    assert_eq!(apart, 0, "the editor's engine was held {apart} of {looks} looks while thumbnails were drawn apart");
    assert!(shared * 4 >= twin_looks, "twin: the shared engine was found held {shared} of {twin_looks} looks only");
}

/// The painter's engine lays the editor's proof, so a thumbnail's pixels are the editor's to the bit; the twin, an engine
/// apart without the proof, leaves the hues the sRGB proof clips unclipped.
#[test]
fn a_thumbnail_on_the_painters_engine_draws_the_editors_pixels() {
    let Ok(device) = Device::open() else {
        eprintln!("no adapter: the painter's engine is not exercised");
        return;
    };
    let editor = Engine::shared(&device);
    editor.lock().unwrap().proof.wanted = Some(crate::proof::wanted(oni_colour::Space::Srgb, false));
    let settings = crate::render::prewarm::busy();
    let on_editor = thumbnail(&editor, &settings);
    let on_own = thumbnail(&own_engine(&editor), &settings);
    assert_eq!((on_own.width, on_own.height), (on_editor.width, on_editor.height));
    assert!(on_own.pixels == on_editor.pixels, "a thumbnail on the painter's engine moved from the editor's");
    let unproofed = thumbnail(&editor.apart().unwrap(), &settings);
    let moved = unproofed.pixels.iter().zip(&on_editor.pixels).map(|(a, b)| (0..3).map(|c| (a[c] - b[c]).abs()).fold(0.0f32, f32::max)).fold(0.0f32, f32::max);
    println!("a thumbnail apart without the proof moves by {moved} at most");
    assert!(moved > 1e-3, "twin: the proof's clip went unseen ({moved})");
}

/// An idle painter's engine, trimmed, keeps its pipeline's tables alone (its curves, tens of KB), no texture of a photo;
/// the twin, as its last thumbnail left it, still holds that thumbnail's textures, 11 MB.
#[test]
fn an_idle_painters_engine_once_trimmed_holds_no_texture_of_a_photo() {
    let Ok(device) = Device::open() else {
        eprintln!("no adapter: the painter's engine is not exercised");
        return;
    };
    let painter = own_engine(&Engine::shared(&device));
    thumbnail(&painter, &crate::render::prewarm::busy());
    let held = painter.lock().unwrap().stats().live_bytes;
    painter.lock().unwrap().trim();
    let left = painter.lock().unwrap().stats().live_bytes;
    println!("the painter's engine: {} KB after a thumbnail, {} KB once trimmed", held >> 10, left >> 10);
    assert!(held > 1 << 20, "twin: the textures a thumbnail leaves went unseen ({held} bytes)");
    assert!(left < 256 << 10, "an idle painter's engine still holds {left} bytes");
}

/// A thumbnail whose settings the disk keeps from ONI says a read was refused.
#[cfg(unix)]
#[test]
fn a_thumbnail_whose_settings_cannot_be_read_does_not_speak_of_a_write() {
    use std::os::unix::fs::PermissionsExt;
    let Ok(device) = Device::open() else {
        eprintln!("no adapter: the thumbnail's refusal is not exercised");
        return;
    };
    let dir = oni_fixtures::scratch("thumbnail-unread");
    let photo = dir.join("A.tif");
    let side = oni_settings::sidecar::url_for(&photo);
    std::fs::write(&photo, b"").unwrap();
    std::fs::write(&side, b"{}").unwrap();
    std::fs::set_permissions(&side, std::fs::Permissions::from_mode(0o000)).unwrap();
    // Root reads through any mode: the check has nothing to see there.
    if std::fs::read(&side).is_ok() {
        return;
    }
    let previews = Arc::new(Mutex::new(Previews::default()));
    let refused = drawn(&Engine::shared(&device), &previews, &photo.to_string_lossy(), Screen::Srgb, 0, (dir.as_path(), "key"));
    assert_eq!(refused.err().as_deref(), Some("ONI is not allowed to read it"));
    // Twin: the words of a save refused by the same disk.
    let read = oni_settings::sidecar::read(&photo, false).err().unwrap();
    assert!(oni_library::refusal::said(&read).contains("written"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A tile whose drawing panics is told as not drawn, and the next is drawn on an engine made anew.
#[test]
fn a_tile_that_panics_ends_alone_and_its_engine_serves_the_next_draw() {
    let Ok(device) = Device::open() else {
        eprintln!("no adapter: a tile's panic is not exercised");
        return;
    };
    let make = || Engine::shared(&device);
    let failing = |engine: &Shared| -> Result<(), String> {
        let _held = engine.lock()?;
        panic!("the drawing fails");
    };
    let draws = |engine: &Shared| engine.lock().map(|_| ());
    let mut engine = None;
    assert_eq!(tile_on(&mut engine, make, failing), Err("the image could not be drawn".into()));
    assert_eq!(tile_on(&mut engine, make, draws), Ok(()));
    // The engine the panic was met on, held elsewhere too, draws again.
    let shared = make();
    assert_eq!(tile_on(&mut Some(shared.clone()), make, failing), Err("the image could not be drawn".into()));
    assert_eq!(draws(&shared), Ok(()));
}

#[test]
fn a_thumbnail_file_whose_read_panics_leaves_the_others_read() {
    let asked = || {
        let (tx, rx) = mpsc::channel();
        ["a", "b", "c"].into_iter().for_each(|f| tx.send(f.to_string()).unwrap());
        rx
    };
    let mut read = Vec::new();
    latest_first(&asked(), |f| {
        assert_ne!(f, "b", "the file fails");
        read.push(f);
    });
    assert_eq!(read, ["c", "a"], "the latest asked first");
    // Twin: read bare, the file that fails ends the thread.
    assert!(std::thread::spawn(move || asked().into_iter().for_each(|f| assert_ne!(f, "b"))).join().is_err());
}
