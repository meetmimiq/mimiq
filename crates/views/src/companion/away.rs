//! Out of the way: the companion slips behind the side of the screen and its window hides, while
//! another app fills the screen, a game or a video, or whenever it is closed if it was asked to.
//! There, it only comes out for a copy, or not even then.

use std::time::Duration;

use gpui::{Bounds, ContentMask, Context, Pixels, Window, point, px};
use sound::{Sound, play, play_with};
use state::{ClipsEvent, Presence};
use ui::Spring;

use super::eye_shapes::EyeShape;
use super::mimic;
use super::rig::Rig;
use super::timeline::Timeline;
use super::{Companion, HEAVY_PITCH, Mode, lerp, motion};

const CHECK_EVERY: f64 = 0.5;
/// While it is hidden, nothing is drawn: a timer looks for the screen to clear, and at the app used.
pub(super) const RETURN_CHECK: Duration = Duration::from_millis(500);
/// Brief full screens, such as a window flashing by, are let be.
const FULL_SCREEN_FOR: f64 = 1.;
/// How far out it is taken for gone, from 0 to 1, and the panel for folded, in pixels.
const GONE_FROM: f32 = 0.98;
const FOLDED_WITHIN: f32 = 2.;
/// It goes this much further than the side of the screen: its head may be turned, or tilted.
const PAST_SIDE: f32 = 8.;
// It looks at the side of the screen and backs off a little, then slips behind it.
const BACKS_OFF: f32 = -0.045;
const SLIPS_AT: f32 = 150.;
/// Degrees, towards where it goes.
const TILTS: [f32; 2] = [-4., 7.];
// Coming back, it peeks out first, half of it.
const PEEKS: f32 = 0.5;
const PEEK_TILT: f32 = -6.;
const PEEK_BLINKS_AT: f32 = 430.;
const COMES_IN_AT: f32 = 640.;
const LOOKS_AROUND_AT: f32 = 1150.;
// Far from the sides, it swells a little and shrinks to nothing where it is.
const SWELLS: f32 = -0.07;
const SHRINKS_AT: f32 = 110.;
const RETURN_BLINKS_AT: f32 = 260.;
/// Out for a copy, it stays this long once it is done, in seconds: enough to catch it.
const LINGERS_FOR: f64 = 0.8;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Away {
    Here,
    Leaving,
    /// Out of sight, its window hidden.
    Gone,
}

/// Where it goes out of sight.
pub struct Hiding {
    /// Behind the left side of the screen at -1, the right one at 1. Else, it shrinks where it is.
    side: Option<f32>,
    /// How far that is, in pixels.
    by: f32,
    /// From 0 (here) to 1 (out of sight).
    pub out: Spring,
}

impl Hiding {
    pub fn new() -> Self {
        Self {
            side: None,
            by: 0.,
            out: Spring::new(0., motion::BODY),
        }
    }

    /// How far it is moved aside, in pixels.
    pub fn aside(&self) -> f32 {
        self.side.unwrap_or(0.) * self.by * self.out.value()
    }

    /// What is left of its size.
    pub fn size(&self) -> f32 {
        match self.side {
            Some(_) => 1.,
            None => (1. - self.out.value()).max(0.),
        }
    }

    /// Goes by the side of the `screen` its `body` is next to, both from left to right.
    fn choose(&mut self, body: [f32; 2], screen: [f32; 2], reach: f32) {
        let gaps = [body[0] - screen[0], screen[1] - body[1]];
        let (side, gap) = if gaps[0] < gaps[1] {
            (-1., gaps[0])
        } else {
            (1., gaps[1])
        };
        self.side = (gap <= reach).then_some(side);
        self.by = gap + body[1] - body[0] + PAST_SIDE;
    }

    /// How far out it is when it peeks, `width` wide.
    fn peek(&self, width: f32) -> f32 {
        1. - (PAST_SIDE + PEEKS * width) / self.by
    }

    fn is_out(&self) -> bool {
        self.out.target() >= 1. && self.out.value() > GONE_FROM
    }

    /// Comes in as the panel opens: with it, or before it is large.
    pub fn come_in_open(&mut self) {
        let spring = match self.side {
            Some(_) => motion::PANEL,
            None => motion::GULP,
        };
        self.out.to_with(0., spring);
    }
}

impl Companion {
    pub(super) fn away(&self) -> bool {
        self.away != Away::Here
    }

    /// Leaves once another app has filled the screen a while, if it is not busy with you.
    pub(super) fn watch_full_screen(&mut self, now: f64) {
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
        self.choose_way_out();
        slip_away(&mut self.rig, &mut self.timeline);
    }

    /// From where it lives, even if it is on its way there.
    fn choose_way_out(&mut self) {
        let Some(work) = self.work_area_here(self.scale) else {
            return;
        };
        let geometry = self.rig.geometry;
        let right = geometry.anchor[0] + self.rig.shift[0].target();
        self.rig.hiding.choose(
            [right - geometry.companion, right],
            [work.left(), work.right()].map(f32::from),
            geometry.side_reach,
        );
    }

    /// Behind the side of the screen, there may be another one, where it must not show.
    pub(super) fn cut_by_screen(&self, window: &Window) -> Option<ContentMask<Pixels>> {
        if self.rig.hiding.aside() == 0. {
            return None;
        }
        let work = self.work_area_here(self.scale)?;
        Some(ContentMask {
            bounds: Bounds::from_corners(
                point(work.left(), px(0.)),
                point(work.right(), window.viewport_size().height),
            ),
        })
    }

    /// Leaves once there is nothing left to see, if it is not to stay.
    pub(super) fn leave_when_done(&mut self, now: f64) {
        let done = self.presence != Presence::Always
            && self.free()
            && !self.hover
            && self.milestone.is_none()
            && self.rig.pile.next().is_none()
            && self.rig.bubble.is_hidden()
            && !self.rig.offer.is_shown()
            && self.rig.confetti.is_over();
        if !done {
            self.needed_at = now;
        } else if now - self.needed_at > LINGERS_FOR {
            self.leave();
        }
    }

    /// Whether the panel closes right out of sight. The paste order needs the companion, to
    /// tell what comes next and to be cancelled.
    pub(super) fn closes_out_of_sight(&self) -> bool {
        self.presence == Presence::Never && self.rig.pile.next().is_none()
    }

    /// The panel goes out of sight as it shrinks.
    pub(super) fn leave_with_panel(&mut self, at: f32) {
        self.away = Away::Leaving;
        self.choose_way_out();
        self.timeline.cue(at, |rig| {
            look_out(rig);
            rig.hiding.out.to_with(1., motion::SHRINK);
        });
    }

    /// At launch, when it is not to show.
    pub(super) fn start_hidden(&mut self) {
        self.away = Away::Leaving;
        self.rig.hiding.out.jump(1.);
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

    /// Hides the window once nothing of it is left to see.
    pub(super) fn settle_away(&mut self) {
        let rig = &self.rig;
        let folded = rig.body.width.value() < rig.geometry.companion + FOLDED_WITHIN;
        if self.away == Away::Leaving && folded && rig.hiding.is_out() {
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

    /// Comes back to stay, and has a look first.
    fn come_back(&mut self, cx: &mut Context<Self>) {
        self.come_out(cx);
        let blinks_at = peek_in(&mut self.rig, &mut self.timeline);
        self.blink(0, blinks_at);
        self.blink(1, blinks_at + 10.);
    }

    pub(super) fn come_out(&mut self, cx: &mut Context<Self>) {
        if self.away == Away::Gone {
            self.note_app_in_front();
            self.overlay.set_visible(true);
            // The screen may have changed since.
            self.choose_way_out();
            let tilt = PEEK_TILT * self.rig.hiding.side.unwrap_or(0.);
            self.rig.body.rotation.jump(tilt);
        }
        self.away = Away::Here;
        self.full_screen_since = None;
        self.timeline.interrupt();
        self.neutral();
        let now = self.timeline.now();
        (self.active_at, self.needed_at) = (now, now);
        // Its clock stopped while it was hidden: the day may have changed.
        self.calendar_seen_at = f64::NEG_INFINITY;
        cx.notify();
    }
}

/// Looks at the side of the screen and slips behind it, or shuts its eyes and shrinks.
fn slip_away(rig: &mut Rig, timeline: &mut Timeline) {
    rig.bubble.hide();
    look_out(rig);
    let Some(side) = rig.hiding.side else {
        rig.hiding.out.to_with(SWELLS, motion::GULP);
        timeline.cue(SHRINKS_AT, |rig| rig.hiding.out.to_with(1., motion::SHRINK));
        return;
    };
    rig.hiding.out.to_with(BACKS_OFF, motion::GULP);
    rig.body.rotation.to_with(TILTS[0] * side, motion::GULP);
    timeline.cue(SLIPS_AT, move |rig| {
        rig.hiding.out.to_with(1., motion::GLIDE);
        rig.body.rotation.to_with(TILTS[1] * side, motion::GLIDE);
    });
}

fn look_out(rig: &mut Rig) {
    rig.look_override = Some([rig.hiding.side.unwrap_or(0.), 0.]);
    if rig.hiding.side.is_none() {
        for eye in &mut rig.eyes {
            eye.set_shape(EyeShape::Closed, motion::GULP);
        }
    }
}

/// Peeks out from behind the side of the screen, then comes in. Returns when it blinks.
fn peek_in(rig: &mut Rig, timeline: &mut Timeline) -> f32 {
    let Some(side) = rig.hiding.side else {
        return RETURN_BLINKS_AT;
    };
    let peek = rig.hiding.peek(rig.geometry.companion);
    rig.look_override = Some([-side, 0.]);
    rig.hiding.out.to_with(peek, motion::BODY);
    rig.body.rotation.to_with(PEEK_TILT * side, motion::BODY);
    timeline.cue(COMES_IN_AT, |rig| {
        rig.hiding.out.to_with(0., motion::BODY);
        rig.body.rotation.to_with(0., motion::JELLY);
    });
    timeline.cue(LOOKS_AROUND_AT, |rig| rig.look_override = None);
    PEEK_BLINKS_AT
}

#[cfg(test)]
mod tests {
    use super::super::mimic::Mimic;
    use super::super::pose::Pose;
    use super::super::rig::Geometry;
    use super::*;

    const FRAME: f32 = 1. / 60.;
    const SCREEN: [f32; 2] = [0., 1000.];

    fn play_on(rig: &mut Rig, timeline: &mut Timeline, seconds: f32) {
        for _ in 0..(seconds / FRAME) as usize {
            timeline.advance(FRAME, rig);
            rig.step(FRAME);
        }
    }

    /// Standing with its right side at `right` on the screen.
    fn standing(right: f32) -> Rig {
        let geometry = Geometry::new(&ui::Theme::dark().metrics);
        let mut rig = Rig::compact(geometry, 0);
        let body = [right - geometry.companion, right];
        rig.hiding.choose(body, SCREEN, geometry.side_reach);
        rig
    }

    /// Where its left and right sides are drawn.
    fn sides(rig: &Rig, right: f32) -> [f32; 2] {
        let bounds = Pose::new(rig, [right, 500.], 0.).shape().bounds;
        [bounds.left(), bounds.right()].map(f32::from)
    }

    #[test]
    fn it_goes_by_the_side_it_is_next_to() {
        for (right, side) in [
            (986., Some(1.)),
            (992., Some(1.)),
            (952., Some(1.)),
            (940., None),
            (500., None),
            (110., None),
            (96., Some(-1.)),
            (56., Some(-1.)),
        ] {
            assert_eq!(standing(right).hiding.side, side, "at {right}");
        }
    }

    #[test]
    fn it_slips_out_of_sight() {
        for right in [986., 952., 96., 56.] {
            let (mut rig, mut timeline) = (standing(right), Timeline::default());
            rig.bubble.show("Copied", 2000.);
            slip_away(&mut rig, &mut timeline);
            play_on(&mut rig, &mut timeline, 0.14);
            let [left, end] = sides(&rig, right);
            assert!(left > SCREEN[0] && end < SCREEN[1]);
            play_on(&mut rig, &mut timeline, 0.46);
            let [left, end] = sides(&rig, right);
            assert!(rig.hiding.is_out() && rig.bubble.is_hidden());
            assert!(left > SCREEN[1] || end < SCREEN[0], "{left} to {end}");
        }
    }

    #[test]
    fn far_from_the_sides_it_shrinks_where_it_is() {
        let (mut rig, mut timeline) = (standing(500.), Timeline::default());
        let middle = |rig: &Rig| Pose::new(rig, [500., 500.], 0.).shape().bounds.center();
        let before = middle(&rig);
        slip_away(&mut rig, &mut timeline);
        play_on(&mut rig, &mut timeline, 0.2);
        assert!(rig.hiding.size() < 0.8);
        let moved = middle(&rig) - before;
        assert!(f32::from(moved.x).abs() < 0.5 && f32::from(moved.y).abs() < 0.5);
        play_on(&mut rig, &mut timeline, 0.3);
        assert!(rig.hiding.is_out() && rig.hiding.size() < 0.03);
    }

    #[test]
    fn it_peeks_then_comes_back() {
        for right in [986., 56.] {
            let (mut rig, mut timeline) = (standing(right), Timeline::default());
            rig.hiding.out.jump(1.);
            peek_in(&mut rig, &mut timeline);
            play_on(&mut rig, &mut timeline, 0.6);
            let [left, end] = sides(&rig, right);
            let seen = end.min(SCREEN[1]) - left.max(SCREEN[0]);
            assert!((seen - rig.geometry.companion / 2.).abs() < 3., "{seen}");
            play_on(&mut rig, &mut timeline, 1.4);
            assert!(!timeline.busy() && rig.look_override.is_none());
            assert!(rig.hiding.aside().abs() < 0.1 && rig.body.rotation.value().abs() < 0.1);
        }
    }

    #[test]
    fn it_is_there_in_time_for_a_copy() {
        for right in [986., 500.] {
            let (mut rig, mut timeline) = (standing(right), Timeline::default());
            rig.hiding.out.jump(1.);
            rig.hiding.out.to_with(0., motion::BODY);
            Companion::swallow(&mut rig, &mut timeline, Mimic::Smile, 0.5);
            play_on(&mut rig, &mut timeline, 0.3);
            assert!(rig.hiding.aside().abs() < 6. && (rig.hiding.size() - 1.).abs() < 0.1);
            play_on(&mut rig, &mut timeline, 0.4);
            assert!(timeline.busy() && !rig.bubble.is_hidden());
            play_on(&mut rig, &mut timeline, 3.);
            assert!(!timeline.busy() && rig.bubble.is_hidden());
            assert!(rig.eyes.iter().all(|eye| eye.looks_like(EyeShape::Circle)));
        }
    }
}
