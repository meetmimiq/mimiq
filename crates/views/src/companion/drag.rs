//! Moving the companion around the screen: held and dragged, its window follows the cursor.
//! Where the panel would not fit on the screen, the window moves to make room while it opens,
//! and back once it has closed. Where it was left is where it is at the next launch.

use gpui::{Bounds, Context, Pixels, Point, point, px};
use sound::{Sound, play};
use state::{Place, Settings};

use super::{Companion, LANDING_EYE_SQUASH, LANDING_SQUASH, Mode, lerp, motion};

/// How far the cursor moves, held, before a press becomes a drag.
const DRAG_THRESHOLD: f32 = 4.;
/// Kept between the companion, or its panel, and the edges of the work area.
const SCREEN_MARGIN: f32 = 8.;
// Carried, it stretches a little, eyes wide, and leans against the way it goes.
const CARRIED_SCALE: [f32; 2] = [0.94, 1.08];
const CARRIED_EYES: f32 = 1.1;
const LEAN_PER_PIXEL: f32 = 0.8;
const MAX_LEAN: f32 = 12.;

impl Companion {
    /// Follows the held cursor once it has moved far enough, keeping the companion on the
    /// work area of the display under the cursor.
    pub(super) fn drag(&mut self, cursor: Option<Point<Pixels>>, scale: f32, dt: f32) {
        let (Some(grab), Some(cursor)) = (self.grab, cursor) else {
            return;
        };
        let delta = [f32::from(cursor.x - grab.x), f32::from(cursor.y - grab.y)];
        if !self.dragging {
            if delta[0].hypot(delta[1]) < DRAG_THRESHOLD {
                return;
            }
            // The window may have moved under the cursor: it is followed from the next frame.
            self.pick_up(scale);
            return;
        }
        let Some(work) = self.overlay.work_area(cursor, scale) else {
            return;
        };
        let [x, y] = self.reach(work);
        let delta = point(
            px(delta[0].min(x[1]).max(x[0])),
            px(delta[1].min(y[1]).max(y[0])),
        );
        let moved = self.overlay.move_by(delta, scale);
        self.cursor = Some(cursor - moved);
        self.pace_drag(moved, dt);
        let lean = (-f32::from(moved.x) * LEAN_PER_PIXEL).clamp(-MAX_LEAN, MAX_LEAN);
        self.rig.body.rotation.to_with(lean, motion::BODY);
    }

    /// The least and most the companion can move on each axis and stay on the work area.
    pub(super) fn reach(&self, work: Bounds<Pixels>) -> [[f32; 2]; 2] {
        let [right, bottom] = self.anchor();
        let size = self.rig.geometry.companion;
        let reach = |low: Pixels, high: Pixels, end: f32| {
            [
                f32::from(low) + SCREEN_MARGIN - (end - size),
                f32::from(high) - SCREEN_MARGIN - end,
            ]
        };
        [
            reach(work.left(), work.right(), right),
            reach(work.top(), work.bottom(), bottom),
        ]
    }

    /// The work area of the display the companion is on.
    pub(super) fn work_area_here(&self, scale: f32) -> Option<Bounds<Pixels>> {
        self.overlay.work_area(self.middle(), scale)
    }

    fn middle(&self) -> Point<Pixels> {
        let half = self.rig.geometry.companion / 2.;
        let [x, y] = self.anchor().map(|end| px(end - half));
        point(x, y)
    }

    /// Puts it where it was left on the display its window is on, as [`Place::at`] says.
    pub(super) fn go_to(&self, at: [f32; 2]) {
        let Some(work) = self.work_area_here(self.scale) else {
            return;
        };
        let [x, y] = self.reach(work);
        let delta = point(px(lerp(x[0], x[1], at[0])), px(lerp(y[0], y[1], at[1])));
        self.overlay.move_by(delta, self.scale);
    }

    /// Saves where it was moved to, once it stays there.
    pub(super) fn save_place(&mut self, scale: f32, cx: &mut Context<Self>) {
        let settled = self.mode == Mode::Idle
            && !self.dragging
            && self.flight.is_none()
            && self.moved_for_room == [0., 0.];
        if !self.newly_placed || !settled {
            return;
        }
        self.newly_placed = false;
        let display = self
            .overlay
            .display(self.middle(), scale)
            .and_then(|id| cx.find_display(id)?.uuid().ok());
        let (Some(display), Some(work)) = (display, self.work_area_here(scale)) else {
            return;
        };
        let place = Place {
            display: display.to_string(),
            at: self.reach(work).map(share),
        };
        Settings::global(cx).update(cx, |settings, cx| settings.set_place(place, cx));
    }

    fn pick_up(&mut self, scale: f32) {
        self.timeline.interrupt();
        self.neutral();
        self.stay_here(scale);
        self.carry();
    }

    /// Pressed while it flies: it is held from there.
    pub(super) fn catch(&mut self) {
        self.timeline.interrupt();
        self.neutral();
        self.carry();
    }

    fn carry(&mut self) {
        self.dragging = true;
        self.newly_placed = true;
        self.pace = [0., 0.];
        play(Sound::Lift);
        let rig = &mut self.rig;
        rig.body.scale_x.to_with(CARRIED_SCALE[0], motion::JELLY);
        rig.body.scale_y.to_with(CARRIED_SCALE[1], motion::JELLY);
        for eye in &mut rig.eyes {
            eye.scale_y.to_with(1., motion::JELLY);
        }
        rig.eye_scale.to_with(CARRIED_EYES, motion::POP);
    }

    /// Sets it down where it was carried, with a little squash.
    pub(super) fn put_down(&mut self) {
        self.dragging = false;
        self.neutral();
        play(Sound::Land);
        let body = &mut self.rig.body;
        body.scale_y.kick(LANDING_SQUASH[1]);
        body.scale_x.kick(LANDING_SQUASH[0]);
        for eye in &mut self.rig.eyes {
            eye.scale_y.kick(LANDING_EYE_SQUASH);
        }
    }

    /// Moves the window so what is about to open fits on the work area, `needs` wide and tall from
    /// the companion's bottom-right corner. The companion stays put on the screen, then slides as
    /// it grows.
    pub(super) fn make_room(&mut self, needs: [f32; 2], scale: f32) {
        let [right, bottom] = self.anchor();
        let Some(work) = self.work_area_here(scale) else {
            return;
        };
        let room = |end: f32, side: f32, low: Pixels, high: Pixels| {
            let short = f32::from(low) + SCREEN_MARGIN - (end - side);
            let over = end - (f32::from(high) - SCREEN_MARGIN);
            short.max(0.) - over.max(0.)
        };
        let shift = [self.rig.shift[0].value(), self.rig.shift[1].value()];
        let room = [
            room(right, needs[0], work.left(), work.right()),
            room(bottom, needs[1], work.top(), work.bottom()),
        ];
        // The window takes the companion's place, plus the room: the shift then goes to zero.
        let moved = self
            .overlay
            .move_by(point(px(shift[0] + room[0]), px(shift[1] + room[1])), scale);
        self.follow_window(moved);
        for spring in &mut self.rig.shift {
            spring.to_with(0., motion::GLIDE);
        }
    }

    /// Where the companion goes back to while the panel closes, in the window.
    pub(super) fn home_shift(&self) -> [f32; 2] {
        self.moved_for_room.map(|moved| -moved)
    }

    /// Once the companion is back home, the window follows.
    pub(super) fn settle_room(&mut self, scale: f32) {
        let home = self.home_shift();
        let back = self.mode == Mode::Idle
            && home != [0., 0.]
            && self
                .rig
                .shift
                .iter()
                .zip(home)
                .all(|(spring, home)| spring.target() == home && spring.is_at_rest());
        if back {
            self.return_from_room(scale);
        }
    }

    /// The companion lives where it is now, even on its way home: the window takes its place.
    fn stay_here(&mut self, scale: f32) {
        let shift = [self.rig.shift[0].value(), self.rig.shift[1].value()];
        let moved = self
            .overlay
            .move_by(point(px(shift[0]), px(shift[1])), scale);
        self.settle_window(moved);
    }

    /// Puts the window back where the companion lives, from wherever the shift has got to.
    fn return_from_room(&mut self, scale: f32) {
        let home = self.home_shift();
        if home == [0., 0.] {
            return;
        }
        let moved = self.overlay.move_by(point(px(home[0]), px(home[1])), scale);
        if moved == point(px(0.), px(0.)) {
            return;
        }
        // Whole device pixels there and back: only float noise can be left of the room.
        self.settle_window(moved);
    }

    /// The window moved by `moved` to where the companion lives, with no room made any more.
    fn settle_window(&mut self, moved: Point<Pixels>) {
        self.follow_window(moved);
        self.moved_for_room = [0., 0.];
        for spring in &mut self.rig.shift {
            spring.to_with(0., motion::SHRINK);
        }
    }

    /// Keeps the companion still on the screen, held where it was, while its window moves by
    /// `moved`.
    fn follow_window(&mut self, moved: Point<Pixels>) {
        self.grab = self.grab.map(|grab| grab - moved);
        self.cursor = self.cursor.map(|cursor| cursor - moved);
        let moved = [f32::from(moved.x), f32::from(moved.y)];
        for ((spring, moved), total) in self
            .rig
            .shift
            .iter_mut()
            .zip(moved)
            .zip(&mut self.moved_for_room)
        {
            spring.jump(spring.value() - moved);
            *total += moved;
        }
    }
}

/// How far along an axis it is, from 0 to 1, knowing the least and most it can move on it.
fn share([least, most]: [f32; 2]) -> f32 {
    (-least / (most - least)).clamp(0., 1.)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How far it can move from `at`, on an axis from `low` to `high`.
    fn reach(at: f32, [low, high]: [f32; 2]) -> [f32; 2] {
        [low - at, high - at]
    }

    #[test]
    fn it_goes_back_where_it_was_left() {
        let screen = [8., 2504.];
        for at in [8., 731.33, 1256., 2504.] {
            let share = share(reach(at, screen));
            let [least, most] = reach(2490., screen);
            let back = 2490. + lerp(least, most, share);
            assert!((back - at).abs() < 0.01, "{at}: {back}");
        }
    }

    #[test]
    fn it_stays_by_its_side_on_a_smaller_screen() {
        let (large, small) = ([8., 2504.], [8., 1864.]);
        for (at, there) in [(8., 8.), (2504., 1864.), (1256., 936.)] {
            let [least, most] = reach(1850., small);
            let to = 1850. + lerp(least, most, share(reach(at, large)));
            assert!((to - there).abs() < 0.01, "{at}: {to}");
        }
    }
}
