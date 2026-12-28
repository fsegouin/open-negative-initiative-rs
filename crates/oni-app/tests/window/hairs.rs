//! Hair, as a hand uses it on a roll with no film base: a click follows a hair and changes nothing, a further one carries
//! it on over its faint end, Repair gives its light back, and an undo and its row's key each take the repair away.

use i_slint_backend_testing::AccessibleRole as Role;
use oni_app::{Act, Canvas, Library, Scratches};
use oni_fixtures::hair::{Film, film, hair, off};
use oni_settings::cg::Rect;
use oni_settings::frame::Geometry;
use oni_settings::sidecar::{self, WriteOptions};
use oni_settings::{ConversionMode, PipelineSettings, SourceEncoding};
use slint::{ComponentHandle, Model};
use std::path::Path;
use std::time::Duration;

use crate::common;
use crate::scratches::negative;

pub(crate) const SIZE: (usize, usize) = (1500, 800);
pub(crate) const LIMIT: Duration = Duration::from_secs(60);

pub(crate) fn write(film: &Film, path: &Path) {
    let pixels: Vec<u16> = film.log.iter().flat_map(|v| v.map(|v| (v.exp() * 65535.0).round() as u16)).collect();
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let file = std::fs::File::create(path).unwrap();
    tiff::encoder::TiffEncoder::new(file).unwrap().write_image::<tiff::encoder::colortype::RGB16>(SIZE.0 as u32, SIZE.1 as u32, &pixels).unwrap();
}

fn slide() -> PipelineSettings {
    PipelineSettings { source_encoding: Some(SourceEncoding::Linear), ..PipelineSettings::rest(ConversionMode::Positive, false) }
}

pub(crate) fn a_click_follows_a_hair_with_no_film_base_a_second_carries_it_on_and_repair_gives_its_light_back() {
    let root = common::Root::new("hairs");
    let (folder, caches) = (root.scans(), root.caches());
    let (clean, path) = (film(SIZE, 31), hair((560.0, 330.0), 0.4));
    let straight: Vec<(f64, f64)> = (0..900).map(f64::from).map(|x| (300.0 + x, 180.0 + 0.4 * x)).collect();
    // A: strong, then faint past two thirds. B, a slide: dense about its middle. C: dense all along. D: a faint straight line.
    let films = [
        clean.under(&path, |s| if s < 0.66 { 0.45 } else { 0.11 }),
        clean.under(&path, |s| if (0.45..0.6).contains(&s) { 3.5 } else { 0.45 }),
        clean.under(&path, |_| 3.5),
        clean.under(&straight, |_| 0.08),
    ];
    let framed = PipelineSettings { geometry: Geometry { crop: Rect::new(0.1, 0.1, 0.8, 0.8), ..Geometry::default() }, ..negative(None) };
    for ((name, film), settings) in ["A.tif", "B.tif", "C.tif", "D.tif"].iter().zip(&films).zip([framed, slide(), slide(), negative(None)]) {
        write(film, &folder.join(name));
        sidecar::write(&settings, &folder.join(name), WriteOptions::default()).unwrap();
    }
    // SAFETY: set before any thread of this process reads it; the patches land in the check's own folder.
    unsafe { std::env::set_var("ONI_CACHES", &caches) };
    let Some(app) = common::launch(root).show() else { return };
    app.lays_patches();
    let common::App { rig, shell, .. } = &app;
    let ctl = shell.ctl.clone();
    let w = &shell.window;
    let (lib, c, t) = (w.global::<Library>(), w.global::<Canvas>(), w.global::<Scratches>());
    app.read(&folder);
    let open = |tile: i32| {
        lib.invoke_tile_clicked(tile, false, false);
        lib.invoke_tile_clicked(tile, false, false);
        rig.until("the photo on the canvas", Duration::from_secs(120), || ctl.state.borrow().placed().is_some());
        rig.settle();
        ctl.act(Act::Scratches);
        rig.settle();
    };
    let saved = || ctl.state.borrow().store().settings().clone();
    let corner = (w.global::<oni_app::Flight>().get_canvas_x(), w.global::<oni_app::Flight>().get_canvas_y());
    let click = |(x, y): (f64, f64)| {
        let (px, py, pw, ph) = (c.get_picture_x(), c.get_picture_y(), c.get_picture_width(), c.get_picture_height());
        common::click(rig, w, (corner.0 + px + pw * ((x + 0.5) / SIZE.0 as f64) as f32, corner.1 + py + ph * ((y + 0.5) / SIZE.1 as f64) as f32));
        let began = std::time::Instant::now();
        rig.until("the search", LIMIT, || !t.get_note().starts_with("Looking"));
        println!("answered in {:?}: {}", began.elapsed(), t.get_note());
    };
    let press = |name: &str| common::click(rig, w, common::the(w, Role::Button, name).middle());
    let made = || t.get_rows().iter().all(|r| !r.pending && !r.failed);
    // How far the photo shown stands on the hair from the film 9 rows off it, in levels.
    let line = || {
        let shown = c.get_frame().to_rgba8().expect("a photo on the canvas");
        let (wide, scale) = (shown.width() as usize, f64::from(shown.width()) / SIZE.0 as f64);
        let at = |p: &(f64, f64), by: f64| f64::from(shown.as_slice()[((p.1 + 0.5 + by) * scale) as usize * wide + ((p.0 + 0.5) * scale) as usize].g);
        let on = &path[10..180];
        (on.iter().map(|p| at(p, 0.0) - (at(p, -9.0) + at(p, 9.0)) / 2.0).sum::<f64>() / on.len() as f64).abs()
    };

    open(0);
    // The tool opens on Scratch, which asks for a clear film here; Hair asks for none.
    assert!(t.get_kind() == 0 && t.get_film_asked() && t.get_note().contains("clear film"), "{}", t.get_note());
    common::click(rig, w, common::the(w, Role::Tab, "Hair").middle());
    rig.settle();
    assert!(t.get_kind() == 1 && !t.get_film_asked() && t.get_note() == "Click a hair or a fine line on the photo.", "{}", t.get_note());
    println!("shot {}", rig.shot("hairs_open").display());
    let before = saved();

    click((path[150].0, path[150].1 + 160.0));
    assert!(t.get_note().starts_with("No hair") && !t.get_found() && c.get_scratch_lines().is_empty(), "{}", t.get_note());
    click((path[100].0 + 3.0, path[100].1 - 2.0));
    assert!(t.get_found() && !c.get_scratch_lines().is_empty() && saved() == before, "{}", t.get_note());
    println!("shot {}", rig.shot("hairs_followed").display());
    let first = c.get_scratch_lines();
    // Nothing joins a click on bare film to it: it stays, and the tool says so.
    click((path[290].0 - 60.0, path[290].1 - 230.0));
    assert!(t.get_found() && c.get_scratch_lines() == first && t.get_note().starts_with("Nothing joins"), "{}", t.get_note());
    click(path[285]);
    assert!(t.get_found() && c.get_scratch_lines().len() > first.len(), "{}", t.get_note());
    println!("shot {}", rig.shot("hairs_carried_on").display());
    rig.settle();
    let dark = line();
    assert!(saved() == before && dark > 15.0, "nothing changes until Repair: {dark}");

    press("REPAIR");
    rig.until("its patches", LIMIT, || t.get_rows().row_count() == 1 && made());
    rig.until("the repair on the photo", LIMIT, || line() < dark / 4.0);
    let kept = saved().scratches;
    assert!(kept[0].hair && kept[0].base == [0.0; 3] && saved().clear_film.is_none());
    let laid: Vec<(f64, f64)> = kept[0].path.iter().map(|p| (p.x * SIZE.0 as f64 - 0.5, p.y * SIZE.1 as f64 - 0.5)).collect();
    let (strays, short) = (off(&laid, &path).into_iter().fold(0.0, f64::max), off(&path[285..286], &laid)[0]);
    assert!(strays < 5.0 && short < 12.0, "{strays:.1} off it, {short:.1} short of the click");
    assert_eq!(t.get_rows().row_data(0).unwrap().label, "Hair 1");
    t.invoke_shown(0);
    rig.settle();
    println!("shot {}", rig.shot("hairs_repaired").display());
    t.invoke_shown(-1);
    click(path[100]);
    assert!(t.get_note().contains("already") && !t.get_found(), "{}", t.get_note());

    ctl.act(Act::Undo);
    assert!(saved() == before && t.get_rows().row_count() == 0);
    rig.until("the hair back", LIMIT, || line() > dark * 0.8);
    // Followed again, then brought back by a redo: Repair lays it once.
    click(path[100]);
    assert!(t.get_found(), "{}", t.get_note());
    ctl.act(Act::Redo);
    rig.until("the repair again", LIMIT, || made() && line() < dark / 4.0);
    press("REPAIR");
    assert!(saved().scratches == kept && t.get_note().contains("already"), "{}", t.get_note());
    t.invoke_remove(0);
    assert!(saved().scratches.is_empty());
    rig.until("the hair back once its repair is removed", LIMIT, || line() > dark * 0.8);
    ctl.act(Act::Undo);
    rig.until("its repair on the disk", LIMIT, || sidecar::read(&folder.join("A.tif"), false).unwrap().settings.scratches == kept);
    rig.until("the disk at rest", LIMIT, || !ctl.state.borrow().store().deferring());

    // On a slide, Hair still picked: the dense part is told before the repair and after it, and left.
    let next = |tile| {
        ctl.act(Act::ToggleMode);
        std::thread::sleep(oni_app::system::double_click() + Duration::from_millis(50));
        open(tile);
        assert_eq!(t.get_kind(), 1, "the side picked stays");
    };
    next(1);
    click(path[60]);
    if !t.get_note().starts_with("Part of this hair") {
        click(path[270]);
    }
    assert!(t.get_found() && t.get_note().contains("De-dust"), "{}", t.get_note());
    println!("shot {}", rig.shot("hairs_dense_part").display());
    press("REPAIR");
    rig.until("the slide's patches", LIMIT, || t.get_rows().row_count() == 1 && made());
    assert!(t.get_note().contains("still there") && t.get_note().contains("De-dust"), "{}", t.get_note());
    ctl.act(Act::Undo);
    assert_eq!(t.get_note(), "Click a hair or a fine line on the photo.", "undone, nothing is left of it");
    // Dense all along, nothing can be given back: no repair is offered.
    next(2);
    click(path[150]);
    assert!(!t.get_found() && t.get_note().contains("too dense") && saved().scratches.is_empty(), "{}", t.get_note());

    // One click takes a faint straight line whole; its repair is laid, undone, redone and deleted as a hair's.
    next(3);
    click((straight[450].0, straight[450].1 + 4.0));
    assert!(t.get_found() && saved().scratches.is_empty(), "{}", t.get_note());
    println!("shot {}", rig.shot("hairs_straight").display());
    press("REPAIR");
    rig.until("the line's patches", LIMIT, || t.get_rows().row_count() == 1 && made());
    let kept = saved().scratches;
    let laid: Vec<(f64, f64)> = kept[0].path.iter().map(|p| (p.x * SIZE.0 as f64 - 0.5, p.y * SIZE.1 as f64 - 0.5)).collect();
    let (strays, ends) = (off(&laid, &straight).into_iter().fold(0.0, f64::max), [2, 897].map(|i| off(&straight[i..=i], &laid)[0]));
    assert!(kept[0].hair && strays < 30.0 && ends.iter().all(|end| *end < 30.0), "{strays:.1} off it, {ends:?} short");
    click(straight[200]);
    assert!(t.get_note().contains("already") && !t.get_found(), "{}", t.get_note());
    ctl.act(Act::Undo);
    assert!(saved().scratches.is_empty() && t.get_rows().row_count() == 0);
    ctl.act(Act::Redo);
    rig.until("the line's repair again", LIMIT, || saved().scratches == kept && made());
    t.invoke_remove(0);
    assert!(saved().scratches.is_empty() && t.get_rows().row_count() == 0);

    next(1);
    // Back on Scratch, a slide's scratches are refused as before.
    common::click(rig, w, common::the(w, Role::Tab, "Scratch").middle());
    rig.settle();
    assert!(t.get_kind() == 0 && t.get_note().contains("scanned negatives"), "{}", t.get_note());
}
