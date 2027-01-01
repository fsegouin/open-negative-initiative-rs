//! A photo turned or flipped shows so on its tile in the same turn, in the grid and in the column alike, by a key, an
//! undo or a crop pasted on several; the render behind it then lands the same way up, on the disk too.

use oni_app::{Act, Framing, Library};
use slint::{ComponentHandle, Image, Model};
use std::path::Path;
use std::time::{Duration, Instant};

use crate::common;

/// More photos than the previews kept, so a redraw of the first ones decodes them again.
const PHOTOS: usize = 8;
const LIMIT: Duration = Duration::from_secs(60);

/// A picture's sides and its RGBA pixels.
type Pixels = (usize, usize, Vec<[u8; 4]>);

fn pixels(picture: &Image) -> Pixels {
    let held = picture.to_rgba8().expect("a picture");
    (held.width() as usize, held.height() as usize, held.as_slice().iter().map(|p| [p.r, p.g, p.b, p.a]).collect())
}

/// `from` a quarter anticlockwise: its right edge along the top.
fn anticlockwise(from: &Pixels) -> Pixels {
    let (w, h, px) = from;
    (*h, *w, (0..w * h).map(|i| px[(i % h) * w + (w - 1 - i / h)]).collect())
}

fn clockwise(from: &Pixels) -> Pixels {
    (0..3).fold(from.clone(), |p, _| anticlockwise(&p))
}

/// `from` flipped left for right.
fn mirrored(from: &Pixels) -> Pixels {
    let (w, h, px) = from;
    (*w, *h, (0..w * h).map(|i| px[(i / w) * w + (w - 1 - i % w)]).collect())
}

/// The mean step between two pictures, in codes; past any for two of unlike shapes.
fn apart(a: &Pixels, b: &Pixels) -> f64 {
    if (a.0, a.1) != (b.0, b.1) {
        return f64::MAX;
    }
    let steps = a.2.iter().zip(&b.2).flat_map(|(a, b)| (0..3).map(|c| f64::from(a[c].abs_diff(b[c]))));
    steps.sum::<f64>() / (a.2.len() * 3) as f64
}

/// The photo's picture in the grid, then in the column.
fn shown(w: &oni_app::MainWindow, name: &str) -> [Pixels; 2] {
    let tile = oni_app::app::tiles(w).into_iter().find(|t| t.caption == name).expect("its tile");
    let row = w.global::<Library>().get_rows().iter().find(|r| r.kind == 2 && r.title == name).expect("its row");
    [pixels(&tile.picture), pixels(&row.picture)]
}

pub(crate) fn a_turn_shows_on_every_tile_at_once_and_its_render_lands_the_same_way_up() {
    let root = common::Root::new("thumbnail-turn");
    let (folder, support) = (root.scans(), root.support());
    for i in 0..PHOTOS {
        // A light corner on a ramp: no turn nor flip of it is another.
        common::pixels_tiff(&folder.join(format!("P{i}.tif")), 96, 64, |x, y| if x < 32 && y < 20 { [0.9, 0.7, 0.2] } else { [0.1 + x as f32 / 200.0, 0.2, 0.1 + y as f32 / 120.0] });
    }
    common::prepared(&(0..PHOTOS).map(|i| folder.join(format!("P{i}.tif"))).collect::<Vec<_>>());
    let Some(app) = common::launch(root).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    let framing = w.global::<Framing>();
    app.edit_first();
    let landed = || ctl.state.borrow().thumbnails_landed();
    rig.until("every tile drawn", LIMIT, || ctl.state.borrow().loaded() >= PHOTOS);
    // The open photo's own redraw, which its opening asks.
    let quiet = Instant::now();
    rig.until("the tiles at rest", LIMIT, || quiet.elapsed() > oni_app::thumbnails::REFRESH_DELAY + Duration::from_secs(1) && !ctl.state.borrow().drawing());
    let first = shown(w, "P0");
    assert!(first[0].0 > first[0].1, "a landscape photo");

    // Each move on both surfaces, before any other turn of the loop.
    let moved = |what: &str, act: &dyn Fn(), as_made: fn(&Pixels) -> Pixels| {
        let (before, pressed) = (shown(w, "P0"), Instant::now());
        act();
        let took = pressed.elapsed();
        let after = shown(w, "P0");
        for (surface, (before, after)) in ["grid", "column"].into_iter().zip(before.iter().zip(&after)) {
            assert!(*after == as_made(before), "{what}: the {surface}'s tile does not follow, {:.0} codes off", apart(after, &as_made(before)));
        }
        println!("{what}: shown in {:.1} ms", took.as_secs_f64() * 1000.0);
    };
    if std::env::var_os("ONI_MEASURE").is_some() {
        let pressed = Instant::now();
        framing.invoke_act(Act::RotateAnticlockwise);
        for (surface, name) in ["grid", "column"].into_iter().enumerate() {
            rig.until(name, LIMIT, || shown(w, "P0")[surface].0 < shown(w, "P0")[surface].1);
            println!("MEASURED {name}: {:.0} ms", pressed.elapsed().as_secs_f64() * 1000.0);
        }
        return;
    }
    moved("anticlockwise", &|| framing.invoke_act(Act::RotateAnticlockwise), anticlockwise);
    moved("its undo", &|| ctl.act(Act::Undo), clockwise);
    assert!(shown(w, "P0") == first, "undone, the tile is the one it was");
    moved("its redo", &|| ctl.act(Act::Redo), anticlockwise);
    moved("clockwise", &|| framing.invoke_act(Act::RotateClockwise), clockwise);
    moved("clockwise again", &|| framing.invoke_act(Act::RotateClockwise), clockwise);
    moved("a flip", &|| framing.invoke_act(Act::Mirror), mirrored);
    // Twin: the two turns are not one another's.
    assert!(anticlockwise(&first[0]) != clockwise(&first[0]) && apart(&anticlockwise(&first[0]), &clockwise(&first[0])) > 10.0);

    // The render lands the same way up as the tile it replaces, turned once.
    let settled = |what: &str, wanted: &Pixels| {
        let before = landed();
        rig.until(what, LIMIT, || landed() > before && !ctl.state.borrow().drawing());
        for tile in shown(w, "P0") {
            assert!(apart(&tile, wanted) < 6.0, "{what}: {:.1} codes off", apart(&tile, wanted));
        }
    };
    let held = shown(w, "P0")[0].clone();
    settled("the flipped photo's render", &held);
    assert!(apart(&mirrored(&held), &held) > 10.0, "twin: flipped again, the tile is another");

    // A turn made as the last one's render is under way: that render lands under the newer turn.
    framing.invoke_act(Act::RotateClockwise);
    let asked = Instant::now();
    // No pump past the asking, where the render could land.
    while !ctl.state.borrow().drawing() {
        assert!(asked.elapsed() < LIMIT, "the turn's render is never asked");
        rig.pump();
        std::thread::sleep(Duration::from_millis(5));
    }
    moved("a turn under a render", &|| framing.invoke_act(Act::RotateClockwise), clockwise);
    let (held, before) = (shown(w, "P0")[0].clone(), landed());
    rig.until("both turns' renders", LIMIT, || {
        assert!(shown(w, "P0").iter().all(|tile| apart(tile, &held) < 6.0), "a render never shows the older turn");
        landed() >= before + 2 && !ctl.state.borrow().drawing()
    });

    // Turned, then left at once for the next photo: drawn again all the same, on the disk too.
    framing.invoke_act(Act::RotateClockwise);
    let held = shown(w, "P0")[0].clone();
    let before = landed();
    let next = oni_app::app::tiles(w).iter().find(|t| t.caption == "P1").map(|t| t.index).expect("P1's tile");
    w.global::<Library>().invoke_tile_opened(next);
    let on_disk = |name: &str| {
        let print = ctl.state.borrow().fingerprint(&oni_library::paths::canonical(&folder_of(&app).join(name)))?.to_string();
        let (rgba, wide, high) = oni_app::thumbnails::load(&support, &print, oni_app::display::Screen::Srgb)?;
        Some((wide, high, rgba.chunks_exact(4).map(|p| [p[0], p[1], p[2], p[3]]).collect::<Vec<_>>()))
    };
    rig.until("the photo left drawn again", LIMIT, || landed() > before && on_disk("P0.tif").is_some_and(|p| apart(&p, &held) < 6.0));

    // A crop pasted on two others from the gallery's picks, the redraws held back: their tiles follow at once.
    rig.until("P1 open", LIMIT, || ctl.state.borrow().open_path().is_some_and(|p| p.ends_with("P1.tif")) && ctl.state.borrow().placed().is_some());
    rig.settle();
    framing.invoke_act(Act::RotateAnticlockwise);
    ctl.act(Act::CopyFraming);
    let lib = w.global::<Library>();
    let at = |name: &str| oni_app::app::tiles(w).iter().find(|t| t.caption == name).map(|t| t.index).expect("its tile");
    ctl.act(Act::ToggleMode);
    std::thread::sleep(oni_app::system::double_click() + Duration::from_millis(50));
    lib.invoke_tile_clicked(at("P2"), false, false);
    lib.invoke_tile_clicked(at("P3"), true, false);
    rig.settle();
    let upright = [shown(w, "P2"), shown(w, "P3")];
    let redraws = oni_app::decode_gate::hold_for_roll();
    let all = |turned: &dyn Fn(&Pixels) -> Pixels| ["P2", "P3"].iter().zip(&upright).all(|(name, was)| shown(w, name).iter().zip(was).all(|(now, was)| *now == turned(was)));
    ctl.act(Act::PasteFraming);
    rig.until("the crop pasted on both tiles", Duration::from_secs(10), || all(&anticlockwise));
    ctl.act(Act::Undo);
    rig.until("both upright again", Duration::from_secs(10), || all(&Pixels::clone));
    ctl.act(Act::Redo);
    rig.until("both turned again", Duration::from_secs(10), || all(&anticlockwise));
    // Let go by memory, both are read back from files older than the turn.
    ctl.state.borrow_mut().forget_tiles();
    lib.invoke_resized(900.0, 700.0);
    let read = || oni_app::app::tiles(w).iter().all(|t| t.picture.size().width > 0) && lib.get_rows().iter().filter(|r| r.kind == 2).all(|r| r.picture.size().width > 0);
    rig.until("both read back turned", Duration::from_secs(10), || {
        read() && ["P2", "P3"].iter().zip(&upright).all(|(name, was)| shown(w, name).iter().zip(was).all(|(now, was)| apart(now, &anticlockwise(was)) < 6.0))
    });
    drop(redraws);
    rig.until("their renders", LIMIT, || !ctl.state.borrow().drawing());
    for (name, was) in ["P2", "P3"].iter().zip(&upright) {
        assert!(shown(w, name).iter().zip(was).all(|(now, was)| apart(now, &anticlockwise(was)) < 6.0), "{name}'s render lands turned");
    }

    // A quit before the redraw leaves no tile of the older turn: the next launch draws it.
    lib.invoke_tile_opened(at("P0"));
    rig.until("P0 open", LIMIT, || ctl.state.borrow().open_path().is_some_and(|p| p.ends_with("P0.tif")));
    rig.until("the tiles at rest", LIMIT, || !ctl.state.borrow().drawing());
    assert!(on_disk("P0.tif").is_some());
    framing.invoke_act(Act::RotateClockwise);
    ctl.quit_asked(|_| {});
    let _ = shell.last_writes();
    rig.until("the older tile gone", Duration::from_secs(10), || on_disk("P0.tif").is_none());
    assert!(on_disk("P4.tif").is_some(), "twin: a photo at rest keeps its own");
}

fn folder_of(app: &common::App) -> std::path::PathBuf {
    let scans: &Path = &app.root.scans();
    scans.to_path_buf()
}
