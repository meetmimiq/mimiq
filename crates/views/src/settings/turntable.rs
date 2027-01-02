//! The shapes to pick from, on a turntable that is turned by hand: the one at its front, in the
//! light, is the one chosen. It has marks all around it, as a dial.

use std::f32::consts::TAU;

use gpui::{
    App, Bounds, Div, Hsla, LineCap, PathBuilder, PathStyle, Pixels, Point, StrokeOptions, canvas,
    point, prelude::*, px, size, white,
};
use sound::{Sound, play_with};
use state::{Form, Settings};
use ui::{Metrics, Spring};

use super::FEET;
use crate::companion::motion;
use crate::companion::stage::{Light, SIDE, Spot, Stage};

const COUNT: usize = Form::ALL.len();
/// From a shape to the next one, round it.
const STEP: f32 = TAU / COUNT as f32;

// The ground, seen from about the height of Mimiq's middle: how wide the turntable is, what is at its
// front keeping its size, how fast things get smaller further away, and how high they are seen from.
const RADIUS: f32 = 299.;
const RECEDES: f32 = 0.825;
const EYE_LEVEL: f32 = 100.;

// Its marks: how many for each shape, and how far from its middle they start, in its radii. Each
// ends so far, is so wide and shows this much: most of them, every fifth, and the one of a shape.
const MARKS: usize = 20;
const LONGER_EVERY: usize = 5;
const MARKS_FROM: f32 = 1.093;
const MARK: [f32; 3] = [1.14, 1.5, 0.65];
const LONGER_MARK: [f32; 3] = [1.173, 1.8, 0.9];
const SHAPE_MARK: [f32; 3] = [1.233, 2.8, 1.];
const MARKS_LIGHTER: f32 = 0.25;
/// A shape's is whiter, and white once at the front, from this near.
const SHAPE_WHITER: f32 = 0.3;
const FRONT_REACH: f32 = 60.;
/// This far on each side, they are lost in the dark.
const MARKS_REACH: f32 = 305.;
const FADING: f32 = 0.7;
/// How much of them is left as they get smaller, and how thin they get.
const FAR_LEFT: f32 = 0.35;
const THINNEST: f32 = 0.6;
const HELD_BRIGHTER: f32 = 0.35;
// Each clicks as it goes by.
const CLICK_PITCH: f32 = 1.5;
const CLICK_GAIN: f32 = 0.3;

// How much of the light reaches a shape that waits, more when it is hovered.
const SHADE: f32 = 0.3;
const HOVERED: f32 = 0.35;
/// Left alone, those that are not this close to the front look at the one that is.
const AT_FRONT: f32 = 0.7;
const LOOKS_ASIDE: f32 = 0.8;
const ASIDE: f32 = 200.;

/// Pixels to drag for the next shape to come: about as far as it is.
const DRAG: f32 = 164.;
/// Under this, it is a click.
const TURNS_AFTER: f32 = 4.;
/// How far past the middle, between two shapes, the next one is chosen: a trembling hand doesn't go
/// from one to the other.
const HOLDS: f32 = 0.05;
// Thrown, it goes on as far as it would in this long, in seconds, but not past the next shape.
const GLIDES_FOR: f32 = 0.16;
const GLIDES_BY: f32 = 0.6;
/// In shapes per second.
const FASTEST: f32 = 7.;
const SPEED_OVER: f32 = 0.04;
const GONE: f32 = 0.01;

struct Hand {
    /// Where it took hold, and what was at the front then.
    from: f32,
    turn: f32,
}

pub struct Turntable {
    /// The shapes that wait, in the shade.
    pub others: [Stage; COUNT - 1],
    /// What is at its front, as a number of shapes that goes on past the last one as it goes round.
    turn: Spring,
    /// The shape chosen, counted the same way.
    front: i32,
    /// From 0 to 1 as the others come out from behind the one chosen.
    open: Spring,
    hand: Option<Hand>,
    turned: bool,
    /// From 0 to 1 while it is held.
    held: Spring,
    /// In shapes per second, and what was at the front a frame ago.
    speed: f32,
    before: f32,
    /// The mark at the front, which clicks once it was turned by hand.
    mark: i32,
    clicks: bool,
    hovered: Option<Form>,
    lit: [Spring; COUNT],
}

impl Turntable {
    pub fn new(settings: &Settings, metrics: &Metrics, color: Hsla) -> Self {
        let front = place(settings.form());
        let other = |after: usize| {
            Stage::new(
                SIDE,
                FEET,
                metrics,
                settings.style(),
                Form::ALL[(front + after) % COUNT],
                settings.wear(),
                color,
            )
        };
        Self {
            others: std::array::from_fn(|i| other(i + 1)),
            turn: Spring::new(front as f32, motion::TRAVEL),
            front: front as i32,
            open: Spring::new(0., motion::TRAVEL),
            hand: None,
            turned: false,
            held: Spring::new(0., motion::QUICK),
            speed: 0.,
            before: front as f32,
            mark: 0,
            clicks: false,
            hovered: None,
            lit: Form::ALL.map(|_| Spring::new(0., motion::HOVER)),
        }
    }

    /// The place of the shape chosen in `Form::ALL`.
    pub fn chosen(&self) -> usize {
        self.beside(0)
    }

    pub fn form(&self) -> Form {
        Form::ALL[self.chosen()]
    }

    fn beside(&self, steps: i32) -> usize {
        (self.front + steps).rem_euclid(COUNT as i32) as usize
    }

    /// The others come out from behind the one chosen.
    pub fn open(&mut self) {
        self.open.to_with(1., motion::TRAVEL);
    }

    pub fn close(&mut self) {
        self.open.to_with(0., motion::QUICK);
        self.held.to(0.);
        self.hand = None;
        self.turned = false;
        self.hovered = None;
        self.turn.to(self.front as f32);
    }

    pub fn is_shown(&self) -> bool {
        self.open.value() > GONE || self.open.target() > 0.
    }

    pub fn grab(&mut self, x: f32) {
        self.turned = false;
        self.hand = Some(Hand {
            from: x,
            turn: self.turn.value(),
        });
    }

    /// Follows the hand, if it is held. Returns whether it does.
    pub fn drag(&mut self, x: f32) -> bool {
        let Some(hand) = &self.hand else {
            return false;
        };
        let moved = x - hand.from;
        if !self.turned && moved.abs() < TURNS_AFTER {
            return false;
        }
        self.turned = true;
        self.clicks = true;
        self.hovered = None;
        self.held.to(1.);
        self.turn.jump(hand.turn - moved / DRAG);
        if (self.turn.value() - self.front as f32).abs() > 0.5 + HOLDS {
            self.front = self.turn.value().round() as i32;
        }
        true
    }

    /// Stops on a shape. Returns whether it was turned.
    pub fn let_go(&mut self) -> bool {
        if self.hand.take().is_none() || !self.turned {
            return false;
        }
        self.held.to(0.);
        let glides = (self.speed * GLIDES_FOR).clamp(-GLIDES_BY, GLIDES_BY);
        self.front = (self.turn.value() + glides).round() as i32;
        self.turn.to(self.front as f32);
        self.turn.kick(self.speed.clamp(-FASTEST, FASTEST));
        true
    }

    /// Since it was last grabbed: letting go of it over something isn't a click.
    pub fn was_turned(&self) -> bool {
        self.turned
    }

    /// The short way round.
    pub fn turn_to(&mut self, form: Form) {
        let steps = place(form) as f32 - self.chosen() as f32;
        self.front += short_way(steps).round() as i32;
        self.turn.to(self.front as f32);
        self.clicks = true;
        self.hovered = None;
    }

    /// `front`, the one that acts, becomes the shape chosen. Returns whether it was another.
    pub fn bring_forward(&mut self, front: &mut Stage) -> bool {
        let form = self.form();
        let other = self.others.iter_mut().find(|other| other.form() == form);
        other.map(|other| std::mem::swap(front, other)).is_some()
    }

    /// Those that go by under the hand that turns it aren't hovered. Returns whether this one is.
    pub fn hover(&mut self, form: Form, hovered: bool) -> bool {
        let hovered = hovered && self.hand.is_none();
        if hovered {
            self.hovered = Some(form);
        } else if self.hovered == Some(form) {
            self.hovered = None;
        }
        hovered
    }

    pub fn step(&mut self, front: &mut Stage, cursor: Point<Pixels>, dt: f32) {
        self.turn.step(dt);
        self.open.step(dt);
        self.held.step(dt);
        for (lit, form) in self.lit.iter_mut().zip(Form::ALL) {
            lit.to(f32::from(self.hovered == Some(form)));
            lit.step(dt);
        }
        let turn = self.turn.value();
        if dt > 0. {
            let speed = (turn - self.before) / dt;
            self.speed += (speed - self.speed) * (dt / SPEED_OVER).min(1.);
        }
        self.before = turn;
        let mark = (turn * MARKS as f32).round() as i32;
        if std::mem::replace(&mut self.mark, mark) != mark && self.clicks {
            play_with(Sound::Tick, CLICK_PITCH, CLICK_GAIN);
        }

        front.spot = self.spot(front.form(), 1.);
        let open = self.open.value();
        let spots = self
            .others
            .each_ref()
            .map(|other| self.spot(other.form(), open));
        // Even out of sight: what they were told on another poster is done when they come out.
        for (other, spot) in self.others.iter_mut().zip(spots) {
            other.spot = spot;
            other.advance(cursor, dt);
        }
    }

    /// Where a shape stands: right at the back when it is not out at all.
    fn spot(&self, form: Form, out: f32) -> Spot {
        let place = place(form);
        let steps = short_way(place as f32 - self.turn.value());
        let back = COUNT as f32 / 2.;
        let steps = steps.signum() * (back + (steps.abs() - back) * out);
        let (offset, size) = ground(steps * STEP, 1.);
        // From 0, where the others wait, to 1.
        let waiting = STEP.cos();
        let near = (((steps * STEP).cos() - waiting) / (1. - waiting)).clamp(0., 1.);
        let lit = SHADE + (1. - SHADE) * near + HOVERED * self.lit[place].value();
        let aside = (-offset[0] / ASIDE).clamp(-1., 1.) * LOOKS_ASIDE;
        Spot {
            offset,
            size,
            lit: lit.clamp(0., 1.),
            looks: (near < AT_FRONT).then_some([aside, 0.]),
        }
    }

    /// The shapes that wait on each side of the one chosen, and where.
    pub fn waiting(&self) -> [(usize, Bounds<Pixels>); 2] {
        [-1, 1].map(|by| {
            let ([x, y], scale) = ground(by as f32 * STEP, 1.);
            let side = SIDE * scale;
            let origin = point(px(FEET[0] + x - side / 2.), px(FEET[1] + y - side));
            (
                self.beside(by),
                Bounds::new(origin, size(px(side), px(side))),
            )
        })
    }

    /// The shapes, those at the back first.
    pub fn bodies(&self, front: &Stage, cx: &App) -> Vec<Div> {
        let shown = self.open.value().clamp(0., 1.);
        let others = self.others.iter().filter(|_| self.is_shown());
        let mut bodies: Vec<(f32, Div)> = others
            .map(|other| (other.spot.size, other.body(cx).opacity(shown)))
            .chain([(front.spot.size, front.body(cx))])
            .collect();
        bodies.sort_by(|(a, _), (b, _)| a.total_cmp(b));
        bodies.into_iter().map(|(_, body)| body).collect()
    }

    /// Its marks, which only `light` shows.
    pub fn marks(&self, light: Light) -> impl IntoElement + use<> {
        let shown = self.open.value().clamp(0., 1.) * light.power.min(1.);
        let shown = shown * (1. + HELD_BRIGHTER * self.held.value());
        let color = light.color.blend(white().opacity(MARKS_LIGHTER));
        let marks: Vec<Mark> = (0..COUNT * MARKS)
            .filter_map(|i| {
                let round = i as f32 / MARKS as f32 - self.turn.value();
                Mark::new(i, round * STEP, color, shown)
            })
            .collect();
        canvas(
            |_, _, _| (),
            move |_, _, window, _| {
                for mark in &marks {
                    let stroke = StrokeOptions {
                        line_width: mark.width,
                        line_cap: LineCap::Round,
                        ..Default::default()
                    };
                    let mut line = PathBuilder::default().with_style(PathStyle::Stroke(stroke));
                    let [from, to] = mark.ends.map(|[x, y]| point(px(x), px(y)));
                    line.move_to(from);
                    line.line_to(to);
                    if let Ok(line) = line.build() {
                        window.paint_path(line, mark.color);
                    }
                }
            },
        )
        .absolute()
        .size_full()
    }
}

struct Mark {
    ends: [[f32; 2]; 2],
    width: f32,
    color: Hsla,
}

impl Mark {
    /// The one numbered `i`, `angle` round the turntable, unless it is in the dark.
    fn new(i: usize, angle: f32, color: Hsla, shown: f32) -> Option<Self> {
        let of_shape = i.is_multiple_of(MARKS);
        let [to, width, strength] = if of_shape {
            SHAPE_MARK
        } else if i.is_multiple_of(LONGER_EVERY) {
            LONGER_MARK
        } else {
            MARK
        };
        let (from, scale) = ground(angle, MARKS_FROM);
        let (to, _) = ground(angle, to);
        let lit = (1. - to[0].abs() / MARKS_REACH).max(0.).powf(FADING);
        let lit = lit * (FAR_LEFT + (1. - FAR_LEFT) * scale).min(1.);
        let opacity = (lit * strength * shown).min(1.);
        if opacity < GONE {
            return None;
        }
        let white_by = if of_shape {
            let front = (1. - from[0].abs() / FRONT_REACH).max(0.);
            let front = if angle.cos() > 0. { front } else { 0. };
            SHAPE_WHITER + (1. - SHAPE_WHITER) * front
        } else {
            0.
        };
        Some(Self {
            ends: [from, to].map(|[x, y]| [FEET[0] + x, FEET[1] + y]),
            width: width * scale.max(THINNEST),
            color: color.blend(white().opacity(white_by)).opacity(opacity),
        })
    }
}

/// Where a point of the ground is seen, from the front of the turntable: it is `angle` round it and
/// `away` from its middle, in its radii. And how large what is there looks.
fn ground(angle: f32, away: f32) -> ([f32; 2], f32) {
    let (sin, cos) = angle.sin_cos();
    let scale = 1. / (1. + RECEDES * (1. - away * cos));
    (
        [RADIUS * away * sin * scale, -EYE_LEVEL * (1. - scale)],
        scale,
    )
}

/// As many shapes round it, by the side where they are fewer.
fn short_way(steps: f32) -> f32 {
    let half = COUNT as f32 / 2.;
    (steps + half).rem_euclid(COUNT as f32) - half
}

fn place(form: Form) -> usize {
    let place = Form::ALL.iter().position(|other| *other == form);
    place.unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use state::{Style, Wear};

    use super::*;

    const FRAME: f32 = 1. / 60.;

    fn stage(form: Form) -> Stage {
        let metrics = ui::Theme::dark().metrics;
        let color = gpui::red();
        Stage::new(
            SIDE,
            FEET,
            &metrics,
            Style::Solid,
            form,
            Wear::Nothing,
            color,
        )
    }

    /// At rest, the block at its front.
    fn turntable() -> (Turntable, Stage) {
        let mut table = Turntable {
            others: [Form::Jelly, Form::Onigiri, Form::Gem].map(stage),
            turn: Spring::new(0., motion::TRAVEL),
            front: 0,
            open: Spring::new(1., motion::TRAVEL),
            hand: None,
            turned: false,
            held: Spring::new(0., motion::QUICK),
            speed: 0.,
            before: 0.,
            mark: 0,
            clicks: false,
            hovered: None,
            lit: Form::ALL.map(|_| Spring::new(0., motion::HOVER)),
        };
        let mut front = stage(Form::Block);
        play_on(&mut table, &mut front, 0.1);
        (table, front)
    }

    fn play_on(table: &mut Turntable, front: &mut Stage, seconds: f32) {
        for _ in 0..(seconds / FRAME) as usize {
            table.step(front, Point::default(), FRAME);
        }
    }

    /// Drags it by `by` pixels in `frames`, holds it still for `rests` seconds, and lets go.
    fn drag(table: &mut Turntable, front: &mut Stage, by: f32, frames: usize, rests: f32) {
        table.grab(500.);
        for frame in 1..=frames {
            table.drag(500. + by * frame as f32 / frames as f32);
            table.bring_forward(front);
            table.step(front, Point::default(), FRAME);
        }
        play_on(table, front, rests);
        assert!(table.let_go());
        table.bring_forward(front);
        play_on(table, front, 2.);
    }

    #[test]
    fn the_hand_turns_it_and_it_stops_on_a_shape() {
        for (by, frames, form) in [
            (-DRAG, 20, Form::Jelly),
            (DRAG, 20, Form::Gem),
            (-DRAG * 2., 40, Form::Onigiri),
            (-DRAG * 3., 60, Form::Gem),
            (-DRAG * 4., 80, Form::Block),
            (-DRAG * 0.4, 20, Form::Block),
            // Thrown.
            (-DRAG * 0.4, 4, Form::Jelly),
            (DRAG * 0.4, 4, Form::Gem),
        ] {
            let (mut table, mut front) = turntable();
            let rests = if frames < 10 { 0. } else { 0.2 };
            drag(&mut table, &mut front, by, frames, rests);
            assert_eq!((table.form(), front.form()), (form, form), "{by}");
            assert!(table.turn.is_at_rest(), "{by}");
            let Spot {
                offset, size, lit, ..
            } = front.spot;
            assert!(offset[0].abs() < 0.1 && offset[1].abs() < 0.1, "{by}");
            assert!(size > 0.999 && lit > 0.999, "{by}");
        }
    }

    #[test]
    fn a_click_does_not_turn_it() {
        let (mut table, _) = turntable();
        table.grab(500.);
        assert!(!table.drag(502.) && !table.let_go() && !table.was_turned());
        assert_eq!(table.turn.value(), 0.);
        // Nobody holds it any more.
        assert!(!table.drag(700.));
    }

    #[test]
    fn what_goes_by_under_the_hand_is_not_hovered() {
        let (mut table, _) = turntable();
        assert!(table.hover(Form::Jelly, true));
        table.grab(500.);
        table.drag(400.);
        assert_eq!(table.hovered, None);
        assert!(!table.hover(Form::Onigiri, true));
        assert_eq!(table.hovered, None);
    }

    #[test]
    fn a_trembling_hand_keeps_its_shape() {
        let (mut table, _) = turntable();
        table.grab(500.);
        table.drag(500. - DRAG * 0.56);
        assert_eq!(table.form(), Form::Jelly);
        for by in [0.48, 0.52, 0.47] {
            table.drag(500. - DRAG * by);
            assert_eq!(table.form(), Form::Jelly);
        }
        table.drag(500. - DRAG * 0.44);
        assert_eq!(table.form(), Form::Block);
    }

    #[test]
    fn it_turns_the_short_way() {
        for (form, front) in [(Form::Jelly, 1), (Form::Gem, -1), (Form::Block, 0)] {
            let (mut table, _) = turntable();
            table.turn_to(form);
            assert_eq!((table.front, table.form()), (front, form));
        }
    }

    #[test]
    fn those_that_wait_are_where_they_are_clicked() {
        let (mut table, mut front) = turntable();
        table.turn_to(Form::Onigiri);
        assert!(table.bring_forward(&mut front) && !table.bring_forward(&mut front));
        play_on(&mut table, &mut front, 2.);
        for (i, bounds) in table.waiting() {
            let other = table
                .others
                .iter()
                .find(|other| other.form() == Form::ALL[i]);
            let spot = other.unwrap().spot;
            let feet = [bounds.center().x, bounds.bottom()].map(f32::from);
            assert!((feet[0] - FEET[0] - spot.offset[0]).abs() < 0.1);
            assert!((feet[1] - FEET[1] - spot.offset[1]).abs() < 0.1);
            assert!((f32::from(bounds.size.width) - SIDE * spot.size).abs() < 0.1);
            assert!(spot.lit < 0.31);
        }
    }

    #[test]
    fn it_stays_in_the_window_away_from_the_list_and_the_controls() {
        let width = f32::from(ui::Theme::dark().metrics.settings_window.width);
        for degrees in 0..360 {
            let angle = (degrees as f32).to_radians();
            for i in [0, 1, LONGER_EVERY] {
                let Some(mark) = Mark::new(i, angle, gpui::red(), 1.) else {
                    continue;
                };
                for [x, y] in mark.ends {
                    assert!((140. ..width + 20.).contains(&x), "{degrees} {x}");
                    assert!(y < super::super::DECK_TOP - 8., "{degrees} {y}");
                }
            }
        }
    }

    #[test]
    fn closed_only_the_one_chosen_is_left_at_its_place() {
        let (mut table, mut front) = turntable();
        table.grab(500.);
        table.drag(400.);
        table.bring_forward(&mut front);
        table.close();
        play_on(&mut table, &mut front, 2.);
        assert!(!table.is_shown() && !table.was_turned());
        assert_eq!(front.form(), table.form());
        assert_eq!((front.spot.offset, front.spot.size), ([0., 0.], 1.));
        table.open();
        table.step(&mut front, Point::default(), FRAME);
        for other in &table.others {
            assert!(other.spot.offset[0].abs() < SIDE / 2.);
        }
    }
}
