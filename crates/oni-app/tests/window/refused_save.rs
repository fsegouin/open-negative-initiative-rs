//! What a refused write says where it shows: the unsaved edits' sheet holds its keys, the editor's line the whole
//! cause at the smallest window, and a preset refused is told by the notice, which wraps.

use i_slint_backend_testing::AccessibleRole as Role;
use oni_app::{Canvas, Unsaved};
use oni_i18n::{Language, tr};
use oni_settings::sidecar::Error;
use slint::{ComponentHandle, PhysicalSize};
use std::io::{self, ErrorKind};

use crate::common;
use crate::mode_header::{titles, whole};

/// `ShellStyle.min-width` and `min-height`.
const SMALLEST: (u32, u32) = (1100, 680);
/// The width a question's sheet has at rest, `SheetStyle.width`.
const USUAL: f32 = 360.0;
/// `SheetStyle.padding`.
const PADDING: f32 = 24.0;

pub(crate) fn the_unsaved_edits_sheet_holds_its_keys_in_every_language() {
    let root = common::Root::new("unsaved-keys");
    let Some(app) = common::launch(root).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let w = &shell.window;
    let u = w.global::<Unsaved>();
    rig.window.set_size(PhysicalSize::new(SMALLEST.0, SMALLEST.1));
    let title = "The edits could not be saved";
    u.set_title(title.into());
    for language in Language::ALL {
        common::speak(w, language);
        let reason = oni_library::refusal::said(&Error::Io(ErrorKind::PermissionDenied.into()));
        u.set_message(reason.into());
        u.set_shown(true);
        rig.settle();
        println!("shot {}", rig.shot(&format!("unsaved-{}", language.key())).display());
        // The title starts where the card's content does; the card is centred on the window.
        let left = titles(w, title, 0.0)[0].0.x;
        let right = SMALLEST.0 as f32 - left;
        let keys = ["Keep for Now", "Discard", "Retry"].map(|key| common::the(w, Role::Button, tr(key)));
        println!("{language:?}: {keys:?} in {left} to {right}");
        for (i, key) in keys.iter().enumerate() {
            assert!(key.x + 0.5 >= left && key.x + key.width <= right + 0.5, "{language:?}: key {i} past the card's content, {key:?} in {left} to {right}");
            assert!(i == 0 || keys[i - 1].x + keys[i - 1].width <= key.x, "{language:?}: key {i} over the one before it");
        }
        // Twin: a card of the usual width holds them in English alone.
        let wide: f32 = keys.iter().map(|k| k.width).sum();
        assert_eq!(wide <= USUAL - 2.0 * PADDING, language == Language::English, "{language:?}: {wide} pt of keys");
        u.set_shown(false);
        rig.settle();
    }
}

pub(crate) fn a_refused_save_shows_its_whole_cause_at_the_smallest_window() {
    let Some(app) = crate::panel_bindings::opened("refused-line") else { return };
    let common::App { rig, shell, .. } = &app;
    let w = &shell.window;
    let canvas = w.global::<Canvas>();
    rig.window.set_size(PhysicalSize::new(SMALLEST.0, SMALLEST.1));
    let laid = |line: &str| {
        // A refused write leaves the photo unsaved, so its line ends on nothing else.
        canvas.set_saved(false);
        canvas.set_status(line.into());
        rig.settle();
        let found = titles(w, line, 0.0);
        assert_eq!(found.len(), 1, "the line is shown once: {line}");
        found[0]
    };
    for language in Language::ALL {
        common::speak(w, language);
        rig.settle();
        let kinds = [
            ErrorKind::ResourceBusy,
            ErrorKind::NotFound,
            ErrorKind::PermissionDenied,
            ErrorKind::AlreadyExists,
            ErrorKind::ReadOnlyFilesystem,
            ErrorKind::StorageFull,
            ErrorKind::InvalidFilename,
            ErrorKind::InvalidData,
        ];
        let errors = kinds.into_iter().map(io::Error::from).chain([io::Error::from_raw_os_error(5), io::Error::other("no words")]);
        for error in errors {
            let line = oni_library::refusal::said(&Error::Io(error));
            let (at, wanted) = laid(&line);
            println!("{language:?}: {} characters, {wanted} pt in {} pt: {line}", line.chars().count(), at.width);
            assert!(whole((at, wanted)), "{language:?}: cut at the smallest window: {line}");
        }
        println!("shot {}", rig.shot(&format!("refused-line-{}", language.key())).display());
    }
    // Twin: a sentence that names the settings file before its cause is cut there.
    assert!(!whole(laid("The disk refused the photo's settings file: an item of that name is already there.")));
}

#[cfg(unix)]
pub(crate) fn a_preset_the_disk_refuses_is_told_by_the_notice() {
    use oni_app::fields::Field;
    use oni_app::{Presets, Store, Told};
    use std::os::unix::fs::PermissionsExt;
    let Some(app) = crate::panel_bindings::opened("refused-preset") else { return };
    let common::App { rig, shell, root, .. } = &app;
    let (w, ctl) = (&shell.window, shell.ctl.clone());
    let (store, presets, told) = (w.global::<Store>(), w.global::<Presets>(), w.global::<Told>());
    let shelf = root.support().join("Presets");
    std::fs::create_dir_all(&shelf).unwrap();
    let locked = |locked: bool| std::fs::set_permissions(&shelf, std::fs::Permissions::from_mode(if locked { 0o555 } else { 0o755 })).unwrap();
    store.invoke_step(Field::Exposure.index(), 5);
    rig.settle();
    let status = w.global::<Canvas>().get_status();
    let save = || {
        ctl.act(oni_app::Act::SavePreset);
        rig.pump();
        presets.invoke_form_named("Bright".into());
        presets.invoke_save_confirmed();
        rig.settle();
    };
    locked(true);
    save();
    locked(false);
    assert!(told.get_shown(), "the refusal is told");
    assert_eq!(told.get_title(), "Something Went Wrong");
    assert_eq!(told.get_message(), "The preset cannot be saved: it cannot be written to.");
    assert_eq!(w.global::<Canvas>().get_status(), status, "the editor's line keeps the photo's");
    println!("shot {}", rig.shot("refused-preset").display());
    told.invoke_closed();
    rig.settle();
    // Twin: the folder writable, the preset is saved and nothing is told.
    save();
    assert_eq!(oni_core::presets::files(&shelf).len(), 1);
    assert!(!told.get_shown(), "a preset saved says nothing");
    // Another's preset the disk refuses, by its code or by its file, is told as refused, never as one already held.
    let file = oni_core::presets::files(&shelf).remove(0);
    let sent = root.support().join("sent.json");
    std::fs::rename(&file, &sent).unwrap();
    let code = oni_core::presets::share_code(&oni_core::presets::decode(&std::fs::read(&sent).unwrap()).unwrap()).unwrap();
    let garbage = root.support().join("notes.json");
    std::fs::write(&garbage, b"{}").unwrap();
    let advice = w.global::<oni_app::Advice>();
    let taken_in = |take: &dyn Fn()| {
        take();
        rig.settle();
        let said = (told.get_shown(), told.get_title().to_string(), told.get_message().to_string());
        assert!(!said.0 || !advice.get_shown(), "one notice at a time");
        told.invoke_closed();
        rig.settle();
        said
    };
    let (by_code, by_file) = (|| ctl.adopt_preset_code(&code), || ctl.import_preset_files(&[sent.clone(), garbage.clone()]));
    locked(true);
    let (code_said, file_said) = (taken_in(&by_code), taken_in(&by_file));
    locked(false);
    assert_eq!(code_said, (true, "Something Went Wrong".into(), "The preset cannot be saved: it cannot be written to.".into()));
    let left_out = "One file was left out: it is already in your presets, or it is not a preset.";
    assert_eq!(file_said, (true, "No Preset Imported".into(), format!("One preset could not be saved: it cannot be written to. {left_out}")));
    // Twin: the folder writable, both are taken in, the second already held and said so.
    assert!(!taken_in(&by_code).0 && !advice.get_shown());
    assert!(!taken_in(&by_file).0 && advice.get_shown());
    assert_eq!(oni_core::presets::files(&shelf).len(), 1);
    advice.invoke_closed();
    rig.settle();
    // A file the disk will not give is told as unread, beside the preset it will not keep, each with its own cause.
    let (barred, other) = (root.support().join("barred.json"), root.support().join("other.json"));
    let mut fresh = oni_core::presets::decode(&std::fs::read(&sent).unwrap()).unwrap();
    fresh.settings.print.exposure += 0.5;
    fresh.name = "Other".into();
    std::fs::write(&other, oni_core::presets::encode(&fresh).unwrap()).unwrap();
    std::fs::copy(&sent, &barred).unwrap();
    let bar = |mode| std::fs::set_permissions(&barred, std::fs::Permissions::from_mode(mode)).unwrap();
    bar(0o000);
    let unread = "One file could not be read: ONI is not allowed to read it.";
    assert_eq!(taken_in(&|| ctl.import_preset_files(std::slice::from_ref(&barred))), (true, "No Preset Imported".into(), unread.into()));
    let several = [barred.clone(), barred.clone(), other, garbage.clone()];
    locked(true);
    let said = taken_in(&|| ctl.import_preset_files(&several));
    locked(false);
    let unread = "2 files could not be read: ONI is not allowed to read it.";
    assert_eq!(said, (true, "No Preset Imported".into(), format!("{unread} One preset could not be saved: it cannot be written to. {left_out}")));
    // Twin: readable again, the file is one already held, and nothing is told as unread.
    bar(0o644);
    assert!(!taken_in(&|| ctl.import_preset_files(std::slice::from_ref(&barred))).0 && advice.get_shown());
}
