//! Opening a photo from the gallery on the headless window, its clock held still: the tile's picture flies and the
//! screen's own photo shows only once it has landed in the editor; a photo of a roll never prepared lifts no tile. Then
//! the flights to and from the export, each ended by its own landing or by its screen being left.

use oni_app::{Act, Flight, FlightRoute, Library, Motion, Preparing, Told};
use slint::ComponentHandle;
use std::time::Duration;

use crate::common;

const STEPS: [u64; 6] = [0, 80, 160, 260, 420, 1000];

/// Four photos in the gallery, their thumbnails shown and the double click's interval waited out; none without a GPU.
fn gallery(require_roll: bool, name: &str) -> Option<common::App> {
    let root = common::Root::new(name);
    let folder = root.scans();
    for (file, tone) in [("A.tif", 0.8), ("B.tif", 0.6), ("C.tif", 0.5), ("D.tif", 0.4)] {
        common::graded_tiff(&folder.join(file), 600, 400, tone);
    }
    let app = common::launch(root).with(|o| o.require_roll = require_roll).show()?;
    let (rig, lib) = (&app.rig, app.shell.window.global::<Library>());
    app.read(&folder);
    rig.until("the thumbnails", Duration::from_secs(60), || {
        rig.pump();
        slint::Model::iter(&lib.get_tiles()).all(|t| t.picture.size().width > 0)
    });
    rig.settle();
    std::thread::sleep(oni_app::system::double_click() + Duration::from_millis(50));
    Some(app)
}

/// The second tile double-clicked, the clock held: it lifts as its photo's reads land.
fn double_clicked(app: &common::App) {
    let lib = app.shell.window.global::<Library>();
    app.rig.freeze();
    lib.invoke_tile_clicked(1, false, false);
    lib.invoke_tile_clicked(1, false, false);
    app.rig.pump();
}

fn opened(require_roll: bool, name: &str) {
    let Some(app) = gallery(require_roll, name) else { return };
    let common::App { rig, shell, .. } = &app;
    let w = &shell.window;
    let flight = w.global::<Flight>();
    double_clicked(&app);
    // A roll never prepared opens nothing: no tile lifts, the notice says why, and Prepare stays shut.
    if require_roll {
        rig.thaw();
        assert!(!flight.get_flying() && w.global::<Told>().get_shown() && !w.global::<Preparing>().get_shown(), "{name}: nothing flies");
        return;
    }
    assert!(flight.get_flying(), "{name}: the tile lifts off the grid");
    let mut at = 0;
    for step in STEPS {
        rig.advance(Duration::from_millis(step - at));
        at = step;
        rig.shot(&format!("{name}-{step:03}"));
    }
    rig.thaw();
    assert!(!flight.get_flying(), "{name}: landed once its pace has run");
}

pub(crate) fn the_photo_opened_in_the_editor_shows_once_the_tile_has_landed() {
    opened(false, "open-editor");
}

/// Twin of the editor's: the same double click on a roll never prepared lifts nothing.
pub(crate) fn a_photo_of_a_roll_never_prepared_lifts_no_tile() {
    opened(true, "open-unprepared");
}

/// The window drawing nothing until the flight's whole pace has run, as one held up or covered does, still lands it.
pub(crate) fn a_flight_first_drawn_past_its_pace_lands() {
    let Some(app) = gallery(false, "open-late") else { return };
    let (rig, flight) = (&app.rig, app.shell.window.global::<Flight>());
    double_clicked(&app);
    assert!(flight.get_canvas_covered(), "twin: on its way, the tile's picture covers the canvas");
    rig.advance(Duration::from_millis(1000));
    rig.drawn();
    rig.advance(Duration::from_millis(16));
    let (flying, covered) = (flight.get_flying(), flight.get_canvas_covered());
    rig.thaw();
    assert!(!flying && !covered, "the thumbnail stays over the photo: flying {flying}, covering {covered}");
}

/// The second photo open in the editor and rendered, no flight under way.
fn in_the_editor(name: &str) -> Option<common::App> {
    let app = gallery(false, name)?;
    double_clicked(&app);
    app.rig.thaw();
    let ctl = &app.shell.ctl;
    app.rig.until("B rendered", Duration::from_secs(120), || ctl.state.borrow().renders() >= 1);
    app.rig.settle();
    assert!(!app.shell.window.global::<Flight>().get_flying(), "{name}: at rest in the editor");
    Some(app)
}

/// The export asked for, the clock held: the photo moves onto a preview not laid yet.
fn exporting(app: &common::App) {
    let flight = app.shell.window.global::<Flight>();
    app.rig.freeze();
    app.shell.ctl.act(Act::Export);
    // The flight's pace begins with the loop's next turn.
    app.rig.pump();
    assert!(flight.get_flying() && flight.get_route() == FlightRoute::IntoExport, "the photo moves onto the export's preview");
}

pub(crate) fn an_export_left_before_its_preview_is_laid_leaves_nothing_over_the_editor() {
    let Some(app) = in_the_editor("export-left") else { return };
    let (rig, flight) = (&app.rig, app.shell.window.global::<Flight>());
    exporting(&app);
    assert_eq!(flight.get_slot().width, 0.0, "twin: the preview has no place yet, so nothing flies back from it");
    app.shell.ctl.leave_export();
    rig.advance(Duration::from_millis(1000));
    rig.drawn();
    rig.advance(Duration::from_millis(16));
    let flying = flight.get_flying();
    rig.thaw();
    assert!(!flying, "the photo bound for the export stays over the editor");
}

pub(crate) fn a_flight_out_of_the_export_outlives_the_fade_it_cuts_and_the_next_one_waits_for_its_own_preview() {
    let Some(app) = in_the_editor("export-again") else { return };
    let (rig, w) = (&app.rig, &app.shell.window);
    let (flight, quick) = (w.global::<Flight>(), Duration::from_millis(w.global::<Motion>().get_quick() as u64));
    exporting(&app);
    rig.advance(Duration::from_millis(1000));
    let start = std::time::Instant::now();
    while !flight.get_landing() {
        assert!(start.elapsed() < Duration::from_secs(60), "the preview never landed");
        rig.drawn();
        rig.pump();
        std::thread::sleep(Duration::from_millis(5));
    }
    // Left as the photo fades over the preview: the fade's end comes due with the flight back on its way.
    app.shell.ctl.leave_export();
    rig.advance(quick);
    rig.advance(quick);
    assert!(flight.get_flying() && flight.get_route() == FlightRoute::OutOfExport, "the fade ended the flight back");
    rig.advance(Duration::from_millis(1000));
    assert!(!flight.get_flying(), "twin: its own pace ends it");
    rig.thaw();
    rig.settle();

    // Again, no frame drawn past the pace: the preview of the export before is no landing.
    exporting(&app);
    rig.advance(Duration::from_millis(1000));
    let (flying, landing) = (flight.get_flying(), flight.get_landing());
    rig.thaw();
    assert!(flying && !landing, "the photo fades over a preview not there yet: flying {flying}, landing {landing}");
    rig.until("the second preview", Duration::from_secs(60), || {
        rig.drawn();
        !flight.get_flying()
    });
}
