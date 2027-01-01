//! The one place bar keys, menu items and shortcuts meet: `act`, and what the app keeps for the next launch.

use super::*;

/// What a close asked, which says what its Quit Anyway lets go.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Quit {
    /// The writes a silent disk or a refusal holds: the app ends without them.
    Writes,
    /// The export and the scan under way: they stop, and the close goes on to its writes.
    Work,
}

impl Ctl {
    // MARK: - Gestures

    /// Bar keys, menu items and shortcuts meet here.
    pub fn act(self: &Rc<Self>, action: Act) {
        let Some(w) = self.window() else { return };
        let app = w.global::<App>();
        // Export and Prepare the Roll hide the info sidebar as the editor does, its typing kept.
        if matches!(action, Act::Export | Act::PrepareRoll) && app.get_gallery() {
            self.commit_info_drafts();
        }
        match action {
            Act::Undo | Act::Redo => self.history_step(action == Act::Undo),
            Act::PrepareRoll => self.prepare_roll(),
            Act::LeaveRoll => self.leave_roll(),
            Act::ToggleMode if self.state.borrow().prepare.shown => {}
            Act::Reset => self.reset_all(),
            Act::Export => self.export_act(),
            Act::ToggleMode => self.toggle_mode(),
            Act::HidePanel => app.set_panel_hidden(!app.get_panel_hidden()),
            Act::HideLibrary => app.set_library_hidden(!app.get_library_hidden()),
            Act::History => {
                let historic = w.global::<oni_ui::Historic>();
                historic.set_shown(!historic.get_shown());
            }
            Act::Smaller | Act::Larger if app.get_gallery() => {
                let by = if action == Act::Larger { 1 } else { -1 };
                let columns = gallery::column_step(self.state.borrow().columns, by);
                self.state.borrow_mut().columns = columns;
                self.remember(preferences::GALLERY_COLUMNS, columns.into());
                self.relayout();
            }
            Act::Smaller | Act::Larger => self.step_zoom(if action == Act::Larger { 1 } else { -1 }),
            Act::Fit => self.navigate(|v, _, _| v.fit()),
            Act::Compare if !app.get_gallery() && self.state.borrow().frame.is_some() => self.toggle_compare(),
            Act::Zones => self.toggle_zones(),
            Act::ScreenGamut => {
                self.toggle_screen_gamut();
                self.gamut_kept();
                self.publish_settings();
            }
            Act::BiggerBrush | Act::SmallerBrush if self.painting() => {
                // Four pixels a key, inside the brush's range.
                let by = if action == Act::BiggerBrush { 4.0 } else { -4.0 };
                let (low, high) = oni_settings::frame::Correction::RADIUS_RANGE;
                {
                    let mut s = self.state.borrow_mut();
                    s.brush = (f64::from(s.brush) + by).clamp(low, high) as f32;
                }
                self.keep_brush();
                self.publish_dedust();
            }
            Act::BiggerBrush | Act::SmallerBrush => {}
            Act::Correction if self.state.borrow().frame.is_some() && !self.together_shown() => self.toggle_tool(crate::PanelTab::Dedust),
            Act::Scratches if self.state.borrow().frame.is_some() && !self.together_shown() => self.toggle_tool(crate::PanelTab::Scratches),
            Act::Framing if self.state.borrow().frame.is_some() && !self.together_shown() => self.toggle_tool(crate::PanelTab::Crop),
            Act::CancelTool => {
                self.cancel_frame_tools();
            }
            Act::Mirror => self.framing_act(action),
            Act::ToggleSound => {
                let muted = !self.state.borrow().muted;
                self.state.borrow_mut().muted = muted;
                self.remember(preferences::SOUND_MUTED, muted.into());
                self.publish_settings();
            }
            Act::FullDecode => {
                let whole = !crate::render::FULL_DECODE.load(std::sync::atomic::Ordering::Relaxed);
                crate::render::FULL_DECODE.store(whole, std::sync::atomic::Ordering::Relaxed);
                self.remember(preferences::FULL_DECODE, whole.into());
                self.publish_settings();
            }
            Act::KeepZoom => {
                let keep = !crate::viewport::KEEP_ZOOM.load(std::sync::atomic::Ordering::Relaxed);
                crate::viewport::KEEP_ZOOM.store(keep, std::sync::atomic::Ordering::Relaxed);
                self.remember(preferences::KEEP_ZOOM, keep.into());
                self.publish_settings();
            }
            Act::FiltrationCmy => {
                let cmy = !self.state.borrow().preferences.filtration_cmy();
                self.remember(preferences::FILTRATION_CMY, cmy.into());
                self.publish_settings();
                self.publish_mode();
            }
            Act::ShareInvite => {
                let hidden = self.state.borrow().preferences.export_invite();
                self.remember(preferences::EXPORT_INVITE_HIDDEN, hidden.into());
                self.publish_settings();
            }
            Act::AutoWhitePointAfterPrepare => {
                let on = !self.state.borrow().preferences.auto_modes().white;
                self.remember(preferences::AUTO_WHITE_POINT, on.into());
                self.rest_on_auto_modes();
            }
            Act::WholeRollAfterPrepare => {
                let whole = !self.state.borrow().preferences.whole_roll_after_prepare();
                self.remember(preferences::WHOLE_ROLL_AFTER_PREPARE, whole.into());
                self.publish_settings();
            }
            Act::CycleFilter => self.cycle_filter(),
            Act::ShowSelected => self.show_selected(),
            Act::Copy => self.copy_settings(),
            Act::Paste => self.paste(),
            Act::PasteToRoll => self.paste_to_roll(),
            Act::CopyFraming => {
                self.state.borrow_mut().store.copy_framing();
                self.board_out(crate::pasteboard::FRAMING);
                self.publish_framing();
            }
            Act::PasteFraming | Act::PasteFramingToRoll => self.paste_framing(action == Act::PasteFramingToRoll),
            Act::Remove => self.move_to_trash(),
            Act::Restore => {
                let picked: Vec<String> = {
                    let s = self.state.borrow();
                    s.order.iter().filter(|p| s.trash_picks.selection.contains(*p)).cloned().collect()
                };
                self.restore(&picked);
            }
            Act::NewRoll if app.get_gallery() => self.new_roll(),
            Act::NewProject => self.new_project_from_targets(),
            Act::SelectAll => self.select_roll(),
            Act::ResetToDefault if app.get_gallery() => self.ask_reset_to_default(),
            Act::Ungroup => self.ungroup(),
            Act::Open | Act::AddFolder => self.pick(),
            Act::Refresh => self.refresh(),
            Act::AutoBalance => self.auto_balance(oni_core::balance::Auto::Neutral),
            // The gallery's roll: the editor's film drops its menu under its key.
            Act::SelectRollType => {
                if app.get_gallery() {
                    self.select_roll_type();
                }
            }
            Act::SavePreset => self.save_preset(),
            Act::EditPresets => self.edit_presets(None),
            Act::ImportPresets => self.import_presets(),
            Act::PastePresetCode => self.paste_preset_code(),
            Act::ShowPresets => self.show_presets_folder(),
            Act::Console => self.open_console(),
            Act::Manual => self.open_manual(&crate::manual::home()),
            Act::Welcome => {
                self.replay_welcome();
            }
            Act::WhatsNew => {
                self.show_whats_new_again();
                self.replay_welcome();
            }
            Act::Report => self.open_report(),
            Act::Wrapped => self.show_wrapped(super::year::told_year(oni_library::wrapped::today())),
            Act::PairPhone => self.pair_phone(),
            Act::ScanFilm => self.scan_film(),
            Act::Settings => self.open_settings(),
            Act::CloseSettings => self.close_settings(),
            Act::ClosePairing => self.close_pairing(),
            Act::ForgetPhones => self.forget_phones(),
            Act::MedalNone => self.label(Medal::None),
            Act::MedalGold => self.label(Medal::Gold),
            Act::MedalSilver => self.label(Medal::Silver),
            Act::MedalBronze => self.label(Medal::Bronze),
            Act::RotateAnticlockwise | Act::RotateClockwise | Act::MirrorVertically | Act::ResetCrop => self.framing_act(action),
            Act::WindowArm | Act::WindowCopy | Act::WindowPaste | Act::WindowReset => self.framing_act(action),
            // A gesture its moment does not allow.
            Act::Compare | Act::Correction | Act::Scratches | Act::Framing | Act::NewRoll | Act::ResetToDefault => {}
        }
        self.publish_bar();
    }

    /// A preference written for the next launch; a failed write is said, the session going on.
    pub(super) fn remember(&self, key: &str, value: serde_json::Value) {
        let written = self.state.borrow_mut().preferences.set(key, value);
        if let Err(e) = written {
            self.say(&tr!("The preference cannot be kept: {e}", e = oni_library::refusal::cause_alone(&e)));
        }
    }

    /// An export or a scan under way asks first, then the sidecars are written before the window goes; a write that fails asks,
    /// Cancel keeping the app open to free space or reconnect the volume.
    pub(super) fn close_requested(self: &Rc<Self>) -> slint::CloseRequestResponse {
        let _flow = oni_settings::waits::flow("close");
        // A roll in preparation keeps its current step, which otherwise only a step change writes.
        self.flush_drafts();
        if self.state.borrow().quitting {
            return slint::CloseRequestResponse::HideWindow;
        }
        // The work's question waits on no write, so no disk, silent or slow, holds it back.
        if self.quit_working() == slint::CloseRequestResponse::KeepWindowShown {
            return slint::CloseRequestResponse::KeepWindowShown;
        }
        self.close_written()
    }

    /// The hand's answer to a close's question: Quit Anyway lets go what it asked of, Cancel keeps the app open.
    pub(super) fn close_answered(self: &Rc<Self>, asked: Quit, go: bool) {
        if !go || asked == Quit::Writes {
            return self.quit_answered(go);
        }
        self.stop_job();
        self.scan_stopped();
        if self.close_written() == slint::CloseRequestResponse::HideWindow {
            self.ends();
        }
    }

    /// The close past the work under way: every write posted lands or is refused first, the window live meanwhile, but on a
    /// disk that does not answer.
    fn close_written(self: &Rc<Self>) -> slint::CloseRequestResponse {
        let failure = self.state.borrow_mut().store.flush();
        if failure.is_none() && self.writes_left(opening::UNANSWERED) {
            self.close_waits(opening::UNANSWERED);
            return slint::CloseRequestResponse::KeepWindowShown;
        }
        self.close_decided(failure)
    }

    /// The close asked, every write answered but on a disk that does not: writes waiting on one ask to wait or lose them,
    /// a refused write asks to lose its photos' edits, each photo named.
    pub(super) fn close_decided(self: &Rc<Self>, failure: Option<String>) -> slint::CloseRequestResponse {
        if let Some(silent) = self.silent_waiting() {
            // Cancel waits for every write, the window live, and the app ends once they land.
            self.close_waits(std::time::Duration::MAX);
            let then = tr("Quit Anyway loses them. Cancel waits for the disk: ONI quits as soon as they are written.");
            self.ask(tr("A disk is not answering"), &format!("{silent}\n\n{then}"), tr("Quit Anyway"), false, Pending::Quit(Quit::Writes));
            return slint::CloseRequestResponse::KeepWindowShown;
        }
        self.close_ends();
        let failure = failure.or_else(|| self.state.borrow().store.refused().map(str::to_owned));
        let failure = failure.map(|message| self.open_absence(message));
        let (kept, mut lost): (Option<String>, Vec<String>) = {
            let unsaved = self.state.borrow().store.unsaved();
            (unsaved.first().map(|u| u.message.clone()), unsaved.into_iter().map(|u| u.path).collect())
        };
        // The open photo's own refusal loses its edits too.
        let open = failure.as_ref().and_then(|_| self.state.borrow().store.path().map(str::to_owned));
        lost.extend(open.filter(|p| !lost.contains(p)));
        let Some(message) = failure.or(kept) else { return self.quit_working() };
        let then = tr!("Quitting now loses the latest settings of {photos}.", photos = opening::photos_named(lost.iter().map(String::as_str)));
        let cancel = tr("Cancel to keep the app open and fix the problem \u{2014} for instance by freeing space or reconnecting the volume the originals live on.");
        let said = format!("{message}\n\n{then} {cancel}");
        self.ask(tr("Your latest settings could not be saved"), &said, tr("Quit Anyway"), false, Pending::Quit(Quit::Writes));
        slint::CloseRequestResponse::KeepWindowShown
    }

    /// The export and the scan under way and not stopped ask before quitting, what is left of them not done: the close's
    /// first question, and its last for one begun while the close waited.
    fn quit_working(self: &Rc<Self>) -> slint::CloseRequestResponse {
        let Some((title, message)) = cut_short(self.export_under_way(), self.scan_under_way()) else {
            return slint::CloseRequestResponse::HideWindow;
        };
        self.ask(title, &message, tr("Quit Anyway"), false, Pending::Quit(Quit::Work));
        slint::CloseRequestResponse::KeepWindowShown
    }

    /// The photos written and those asked of an export under way and not stopped.
    pub(super) fn export_under_way(&self) -> Option<(usize, usize)> {
        let c = self.export.borrow();
        let stopping = c.job.as_ref().is_some_and(|j| j.stopping);
        (c.exporting && !stopping).then(|| (c.progress, c.job.as_ref().map_or(0, |j| j.names.len())))
    }
}

/// What quitting now would leave undone, its title and its words: the export and the scan under way, each with what
/// is done and what was asked.
fn cut_short(export: Option<(usize, usize)>, scan: Option<(usize, usize)>) -> Option<(&'static str, String)> {
    let title = match (export, scan) {
        (None, None) => return None,
        (Some(_), None) => tr("An export is under way"),
        (None, Some(_)) => tr("A scan is under way"),
        (Some(_), Some(_)) => tr("An export and a scan are under way"),
    };
    let export = export.map(|(done, total)| {
        tr!("{done} of {total} photos are written. Quitting now stops the export, and the photos left are not written.", done = done, total = total)
    });
    let scan = scan.map(|(done, total)| {
        tr!("{done} of {total} frames are saved. Quitting now stops the scan, and the frames left are not scanned.", done = done, total = total)
    });
    Some((title, export.into_iter().chain(scan).collect::<Vec<_>>().join("\n\n")))
}

#[cfg(test)]
mod tests {
    use super::cut_short;

    #[test]
    fn quitting_names_every_work_it_would_cut_short() {
        let (export, scan) = (Some((12, 34)), Some((5, 6)));
        let said = |export, scan| cut_short(export, scan).expect("something under way");
        let (alone, other, both) = (said(export, None), said(None, scan), said(export, scan));
        assert_eq!(both.1, format!("{}\n\n{}", alone.1, other.1));
        assert!(both.0 != alone.0 && both.0 != other.0);
        assert!(both.1.contains("12") && both.1.contains('5'));
        // Twins: one alone says nothing of the other, and neither asks nothing.
        assert!(!alone.1.contains('5') && !other.1.contains("12"));
        assert_eq!(cut_short(None, None), None);
    }
}
