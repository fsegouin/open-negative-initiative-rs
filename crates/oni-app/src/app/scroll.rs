//! `DSScrollAdjust` on a slider: a wheel's lines or a touch surface's points along the track, the
//! hand held from the first event until `DSScroll.idleWindow` passes without one, one step in all.

use super::Ctl;
use crate::track::{self, SCROLL_IDLE};
use crate::viewport;
use slint::{Timer, TimerMode};
use std::rc::Rc;

thread_local! {
    /// The rest of a scroll on a slider outside the store, after which its release runs.
    static RESTING: Timer = Timer::default();
    /// The release that timer waits to run.
    static RESTED: std::cell::Cell<Option<fn(&Rc<Ctl>)>> = const { std::cell::Cell::new(None) };
}

impl Ctl {
    /// The travel one scroll event asks of a track, from the platform's own delta when the window
    /// hook noted it; Slint's points stand for a touch surface otherwise.
    pub(super) fn scroll_travel(dx: f32) -> f32 {
        match viewport::take_wheel() {
            Some(w) if !w.precise => track::scroll_travel(w.dx as f32, false),
            _ => track::scroll_travel(dx, true),
        }
    }

    /// The hand raised at the first event, lowered once events stop.
    pub(super) fn scroll_kept_alive(self: &Rc<Self>) {
        {
            let mut s = self.state.borrow_mut();
            if s.down.scrolling.is_none() {
                s.down.scrolling = Some(super::hands::HandDown::on(&s.hands));
                s.store.hold();
            }
        }
        let me = Rc::downgrade(self);
        self.scroll_idle.start(TimerMode::SingleShot, SCROLL_IDLE, move || {
            if let Some(me) = me.upgrade() {
                me.scroll_ended();
            }
        });
    }

    /// `DSScrollAdjust` on a slider Rust holds outside the store: the fraction `from` moved along the
    /// track, `None` for a scroll across it, left to the panel; `rested` runs once events stop.
    pub(super) fn slider_scrolled(self: &Rc<Self>, from: f32, dx: f32, dy: f32, span: f32, fine: bool, rested: fn(&Rc<Ctl>)) -> Option<f32> {
        if dx == 0.0 || dx.abs() <= dy.abs() {
            return None;
        }
        self.once_scroll_rests(rested);
        Some(track::clamped(track::asked(from, Self::scroll_travel(dx), span, fine)))
    }

    /// `rested` once events stop, for a scroll that sets a value outside the store; another value's scroll still
    /// waiting is released first.
    pub(super) fn once_scroll_rests(self: &Rc<Self>, rested: fn(&Rc<Ctl>)) {
        if let Some(before) = RESTED.replace(Some(rested)).filter(|before| !std::ptr::fn_addr_eq(*before, rested)) {
            before(self);
        }
        let me = Rc::downgrade(self);
        RESTING.with(|t| {
            t.start(TimerMode::SingleShot, SCROLL_IDLE, move || {
                if let Some((me, rested)) = me.upgrade().zip(RESTED.take()) {
                    rested(&me);
                }
            });
        });
    }

    pub(super) fn scroll_ended(self: &Rc<Self>) {
        {
            let mut s = self.state.borrow_mut();
            if s.down.scrolling.take().is_none() {
                return;
            }
            s.store.release();
        }
        self.publish(false);
        self.schedule_redraw();
        if self.state.borrow().last_change.is_some() {
            self.schedule_write();
        }
    }
}

impl super::State {
    /// A scroll along a track holds the hand, read by the checks.
    pub fn scrolling(&self) -> bool {
        self.down.scrolling.is_some()
    }
}
