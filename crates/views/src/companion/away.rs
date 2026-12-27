//! Out of the way: the companion ducks into the taskbar and its window hides, while another app
//! fills the screen, a game or a video, or whenever it is closed if it was asked to. There, it only
//! comes out for a copy, or not even then.

use std::time::Duration;

use gpui::Context;
use sound::{Sound, play, play_with};
use state::{ClipsEvent, Presence};

use super::eye_shapes::EyeShape;
use super::mimic;
use super::rig::Rig;
use super::timeline::Timeline;
use super::{Companion, HEAVY_PITCH, Mode, lerp, motion};

const CHECK_EVERY: f32 = 0.5;
/// While it is hidden, nothing is drawn: a timer looks for the screen to clear, and at the app used.
pub(super) const RETURN_CHECK: Duration = Duration::from_millis(500);
/// Brief full screens, such as a window flashing by, are let be.
const FULL_SCREEN_FOR: f32 = 1.;
const CROUCH: [f32; 2] = [1.08, 0.86];
const SINK_AT: f32 = 140.;
/// Its scale once sunk, flat into the taskbar.
const SUNK: [f32; 2] = [1.3, 0.];
const GONE_BELOW: f32 = 0.02;
const RETURN_BLINKS_AT: f32 = 260.;
/// Out for a copy, it stays this long once it is done, in seconds: enough to catch it.
const LINGERS_FOR: f32 = 0.8;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Away {
    Here,
    Leaving,
    /// Sunk, its window hidden.
    Gone,
}

impl Companion {
    pub(super) fn away(&self) -> bool {
        self.away != Away::Here
    }

    /// Ducks once another app has filled the screen a while, if it is not busy with you.
    pub(super) fn watch_full_screen(&mut self, now: f32) {
        if now - self.full_screen_checked_at < CHECK_EVERY {
            return;
        }
        self.full_screen_checked_at = now;
        let free = self.away == Away::Here
            && self.mode == Mode::Idle
            && !self.pressed
            && !self.dragging
            && self.flight.is_none();
        if !free || !self.overlay.full_screen_app_in_front() {
            self.full_screen_since = None;
            return;
        }
        let since = *self.full_screen_since.get_or_insert(now);
        if now - since >= FULL_SCREEN_FOR {
            self.leave();
        }
    }

    fn leave(&mut self) {
        self.wake();
        self.timeline.interrupt();
        self.stop_browsing();
        self.neutral();
        self.away = Away::Leaving;
        self.full_screen_since = None;
        self.hover = false;
        duck(&mut self.rig, &mut self.timeline);
    }

    /// Leaves once there is nothing left to see, if it is not to stay.
    pub(super) fn leave_when_done(&mut self, now: f32) {
        let done = self.presence != Presence::Always
            && self.free()
            && !self.hover
            && self.milestone.is_none()
            && self.rig.pile.next().is_none()
            && self.rig.bubble.is_hidden()
            && self.rig.confetti.is_over();
        if !done {
            self.needed_at = now;
        } else if now - self.needed_at > LINGERS_FOR {
            self.leave();
        }
    }

    /// Whether the panel closes right into the taskbar. The paste order needs the companion, to
    /// tell what comes next and to be cancelled.
    pub(super) fn closes_out_of_sight(&self) -> bool {
        self.presence == Presence::Never && self.rig.pile.next().is_none()
    }

    /// The panel sinks as it shrinks.
    pub(super) fn sink_with_panel(&mut self, at: f32) {
        self.away = Away::Leaving;
        self.timeline.cue(at, |rig| {
            rig.body.scale_y.to_with(SUNK[1], motion::SHRINK);
            for eye in &mut rig.eyes {
                eye.set_shape(EyeShape::Closed, motion::GULP);
            }
        });
    }

    /// At launch, when it is not to show.
    pub(super) fn start_hidden(&mut self) {
        self.away = Away::Leaving;
        sink(&mut self.rig);
    }

    /// Something was copied while it is away. Whether it came out for it.
    pub(super) fn comes_out_for(&mut self, event: &ClipsEvent, cx: &mut Context<Self>) -> bool {
        if self.presence == Presence::Always || self.overlay.full_screen_app_in_front() {
            return false;
        }
        match (self.presence, event) {
            (_, ClipsEvent::Milestone(_)) => return false,
            (Presence::OnCopy, _) => {
                self.come_out(cx);
                return true;
            }
            // Only heard.
            (_, ClipsEvent::Copied { clip, .. }) => {
                let pitch = lerp(1., HEAVY_PITCH, mimic::weight(clip));
                play_with(Sound::Copy, pitch, 1.);
            }
            (_, ClipsEvent::Ignored) => play(Sound::Hush),
        }
        false
    }

    /// Hides the window once the body has sunk.
    pub(super) fn settle_away(&mut self) {
        let scale_y = &self.rig.body.scale_y;
        if self.away == Away::Leaving
            && scale_y.target() < GONE_BELOW
            && scale_y.value() < GONE_BELOW
        {
            self.away = Away::Gone;
            self.overlay.set_visible(false);
        }
    }

    /// While hidden, comes back once no app fills the screen any more, if it is to stay.
    pub(super) fn return_if_clear(&mut self, cx: &mut Context<Self>) {
        if self.away != Away::Gone {
            return;
        }
        self.note_app_in_front();
        if self.presence == Presence::Always && !self.overlay.full_screen_app_in_front() {
            self.come_back(cx);
        }
    }

    /// The app a paste would go to.
    pub(super) fn note_app_in_front(&mut self) {
        if let Some(app) = self.overlay.foreground_app() {
            self.previous = Some(app);
        }
    }

    /// Pops back up from the taskbar.
    pub(super) fn come_back(&mut self, cx: &mut Context<Self>) {
        self.come_out(cx);
        self.rig.body.scale_y.kick(2.);
        self.blink(0, RETURN_BLINKS_AT);
        self.blink(1, RETURN_BLINKS_AT + 10.);
    }

    fn come_out(&mut self, cx: &mut Context<Self>) {
        if self.away == Away::Gone {
            self.note_app_in_front();
            self.overlay.set_visible(true);
        }
        self.away = Away::Here;
        self.full_screen_since = None;
        self.timeline.interrupt();
        self.neutral();
        let now = self.timeline.now();
        (self.active_at, self.needed_at) = (now, now);
        // Its clock stopped while it was hidden: the day may have changed.
        self.calendar_seen_at = f32::NEG_INFINITY;
        cx.notify();
    }
}

/// Crouches, eyes shut, and sinks into the taskbar.
fn duck(rig: &mut Rig, timeline: &mut Timeline) {
    rig.bubble.hide();
    rig.look_override = Some([0., 1.]);
    rig.body.scale_x.to_with(CROUCH[0], motion::GULP);
    rig.body.scale_y.to_with(CROUCH[1], motion::GULP);
    for eye in &mut rig.eyes {
        eye.set_shape(EyeShape::Closed, motion::GULP);
    }
    timeline.cue(SINK_AT, |rig| {
        rig.body.scale_x.to_with(SUNK[0], motion::SHRINK);
        rig.body.scale_y.to_with(SUNK[1], motion::SHRINK);
    });
}

/// Already in the taskbar.
fn sink(rig: &mut Rig) {
    rig.body.scale_x.jump(SUNK[0]);
    rig.body.scale_y.jump(SUNK[1]);
    for eye in &mut rig.eyes {
        eye.jump_shape(EyeShape::Closed);
    }
}

#[cfg(test)]
mod tests {
    use super::super::mimic::Mimic;
    use super::super::rig::Geometry;
    use super::*;

    const FRAME: f32 = 1. / 60.;

    fn play_on(rig: &mut Rig, timeline: &mut Timeline, seconds: f32) {
        for _ in 0..(seconds / FRAME) as usize {
            timeline.advance(FRAME, rig);
            rig.step(FRAME);
        }
    }

    #[test]
    fn it_sinks_out_of_sight() {
        let geometry = Geometry::new(&ui::Theme::dark().metrics);
        let (mut rig, mut timeline) = (Rig::compact(geometry, 0), Timeline::default());
        rig.bubble.show("Copied", 2000.);
        assert!(!rig.bubble.is_hidden());
        duck(&mut rig, &mut timeline);
        play_on(&mut rig, &mut timeline, 0.1);
        assert!(rig.body.scale_y.value() > 0.8);
        play_on(&mut rig, &mut timeline, 0.4);
        assert!(rig.bubble.is_hidden());
        assert!(rig.body.scale_y.target() < GONE_BELOW && rig.body.scale_y.value() < GONE_BELOW);
    }

    #[test]
    fn it_stands_up_for_a_copy() {
        let geometry = Geometry::new(&ui::Theme::dark().metrics);
        let (mut rig, mut timeline) = (Rig::compact(geometry, 0), Timeline::default());
        sink(&mut rig);
        Companion::swallow(&mut rig, &mut timeline, Mimic::Smile, 0.5);
        play_on(&mut rig, &mut timeline, 0.7);
        assert!(timeline.busy() && !rig.bubble.is_hidden());
        play_on(&mut rig, &mut timeline, 3.);
        assert!(!timeline.busy() && rig.bubble.is_hidden());
        for scale in [&rig.body.scale_x, &rig.body.scale_y] {
            assert!((scale.value() - 1.).abs() < 0.01);
        }
        assert!(rig.eyes.iter().all(|eye| eye.looks_like(EyeShape::Circle)));
    }
}
