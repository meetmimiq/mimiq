//! The companion in the app's own windows, larger than life: it acts out what is chosen there.

use std::f32::consts::TAU;

use gpui::{App, Div, Hsla, Pixels, Point, SpringConfig, canvas, div, prelude::*, px};
use jiff::Zoned;
use sound::{Sound, play};
use state::{Form, Presence, Style, Wear};
use ui::{ActiveTheme, Metrics, Spring};

use super::eye::Eye;
use super::eye_shapes::EyeShape;
use super::figure::Figure;
use super::form::Morph;
use super::idle::Idle;
use super::outfit::Outfit;
use super::pose::Pose;
use super::rig::{DESIGN, Geometry, Rig};
use super::timeline::{BLINK_HOLD_MS, BLINK_SHUT, Timeline};
use super::{BREATH_PERIOD, FOLLOW_FOR, SLEEP_BREATH_PERIOD, link, motion};

/// Its side in the settings window.
pub const SIDE: f32 = 178.;
const GAZE_RANGE: f32 = 340.;
/// Its halo is the poster's color, a little lighter. This much of it is left in the dark.
const HALO: f32 = 0.46;
const HALO_LIGHTER: f32 = 0.25;
const HALO_LEFT: f32 = 0.4;
const LIGHT_OUT: SpringConfig = motion::spring(1000., 64.);
const LIGHT_ON: SpringConfig = motion::spring(230., 20.);
/// It looks where a word comes from, then at the word, then where it wants.
const LOOKS_FOR: f32 = 0.9;
const LOOKS_AT: f32 = -0.7;
const LOOKS_AT_IT_AT: f32 = 150.;
const SEEN_AT: f32 = 480.;
const WIDE_EYES: f32 = 1.16;
// It follows how full a button under it is.
const FILL_ENDS: [f32; 2] = [-0.7, 0.7];
const FILL_BELOW: f32 = 0.95;
// How far the eyes move away from each other, in the 200-unit design: wide, for them not to
// touch, and as the two halves of a ∞, for them to overlap a little.
const WIDE_APART: f32 = 5.;
const LOOPS_APART: f32 = -6.7;

// A hop, in pixels per second, and the stretch that goes with it.
const HOP: f32 = -900.;
const SMALL_HOP: f32 = -520.;
const HOP_STRETCH: f32 = 3.;
/// Pressed or told something, it squashes.
const SQUASH: [f32; 2] = [1.8, -2.6];

// Dozing off, to show what it looks like.
const DROWSY_AT: f32 = 700.;
const ASLEEP_AT: f32 = 1500.;
const AWAKE_AT: f32 = 5200.;
const LEFT_EYE_AFTER: f32 = 80.;
const SLEEP_LOOK: [f32; 2] = [0., 0.6];

/// Singing, it bounces this often, in seconds.
const BEAT: f32 = 0.62;

/// How far it goes down to hide, in sides.
const HIDDEN: f32 = 0.63;
/// Out of sight, its light still there behind the floor.
const GONE: f32 = 1.06;
/// It comes out for a copy, smiles for a while, then goes back in for longer.
const FIRST_COPY_AT: f32 = 750.;
const NEXT_COPY_AT: f32 = 2600.;
const SMILES_FOR: f32 = 1500.;
const GULPED: [f32; 2] = [1.25, 0.7];
const GULP_FOR: f32 = 140.;
const RELIEVED_AT: f32 = 1000.;
const PROUD_FOR: f32 = 900.;

/// What it sheds around it.
#[derive(Clone, Copy)]
pub struct Light {
    pub center: [f32; 2],
    pub color: Hsla,
    /// From 0 in the dark to 1, and a little past it as it comes back.
    pub power: f32,
}

/// Where it stands, next to its place.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Spot {
    /// How far its feet are.
    pub offset: [f32; 2],
    /// How large it looks from there, 1 being its size.
    pub size: f32,
    /// How much of the light reaches it, from 0 to 1.
    pub lit: f32,
    /// Where it looks left alone, instead of around it.
    pub looks: Option<[f32; 2]>,
}

impl Spot {
    const PLACE: Self = Self {
        offset: [0., 0.],
        size: 1.,
        lit: 1.,
        looks: None,
    };
}

pub struct Stage {
    rig: Rig,
    timeline: Timeline,
    idle: Idle,
    breath: f32,
    /// Its bottom-right corner when it stands still, at its place.
    anchor: [f32; 2],
    pub spot: Spot,
    outfit: Option<Outfit>,
    cursor: Point<Pixels>,
    cursor_moved_at: f64,
    color: Hsla,
    power: Spring,
    /// How loud it sings, while it does.
    singing: Option<f32>,
    beat_in: f32,
    on_beat: bool,
    /// Under the floor, or coming out of it.
    under: bool,
}

impl Stage {
    /// `side` large, its feet are at `feet`.
    pub fn new(
        side: f32,
        feet: [f32; 2],
        metrics: &Metrics,
        style: Style,
        form: Form,
        wear: Wear,
        color: Hsla,
    ) -> Self {
        let geometry = Geometry::new(&Metrics {
            companion: px(side),
            ..*metrics
        });
        let mut stage = Self {
            rig: Rig::compact(geometry, 0),
            timeline: Timeline::default(),
            idle: Idle::new(),
            breath: 0.,
            anchor: [feet[0] + side / 2., feet[1]],
            spot: Spot::PLACE,
            outfit: None,
            cursor: Point::default(),
            cursor_moved_at: f64::NEG_INFINITY,
            color,
            power: Spring::new(1., LIGHT_ON),
            singing: None,
            beat_in: 0.,
            on_beat: false,
            under: false,
        };
        stage.rig.flat.jump(f32::from(style == Style::Flat));
        stage.rig.form = Morph::new(form);
        stage.wear(wear);
        stage
    }

    pub fn advance(&mut self, cursor: Point<Pixels>, dt: f32) {
        let now = self.timeline.now();
        if cursor != self.cursor {
            self.cursor = cursor;
            self.cursor_moved_at = now;
        }
        let toward = if let Some(look) = self.rig.look_override {
            look
        } else if now - self.cursor_moved_at < FOLLOW_FOR {
            let anchor = [0, 1].map(|axis| self.anchor[axis] + self.spot.offset[axis]);
            self.rig.gaze(anchor, cursor, GAZE_RANGE)
        } else if let Some(look) = self.spot.looks {
            look
        } else {
            self.idle.saccade(now)
        };
        self.rig.look_toward(toward, [0., 0.]);
        if let Some(double) = self.idle.blink(now)
            && !self.timeline.busy()
            && !self.dark()
            && self.singing.is_none()
            && !self.rig.eyes.iter().any(Eye::is_sign)
        {
            for delay in [Some(0.), double.then_some(240.)].into_iter().flatten() {
                self.timeline.blink(0, delay);
                self.timeline.blink(1, delay + 10.);
            }
        }

        self.rig.model(self.outfit);
        self.sing_on(dt);
        let sleep = self.rig.sleep.value();
        let period = BREATH_PERIOD + (SLEEP_BREATH_PERIOD - BREATH_PERIOD) * sleep;
        self.breath = (self.breath + dt * TAU / period) % TAU;
        self.timeline.advance(dt, &mut self.rig);
        if self.rig.body.y.target() > 0. {
            self.under = true;
        }
        if self.dark() {
            self.close_eyes();
        }
        self.rig.step(dt);
        self.power.step(dt);
        let y = &self.rig.body.y;
        if y.target() <= 0. && y.value() <= 0. {
            self.under = false;
        }
    }

    fn sing_on(&mut self, dt: f32) {
        self.on_beat = false;
        let Some(level) = self.singing.filter(|level| *level > 0.) else {
            return;
        };
        self.beat_in -= dt;
        if self.beat_in <= 0. {
            self.beat_in = BEAT;
            self.on_beat = true;
            self.rig.body.scale_x.kick(-0.8 * level);
            self.rig.body.scale_y.kick(1.6 * level);
        }
    }

    /// Shuts its eyes, and its light goes out. It is back above the floor.
    pub fn shut(&mut self) {
        self.turn_off();
        self.rig.body.y.to_with(0., motion::BODY);
    }

    /// Shuts its eyes, and its light goes out, wherever it is.
    pub fn turn_off(&mut self) {
        self.settle();
        self.power.to_with(0., LIGHT_OUT);
        self.close_eyes();
    }

    /// Until `shine`. Its eyes stay shut: a blink or a sign on its way out would open them.
    fn dark(&self) -> bool {
        self.power.target() == 0.
    }

    fn close_eyes(&mut self) {
        for eye in &mut self.rig.eyes {
            if !eye.rests_as(EyeShape::Lens) {
                eye.blink.to_with(BLINK_SHUT, motion::BLINK);
            }
        }
    }

    /// Its light comes back in another color. Whatever it does next opens its eyes.
    pub fn shine(&mut self, color: Hsla) {
        self.color = color;
        self.power.jump(0.);
        self.power.to_with(1., LIGHT_ON);
    }

    /// Follows a word to its place, from below if `from` is 1, from above if it is -1.
    pub fn watch(&mut self, from: f32) {
        self.rig.look_override = Some([0., LOOKS_FOR * from]);
        self.timeline.cue(LOOKS_AT_IT_AT, |rig| {
            rig.look_override = Some([0., LOOKS_AT]);
        });
        self.timeline.cue(SEEN_AT, |rig| rig.look_override = None);
    }

    /// Looks at the end of what fills the button under it, from 0 to 1.
    pub fn look_at_fill(&mut self, fill: f32) {
        let [left, right] = FILL_ENDS;
        self.rig.look_override = Some([left + (right - left) * fill, FILL_BELOW]);
    }

    /// It comes from the middle of its body, when it is at its place.
    pub fn light(&self) -> Light {
        let [right, bottom] = self.anchor;
        let side = self.rig.geometry.companion;
        let y = self.rig.body.y.value().min(HIDDEN * side);
        Light {
            center: [right - side / 2., bottom - side / 2. + y],
            color: self.color,
            power: self.power.value().max(0.),
        }
    }

    /// Back to itself, whatever it was doing.
    fn settle(&mut self) {
        self.timeline.interrupt();
        self.singing = None;
        let rig = &mut self.rig;
        rig.look_override = None;
        rig.sleep.to(0.);
        rig.eye_scale.to_with(1., motion::POP);
        spread(rig, 0.);
        rig.body.scale_x.to_with(1., motion::JELLY);
        rig.body.scale_y.to_with(1., motion::JELLY);
        for eye in &mut rig.eyes {
            eye.blink.to_with(1., motion::BLINK);
        }
        show(rig, &mut self.timeline, [EyeShape::Circle; 2]);
    }

    fn hop(&mut self, speed: f32) {
        self.rig.body.y.kick(speed);
        self.rig.body.scale_y.kick(HOP_STRETCH);
    }

    pub fn squash(&mut self) {
        let [x, y] = SQUASH;
        self.rig.body.scale_x.kick(x);
        self.rig.body.scale_y.kick(y);
    }

    /// Clicked.
    pub fn poke(&mut self) {
        self.rig.wardrobe.christmas.cheer();
        self.hop(HOP);
    }

    pub fn style(&mut self, style: Style) {
        self.settle();
        let flat = f32::from(style == Style::Flat);
        if flat < self.rig.flat.target() {
            self.hop(SMALL_HOP);
        }
        self.rig.flat.to(flat);
    }

    pub fn form(&self) -> Form {
        self.rig.form.form()
    }

    pub fn wear(&mut self, wear: Wear) {
        self.settle();
        self.outfit = Outfit::to_wear(wear, Outfit::of(Zoned::now().date()));
        self.rig.wardrobe.christmas.cheer();
    }

    /// Shows how it falls asleep, then wakes. If it never does, its eyes are wide open.
    pub fn doze(&mut self, sleeps: bool) {
        self.settle();
        if !sleeps {
            self.widen();
            return;
        }
        let timeline = &mut self.timeline;
        timeline.cue(DROWSY_AT, |rig| {
            play(Sound::Yawn);
            for eye in &mut rig.eyes {
                eye.set_shape(EyeShape::Sleepy, motion::SLOW);
            }
        });
        timeline.cue(ASLEEP_AT, |rig| {
            rig.look_override = Some(SLEEP_LOOK);
            rig.sleep.to(1.);
            for eye in &mut rig.eyes {
                eye.set_shape(EyeShape::Closed, motion::SLOW);
            }
        });
        timeline.cue(AWAKE_AT, |rig| {
            play(Sound::Wake);
            rig.look_override = None;
            rig.sleep.to(0.);
            rig.body.scale_y.kick(HOP_STRETCH);
            rig.eyes[1].pop_open();
        });
        timeline.cue(AWAKE_AT + LEFT_EYE_AFTER, |rig| rig.eyes[0].pop_open());
    }

    /// Sings at `level`, from 0 to 1, until something else happens. At 0, not a word.
    pub fn sing(&mut self, level: f32) {
        match self.singing {
            Some(was) => self.rig.body.scale_y.kick((level - was) * 12.),
            None => self.settle(),
        }
        self.singing = Some(level);
        let shape = if level > 0. {
            EyeShape::Arch
        } else {
            EyeShape::Closed
        };
        show(&mut self.rig, &mut self.timeline, [shape; 2]);
    }

    /// Whether it starts a note.
    pub fn on_beat(&self) -> bool {
        self.on_beat
    }

    /// Its eyes widen while it waits for the shortcut's keys.
    pub fn listen(&mut self, listening: bool) {
        self.settle();
        if listening {
            self.widen();
        }
    }

    fn widen(&mut self) {
        self.rig.eye_scale.to_with(WIDE_EYES, motion::POP);
        spread(&mut self.rig, WIDE_APART);
    }

    /// Got what it was waiting for.
    pub fn rejoice(&mut self) {
        self.settle();
        self.hop(HOP);
        show(&mut self.rig, &mut self.timeline, [EyeShape::Arch; 2]);
        self.timeline.when(
            PROUD_FOR,
            |_| false,
            |rig, timeline| show(rig, timeline, [EyeShape::Circle; 2]),
        );
    }

    /// Goes down through the floor, out of sight but for the top of its head, or comes back.
    pub fn hide(&mut self, hidden: bool) {
        self.settle();
        let side = self.rig.geometry.companion;
        let y = &mut self.rig.body.y;
        if hidden {
            y.to_with(HIDDEN * side, motion::TRAVEL);
        } else if y.target() > 0. {
            y.to_with(0., motion::BODY);
            self.hop(SMALL_HOP);
        }
    }

    /// Stays, or goes out of sight, for good or until the next copy.
    pub fn attend(&mut self, presence: Presence) {
        self.hide(false);
        if presence == Presence::Always {
            return;
        }
        let gone = GONE * self.rig.geometry.companion;
        self.rig.body.y.to_with(gone, motion::TRAVEL);
        if presence == Presence::OnCopy {
            come_out(&mut self.timeline, FIRST_COPY_AT);
        }
    }

    /// Its eyes join into a ∞ when it remembers for ever.
    pub fn remember(&mut self, forever: bool) {
        self.settle();
        if forever {
            spread(&mut self.rig, LOOPS_APART);
            let loops = [EyeShape::LoopLeft, EyeShape::LoopRight];
            show(&mut self.rig, &mut self.timeline, loops);
        }
    }

    /// Asked to forget everything: "?!"
    pub fn doubt(&mut self) {
        self.settle();
        self.squash();
        let signs = [EyeShape::Question, EyeShape::Exclamation];
        show(&mut self.rig, &mut self.timeline, signs);
    }

    /// Swallows it all, and feels lighter.
    pub fn forget(&mut self) {
        self.settle();
        show(&mut self.rig, &mut self.timeline, [EyeShape::Cross; 2]);
        let [x, y] = GULPED;
        self.rig.body.scale_x.to_with(x, motion::GULP);
        self.rig.body.scale_y.to_with(y, motion::GULP);
        self.timeline.cue(GULP_FOR, |rig| {
            rig.body.scale_x.to_with(1., motion::JELLY);
            rig.body.scale_y.to_with(1., motion::JELLY);
        });
        self.timeline.when(
            RELIEVED_AT,
            |_| false,
            |rig, timeline| show(rig, timeline, [EyeShape::Arch; 2]),
        );
    }

    /// What lights its body up towards its edge.
    pub fn halo(&self) -> Hsla {
        let lit = HALO_LEFT + (1. - HALO_LEFT) * self.power.value().clamp(0., 1.);
        self.color
            .blend(gpui::white().opacity(HALO_LIGHTER))
            .opacity(HALO * lit)
    }

    /// Cut by the floor as it goes through.
    pub fn body(&self, cx: &App) -> Div {
        let look = [0, 1].map(|axis| self.rig.look[axis].value());
        let pose = Pose::new(&self.rig, self.anchor, self.breath.sin());
        let figure = Figure::new(
            &self.rig,
            pose.zoomed(self.spot.size).moved(self.spot.offset),
            link::offsets(&self.rig, look),
            self.halo(),
            &cx.theme().colors,
        )
        .in_light(self.spot.lit);
        div()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .h(px(self.anchor[1]))
            .when(self.under, |above| above.overflow_hidden())
            .child(
                canvas(
                    |_, _, _| (),
                    move |_, _, window, _| {
                        figure.paint_body(window);
                        figure.paint_eyes(window);
                    },
                )
                .absolute()
                .size_full(),
            )
    }
}

/// For a copy, in `after` ms, then for the next ones.
fn come_out(timeline: &mut Timeline, after: f32) {
    timeline.when(
        after,
        |_| false,
        |rig, timeline| {
            rig.body.y.to_with(0., motion::BODY);
            rig.body.scale_y.kick(HOP_STRETCH);
            show(rig, timeline, [EyeShape::Arch; 2]);
            timeline.cue(SMILES_FOR, |rig| {
                let gone = GONE * rig.geometry.companion;
                rig.body.y.to_with(gone, motion::TRAVEL);
            });
            come_out(timeline, SMILES_FOR + NEXT_COPY_AT);
        },
    );
}

/// Moves each eye `apart` from its place, away from the other.
fn spread(rig: &mut Rig, apart: f32) {
    let apart = apart * rig.geometry.companion / DESIGN;
    let [left, right] = rig.geometry.eyes;
    for (eye, x) in rig.eyes.iter_mut().zip([left[0] - apart, right[0] + apart]) {
        eye.x.to_with(x, motion::EYES);
    }
}

/// Turns the eyes into `shapes`. Signs don't morph: they come and go in a blink.
fn show(rig: &mut Rig, timeline: &mut Timeline, shapes: [EyeShape; 2]) {
    let signs = shapes.iter().any(|shape| shape.is_sign());
    if !signs && !rig.eyes.iter().any(Eye::is_sign) {
        for (eye, shape) in rig.eyes.iter_mut().zip(shapes) {
            eye.set_shape(shape, motion::MORPH);
        }
        return;
    }
    for eye in &mut rig.eyes {
        eye.blink.to_with(BLINK_SHUT, motion::BLINK);
    }
    timeline.cue(BLINK_HOLD_MS, move |rig| {
        for (eye, shape) in rig.eyes.iter_mut().zip(shapes) {
            eye.x.jump(eye.x.target());
            eye.jump_shape(shape);
            eye.blink.to_with(1., motion::POP);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f32 = 1. / 60.;

    fn stage() -> Stage {
        let metrics = ui::Theme::dark().metrics;
        let color = gpui::red();
        Stage::new(
            SIDE,
            [452., 412.],
            &metrics,
            Style::Solid,
            Form::Block,
            Wear::Nothing,
            color,
        )
    }

    fn play_on(stage: &mut Stage, seconds: f32) {
        for _ in 0..(seconds / FRAME) as usize {
            stage.advance(Point::default(), FRAME);
        }
    }

    fn looks(stage: &Stage) -> [Option<EyeShape>; 2] {
        [0, 1].map(|i| {
            let eye = &stage.rig.eyes[i];
            EyeShape::ALL
                .into_iter()
                .find(|&shape| eye.looks_like(shape))
        })
    }

    #[test]
    fn whatever_comes_next_it_is_itself_again() {
        let mut stage = stage();
        let acts: [fn(&mut Stage); 8] = [
            |stage| stage.doze(true),
            |stage| stage.sing(0.7),
            |stage| stage.hide(true),
            |stage| stage.remember(true),
            Stage::doubt,
            Stage::forget,
            |stage| stage.attend(Presence::OnCopy),
            |stage| stage.attend(Presence::Never),
        ];
        for act in acts {
            for seconds in [0.03, 0.12, 2.] {
                act(&mut stage);
                play_on(&mut stage, seconds);
                stage.shut();
                play_on(&mut stage, 0.12);
                assert!(stage.rig.eyes.iter().all(|eye| eye.blink.value() < 0.2));
                stage.shine(gpui::blue());
                stage.wear(Wear::Nothing);
                stage.watch(1.);
                play_on(&mut stage, 1.5);
                assert!(stage.rig.look_override.is_none());
                assert!((stage.light().power - 1.).abs() < 0.01);
                assert_eq!(looks(&stage), [Some(EyeShape::Circle); 2]);
                assert!(stage.rig.eyes.iter().all(|eye| eye.blink.target() > 0.));
                assert!(stage.rig.body.y.value().abs() < 1. && !stage.under);
                let homes = stage.rig.geometry.eyes;
                assert!((0..2).all(|i| stage.rig.eyes[i].x.target() == homes[i][0]));
            }
        }
    }

    #[test]
    fn turned_off_under_the_floor_it_stays_there() {
        let mut stage = stage();
        stage.hide(true);
        play_on(&mut stage, 2.);
        stage.turn_off();
        play_on(&mut stage, 0.5);
        assert!(stage.rig.body.y.value() > HIDDEN * SIDE - 1.);
        assert!(stage.light().power < 0.01);
        assert!(stage.rig.eyes.iter().all(|eye| eye.blink.value() < 0.2));
    }

    #[test]
    fn its_feet_stay_on_the_ground_from_a_poster_to_another() {
        let mut stage = stage();
        stage.shut();
        for frame in 0..60 {
            if frame == 7 {
                assert!(stage.light().power < 0.15);
                stage.shine(gpui::blue());
                stage.remember(true);
                stage.watch(-1.);
            }
            stage.advance(Point::default(), FRAME);
            assert_eq!(stage.rig.body.y.value(), 0.);
        }
    }

    #[test]
    fn its_eyes_say_what_was_chosen() {
        let mut stage = stage();
        stage.remember(true);
        play_on(&mut stage, 0.5);
        let loops = [EyeShape::LoopLeft, EyeShape::LoopRight];
        assert_eq!(looks(&stage), loops.map(Some));
        stage.forget();
        play_on(&mut stage, 0.5);
        assert_eq!(looks(&stage), [Some(EyeShape::Cross); 2]);
        play_on(&mut stage, 1.5);
        assert_eq!(looks(&stage), [Some(EyeShape::Arch); 2]);
    }

    #[test]
    fn it_dozes_off_and_wakes() {
        let mut stage = stage();
        stage.doze(true);
        play_on(&mut stage, 3.);
        assert!(stage.rig.sleep.value() > 0.8);
        assert_eq!(looks(&stage), [Some(EyeShape::Closed); 2]);
        play_on(&mut stage, 5.);
        assert!(stage.rig.sleep.value() < 0.1);
        assert_eq!(looks(&stage), [Some(EyeShape::Circle); 2]);
    }

    #[test]
    fn it_only_comes_out_for_copies() {
        for (presence, copies, stays) in [
            (Presence::Always, 0, true),
            (Presence::OnCopy, 3, false),
            (Presence::Never, 0, false),
        ] {
            let mut stage = stage();
            stage.attend(presence);
            let (mut out, mut outings) = (true, 0);
            for _ in 0..(11. / FRAME) as usize {
                stage.advance(Point::default(), FRAME);
                let y = stage.rig.body.y.value();
                let was = out;
                out = if out { y < SIDE } else { y < 1. };
                outings += usize::from(out && !was);
                // Cut by the floor as soon as it goes through.
                assert!(stage.under || y < 3.);
            }
            assert_eq!((outings, out), (copies, stays), "{presence:?}");
        }
    }

    #[test]
    fn it_sings_louder_or_not_at_all() {
        let mut stage = stage();
        for (level, beats) in [(0., 0), (1., 2)] {
            stage.sing(level);
            let heard = (0..60).filter(|_| {
                stage.advance(Point::default(), FRAME);
                stage.on_beat()
            });
            assert_eq!(heard.count(), beats);
        }
    }
}
