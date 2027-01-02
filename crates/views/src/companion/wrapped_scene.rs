//! The stage of Mimiq Wrapped, and the score of its moments: what comes on how many
//! milliseconds after a moment began, and where, in pixels from the top-left corner of the
//! panel's inside. The eyes play every moment: they gulp what was said, drop each moment's figure
//! into a row of chips at the bottom, and the chips open into the summary's tiles at the end.

use std::f32::consts::PI;

use gpui::{FontWeight, Hsla, SharedString, SpringConfig, rgba};
use sound::{Sound, play, play_note, play_run, play_with};
use state::{Kind, Wrapped};
use ui::Spring;

use super::eye_shapes::EyeShape;
use super::filter::kind_label;
use super::mimic::{Paint, is_light};
use super::motion::{self, spring};
use super::panel::BORDER;
use super::pet::HEARTBEATS;
use super::rig::Rig;
use super::wrapped::{
    MONTHS, at_night, between_label, grouped, hex_label, hour_label, intro, per_day_label,
    times_label,
};
use super::{lerp, noise};

/// The stage's physics step, the springs' own, in ms.
const STEP: f32 = 1000. / 240.;
const SALT: usize = 7;

/// The stage's margin, on both sides.
pub const INSET: f32 = 16.;
const LABEL_Y: f32 = 49.;
/// A label by the eyes, small at the top left.
const LABEL_BESIDE: f32 = 30.;
const TOP_EYES: [f32; 2] = [17., 6.5];
const DOCK_BOTTOM: f32 = 26.;
pub const DOCK_GAP: f32 = 6.;
pub const CHIP_TEXT: f32 = 11.5;
pub const CHIP_PADDING: [f32; 2] = [10., 4.];
pub const CHIP_HEIGHT: f32 = 22.;
/// What comes before a chip's words: an app's icon, or a color's dot.
pub const CHIP_ICON: f32 = 13.;
pub const CHIP_DOT: f32 = 8.;
pub const CHIP_MARK_GAP: f32 = 5.;

pub const SAID: f32 = 14.;
pub const NOTE: f32 = 12.5;
pub const SMALL: f32 = 11.;
const RISE: f32 = 8.;
pub const BLURRED: f32 = 8.;
const FIGURE_FROM: f32 = 1.5;
/// A figure's first glyph starts this share of its size in from its left.
const BEARING: f32 = 0.04;
/// Figures are set this tight, in ems.
pub const TIGHT: f32 = -0.045;
/// Eyes this big are squashed no wider than leaves this many radii between their centres, or
/// they would merge.
const BIG_EYES: f32 = 12.;
const SQUASH_ROOM: f32 = 2.5;
const GULPED_SCALE: f32 = 0.05;
const GULPED_BLUR: f32 = 6.;
const GULP_FADES: f32 = 140.;
const GULP_GONE: f32 = 600.;
const DOCKED_SCALE: f32 = 0.2;
const DOCK_FADES: f32 = 260.;
const DOCK_LANDS: f32 = 300.;
const DOCK_GONE: f32 = 800.;
const CHIP_FROM: f32 = 0.5;

const GRAVITY: f32 = 2200.;
const DROP_GRAVITY: f32 = 2600.;
/// Seconds a dot takes to light up or out.
const LIGHTS_IN: f32 = 0.3;

// Copies: a dot for so many copies, piled by month in two columns.
pub const DOT: f32 = 9.;
const DOT_PITCH: f32 = 11.;
const MONTHS_BASE: f32 = 386.;
const MAX_DOTS: usize = 260;
const MAX_PILE: usize = 30;
// Apps: the same dots, sorted again into a pile for each app.
const APPS_BASE: f32 = 382.;
/// When the first one leaves for its app.
const SORTS_AFTER: f32 = 450.;
const COLUMN_GAP: f32 = 14.;
const PER_LINE: usize = 6;
/// Fewer side by side when the piles fit taller.
const MIN_PER_LINE: usize = 5;
/// The tallest pile's height, as near as the dots allow.
const PILE_HEIGHT: f32 = 182.;
const MIN_PITCH: f32 = 5.;
const APP_ICON: f32 = 22.;
const APP_FIGURE: f32 = 56.;
/// The top app's icon and the gap after it, beside its name, as shares of the name's size.
pub const APP_FIGURE_ICON: f32 = 44. / 56.;
pub const APP_FIGURE_GAP: f32 = 12. / 56.;
// Kinds: a bar for each, the first one pushed out by the eyes.
const BARS_TOP: f32 = 200.;
const BAR_PITCH: f32 = 46.;
pub const BAR_HEIGHT: f32 = 36.;
const BAR_LENGTH: f32 = 250.;
const BAR_TEXT: f32 = 13.;
/// The pushed bar ends this far from the eye pushing it.
const PUSH_GAP: f32 = 6.;
const SHOWN_KINDS: usize = 5;
// Hours.
const HOURS_BASE: f32 = 392.;
const HOURS_HEIGHT: f32 = 146.;
const HOUR_GAP: f32 = 4.;
// The clip used the most, held up on a card.
pub const CARD_HEIGHT: f32 = 176.;
const CARD_Y: f32 = 160.;
const CARD_FROM: f32 = -150.;
// Colors.
const SWATCHES: usize = 4;
pub const SWATCH: f32 = 62.;
const FLOOD_RADIUS: f32 = 640.;
/// Shrinking back under this, the color lets the words and the eyes go.
const FLOOD_LETS_GO: f32 = 280.;
const FLOOD_LEFT: f32 = 4.;
/// The eyes by the color's name, their middle this far in from the right margin, and the room
/// they take from it.
const COLOR_EYES: [f32; 2] = [22., 50.];
// Summary.
const TILE_GAP: f32 = 8.;
const ROWS: [[f32; 2]; 3] = [[72., 110.], [190., 106.], [304., 106.]];
const BUTTONS_Y: f32 = 446.;
const UNFOLDS_EVERY: f32 = 130.;

const SOFT: SpringConfig = spring(260., 30.);
const FLOOD: SpringConfig = spring(90., 15.);
const RETRACT: SpringConfig = spring(150., 24.);
const UNFOLD: SpringConfig = spring(190., 21.);
const HOP_ALONG: SpringConfig = spring(26., 9.);
const PUSH: SpringConfig = spring(70., 15.);
const HOUR_GROWS: SpringConfig = spring(300., 22.);
const CARD_FALLS: SpringConfig = spring(60., 10.);
const CARD_FADES: SpringConfig = spring(20., 9.);

/// The notes the dots fall on, in turn.
const RAIN: [i32; 7] = [0, 3, 1, 4, 2, 5, -1];
/// How far apart the notes of a run are, in ms.
const RUN_EVERY: f32 = 44.;
/// How many notes the tallest hour is above the lowest ones, and where these start.
const HOUR_NOTES: f32 = 9.;
const LOWEST_HOUR: i32 = -5;
/// The eyes hop along the hours, touching them every pi times this.
const STRIDE: f32 = 9.;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Moment {
    Year,
    Copies,
    Apps,
    Kinds,
    Hours,
    MostUsed,
    Colors,
    Summary,
}

impl Moment {
    /// Those the year has something to say on.
    pub fn of(wrapped: &Wrapped) -> Vec<Self> {
        if wrapped.copies == 0 {
            return vec![Self::Year];
        }
        [
            (Self::Year, true),
            (Self::Copies, true),
            (Self::Apps, !wrapped.apps.is_empty()),
            (Self::Kinds, true),
            (Self::Hours, true),
            (Self::MostUsed, wrapped.most_used.is_some()),
            (Self::Colors, !wrapped.colors.is_empty()),
            (Self::Summary, true),
        ]
        .into_iter()
        .filter_map(|(moment, shown)| shown.then_some(moment))
        .collect()
    }

    /// How far up the scale it sounds: a note higher than the one before.
    fn note(self) -> i32 {
        self as i32 - Self::Copies as i32
    }

    /// Whether it leaves a chip at the bottom, for the summary.
    fn docks(self) -> bool {
        !matches!(self, Self::Year | Self::Summary)
    }
}

/// What a text is written in, on the panel or on the color filling it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tone {
    Text,
    Muted,
    Accent,
}

pub enum Look {
    Words {
        text: SharedString,
        size: f32,
        tone: Tone,
        /// Wrapped across the stage, centred.
        wrap: bool,
    },
    /// Words whose end lights up in the accent.
    Lit {
        start: SharedString,
        end: SharedString,
    },
    Figure {
        text: SharedString,
        size: f32,
        tone: Tone,
    },
    /// The top app's icon and name, its name `size` big.
    App {
        size: f32,
    },
    /// The icon of an app, or of all the others past the top ones.
    Icon {
        app: usize,
        size: f32,
    },
    Legend {
        text: SharedString,
    },
    Swatch(u32),
    Card,
    Chip {
        moment: Moment,
        text: SharedString,
    },
    Buttons,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Role {
    /// Gulped by the eyes when the moment goes.
    Said,
    /// Goes down into the row below as the moment's chip.
    Figure(Moment),
    Chip(Moment),
    Card,
    Buttons,
    /// On its way out.
    Leaving,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Id(u32);

/// Something on stage: words, a figure, a picture, a chip.
pub struct Actor {
    id: Id,
    role: Role,
    pub look: Look,
    /// Which of its points is at `x`: 0 its left, 0.5 its middle, 1 its right. Its middle is
    /// at `y`.
    pub anchor: f32,
    /// Measured, for what is placed by it.
    pub width: f32,
    pub x: Spring,
    pub y: Spring,
    pub scale: Spring,
    pub opacity: Spring,
    pub blur: Spring,
    /// From 0 to 1: a chip just added, or a note's end lit.
    pub lit: Spring,
    /// Coming on, it rises from this far below.
    rise: f32,
    /// Coming on, it lands from this big.
    pop_from: Option<f32>,
    shows_at: f32,
    fades_at: f32,
    gone_at: f32,
}

impl Actor {
    fn tick(&mut self, now: f32, dt: f32) {
        if now >= self.shows_at {
            self.shows_at = f32::INFINITY;
            self.opacity.to_with(1., motion::QUICK);
            self.blur.to_with(0., motion::QUICK);
            if self.rise != 0. {
                let y = self.y.target();
                self.y.jump(y + self.rise);
                self.y.to_with(y, SOFT);
            }
            if let Some(from) = self.pop_from.take() {
                self.scale.jump(from);
                self.scale.to_with(1., motion::POP);
            }
        }
        if now >= self.fades_at {
            self.fades_at = f32::INFINITY;
            self.opacity.to_with(0., motion::QUICK);
        }
        for spring in [
            &mut self.x,
            &mut self.y,
            &mut self.scale,
            &mut self.opacity,
            &mut self.blur,
            &mut self.lit,
        ] {
            spring.step(dt);
        }
    }

    fn is_chip(&self) -> bool {
        matches!(self.role, Role::Chip(_))
    }
}

/// A dot standing for some copies: spat out by the eyes, piled up, sorted again, dropped.
pub struct Dot {
    pub x: f32,
    pub y: f32,
    pub size: f32,
    /// From 0 to 1, in the accent.
    pub lit: f32,
    vx: f32,
    vy: f32,
    to: [f32; 2],
    size_to: f32,
    lit_to: f32,
    lights_at: f32,
    group: usize,
    flying: bool,
    landed: bool,
    falling: bool,
    /// Sorted again: when, where to, in which group, how big, and how much higher it is thrown.
    sorts_at: f32,
    sorted: ([f32; 2], usize, f32, f32),
    drops_at: f32,
}

impl Dot {
    fn new(to: [f32; 2], group: usize) -> Self {
        Self {
            x: to[0],
            y: to[1],
            size: DOT,
            lit: 0.,
            vx: 0.,
            vy: 0.,
            to,
            size_to: DOT,
            lit_to: 0.,
            lights_at: f32::INFINITY,
            group,
            flying: false,
            landed: false,
            falling: false,
            sorts_at: f32::INFINITY,
            sorted: (to, group, DOT, 0.),
            drops_at: f32::INFINITY,
        }
    }

    pub fn shown(&self) -> bool {
        self.flying || self.landed || self.falling
    }

    /// Throws it up at `vy`, or as fast as it takes to reach its place, and across at the speed
    /// that lands it there.
    fn throw(&mut self, vy: f32) {
        let fall = self.to[1] - self.y;
        let vy = vy.min(-(2. * GRAVITY * (-fall).max(0.)).sqrt());
        let time = (-vy + (vy * vy + 2. * GRAVITY * fall).max(0.).sqrt()) / GRAVITY;
        self.vy = vy;
        self.vx = (self.to[0] - self.x) / time.max(STEP / 1000.);
        self.flying = true;
        self.landed = false;
    }

    /// Whether it lands now.
    fn tick(&mut self, now: f32, dt: f32, eyes: [f32; 2]) -> bool {
        if now >= self.lights_at {
            self.lights_at = f32::INFINITY;
            self.lit_to = 1.;
        }
        self.lit = approach(self.lit, self.lit_to, dt / LIGHTS_IN);
        self.size = approach(self.size, self.size_to, dt * DOT / LIGHTS_IN);
        if now >= self.sorts_at {
            self.sorts_at = f32::INFINITY;
            let (to, group, size, thrown) = self.sorted;
            if !self.shown() {
                [self.x, self.y] = eyes;
            }
            self.to = to;
            self.group = group;
            self.size_to = size;
            self.throw(-(2. * GRAVITY * (self.y - to[1] + 30.).max(0.)).sqrt() - thrown);
        }
        if now >= self.drops_at && self.shown() && !self.falling {
            self.falling = true;
        }
        if self.falling {
            self.vy += DROP_GRAVITY * dt;
            self.y += self.vy * dt;
            return false;
        }
        if !self.flying {
            return false;
        }
        self.x += self.vx * dt;
        self.vy += GRAVITY * dt;
        self.y += self.vy * dt;
        if self.y >= self.to[1] && self.vy > 0. {
            [self.x, self.y] = self.to;
            self.flying = false;
            self.landed = true;
            return true;
        }
        false
    }
}

/// A bar for a kind of clip, as long as its share.
pub struct Bar {
    pub label: SharedString,
    pub label_width: f32,
    pub y: f32,
    pub width: Spring,
    pub lit: bool,
    length: f32,
    grows_at: f32,
    shrinks_at: f32,
    grows: SpringConfig,
}

/// An hour of the day, as tall as its copies.
pub struct HourBar {
    pub x: f32,
    pub width: f32,
    pub height: f32,
    pub grown: Spring,
    pub lit: f32,
    lit_to: f32,
    grows_at: f32,
    /// How far down it has fallen.
    pub fall: f32,
    speed: f32,
    drops_at: f32,
}

impl HourBar {
    pub fn top(&self) -> f32 {
        HOURS_BASE - self.height * self.grown.value().max(0.)
    }

    pub fn base() -> f32 {
        HOURS_BASE
    }
}

/// The color copied the most, filling the panel from the eyes.
pub struct Flood {
    pub color: Hsla,
    pub x: Spring,
    pub y: Spring,
    pub radius: Spring,
    retracting: bool,
    gone_at: f32,
}

/// A summary's tile, grown out of a chip.
pub struct Tile {
    pub moment: Moment,
    /// The chip it was.
    pub was: Look,
    pub x: Spring,
    pub y: Spring,
    pub width: Spring,
    pub height: Spring,
    /// Its full size.
    pub size: [f32; 2],
    /// From 0 to 1 as its content comes in.
    pub content: Spring,
    content_at: f32,
}

/// Where the eyes are sent: their centres, and their radius.
#[derive(Clone, Copy, Debug)]
pub struct Placement {
    pub at: [[f32; 2]; 2],
    pub radius: f32,
}

/// The apps' piles: how many dots in each, how wide, how many dots side by side, and how far
/// apart.
struct Columns {
    counts: Vec<usize>,
    width: f32,
    per_line: usize,
    pitch: f32,
}

impl Columns {
    fn x(&self, column: usize) -> f32 {
        INSET + column as f32 * (self.width + COLUMN_GAP)
    }

    fn middle(&self, column: usize) -> f32 {
        self.x(column) + self.width / 2.
    }

    /// A dot's size: smaller as they are closer together.
    fn dot(&self) -> f32 {
        DOT * self.pitch / DOT_PITCH
    }

    fn top(&self, column: usize) -> f32 {
        APPS_BASE - (self.counts[column].saturating_sub(1) / self.per_line) as f32 * self.pitch
    }
}

/// Measures text, as shaped in the app's font.
pub trait Measure {
    fn width(&self, text: &str, size: f32, weight: FontWeight) -> f32;

    /// A figure's, set tight.
    fn figure(&self, text: &str, size: f32) -> f32 {
        self.width(text, size, FontWeight::SEMIBOLD) + TIGHT * size * text.chars().count() as f32
    }
}

/// A moment's window of time in a step: what falls in it happens now.
#[derive(Clone, Copy)]
struct Beats {
    from: f32,
    to: f32,
}

impl Beats {
    fn at(self, ms: f32) -> bool {
        self.from <= ms && ms < self.to
    }
}

pub struct Scene {
    /// The panel's inside.
    pub size: [f32; 2],
    /// The panel, whose bottom-right corner the eyes are placed from.
    panel: [f32; 2],
    /// Words take it on the color filling the panel.
    ink: Hsla,
    time: f32,
    /// When the moment shown began.
    began: f32,
    carry: f32,
    pub moment: Moment,
    /// How long the moment shown plays.
    lasts: f32,
    next_id: u32,
    pub actors: Vec<Actor>,
    label: Option<Id>,
    figure: Option<Id>,
    note: Option<Id>,
    /// When the summary's eyes come back to the top, once the color has gone back into its
    /// chip, and how many tiles it then unfolds.
    unfolds: (f32, usize),
    pub dots: Vec<Dot>,
    piles: [usize; 12],
    pub per_dot: usize,
    landed: usize,
    counting: Option<usize>,
    columns: Option<Columns>,
    pub bars: Vec<Bar>,
    pushing: bool,
    bars_gone_at: f32,
    pub hours: Vec<HourBar>,
    /// The eyes hop along the hours' tops, this far across.
    path: Option<Spring>,
    pub flood: Option<Flood>,
    /// From 0 to 1 as the color covers the panel: words then show on it.
    pub flooded: Spring,
    pub tiles: Vec<Tile>,
    pub eyes: Placement,
    squash_at: f32,
    seed: usize,
}

impl Scene {
    pub fn new(rig: &Rig, wrapped: &Wrapped, ink: Hsla) -> Self {
        let panel = rig.geometry.panel;
        let size = panel.map(|side| side - 2. * BORDER);
        let per_dot = per_dot(&wrapped.months);
        Self {
            size,
            panel,
            ink,
            time: 0.,
            began: 0.,
            carry: 0.,
            moment: Moment::Year,
            lasts: 1.,
            next_id: 0,
            actors: Vec::new(),
            label: None,
            figure: None,
            note: None,
            unfolds: (0., 0),
            dots: Vec::new(),
            piles: wrapped.months.map(|copies| pile(copies, per_dot)),
            per_dot,
            landed: 0,
            counting: None,
            columns: None,
            bars: Vec::new(),
            pushing: false,
            bars_gone_at: f32::INFINITY,
            hours: Vec::new(),
            path: None,
            flood: None,
            flooded: Spring::new(0., motion::SLIDE),
            tiles: Vec::new(),
            eyes: Placement {
                at: [[size[0] / 2. - 40., 128.], [size[0] / 2. + 40., 128.]],
                radius: 30.,
            },
            squash_at: f32::INFINITY,
            seed: wrapped.year as usize,
        }
    }

    /// An empty stage, to start again from a moment further on or back, with the chips of those
    /// before it already in their row.
    pub fn again(
        &self,
        rig: &Rig,
        wrapped: &Wrapped,
        before: &[Moment],
        measure: &dyn Measure,
    ) -> Self {
        let mut scene = Self::new(rig, wrapped, self.ink);
        scene.eyes = self.eyes;
        for moment in before.iter().filter(|moment| moment.docks()) {
            let chip = scene.chip(*moment, wrapped, measure);
            if let Some(chip) = scene.actor(chip) {
                chip.opacity.jump(1.);
                chip.blur.jump(0.);
                chip.scale.jump(1.);
                chip.lit.jump(0.);
                chip.pop_from = None;
                chip.shows_at = f32::INFINITY;
            }
        }
        scene.fit_dock(true);
        scene
    }

    /// From 0 to 1 as the moment shown plays.
    pub fn progress(&self) -> f32 {
        ((self.time - self.began) / self.lasts).clamp(0., 1.)
    }

    /// Plays `to` on from `from`, the moment before it.
    pub fn follow(
        &mut self,
        from: Moment,
        to: Moment,
        rig: &mut Rig,
        wrapped: &Wrapped,
        measure: &dyn Measure,
    ) {
        self.leave(from, to, rig, wrapped, measure);
        self.begin(to, 0., rig);
    }

    /// Plays `moment` after `delay` ms.
    pub fn begin(&mut self, moment: Moment, delay: f32, rig: &mut Rig) {
        self.moment = moment;
        self.began = self.time + delay;
        self.lasts = 1.;
        self.label = None;
        self.figure = None;
        self.note = None;
        for eye in &mut rig.eyes {
            eye.set_shape(EyeShape::Circle, motion::MORPH);
        }
    }

    pub fn advance(&mut self, dt: f32, rig: &mut Rig, wrapped: &Wrapped, measure: &dyn Measure) {
        self.carry += dt * 1000.;
        while self.carry >= STEP {
            self.carry -= STEP;
            let beats = Beats {
                from: self.time - self.began,
                to: self.time + STEP - self.began,
            };
            self.play(beats, rig, wrapped, measure);
            self.time += STEP;
            self.tick(rig);
        }
    }

    fn play(&mut self, b: Beats, rig: &mut Rig, wrapped: &Wrapped, measure: &dyn Measure) {
        if b.at(0.) && self.moment.docks() {
            play_note(Sound::Scene, self.moment.note());
        }
        match self.moment {
            Moment::Year => self.year(b, rig, wrapped, measure),
            Moment::Copies => self.copies(b, rig, wrapped, measure),
            Moment::Apps => self.apps(b, rig, wrapped, measure),
            Moment::Kinds => self.kinds(b, rig, wrapped, measure),
            Moment::Hours => self.hours(b, rig, wrapped, measure),
            Moment::MostUsed => self.most_used(b, rig, wrapped, measure),
            Moment::Colors => self.colors(b, rig, wrapped, measure),
            Moment::Summary => self.summary(b, rig, wrapped, measure),
        }
    }

    fn year(&mut self, b: Beats, rig: &mut Rig, wrapped: &Wrapped, measure: &dyn Measure) {
        let middle = self.size[0] / 2.;
        if b.at(0.) {
            self.lasts = 900.;
            self.eyes_to(rig, [middle, 128.], 80., 30., 0.);
            if wrapped.copies == 0 {
                shapes(rig, [EyeShape::Sleepy; 2]);
            }
            self.said("Your year with Mimiq", [middle, 214.], SAID, 0.5, 0.);
            play(Sound::Hello);
        }
        // Its eyes open on each syllable of its name.
        if b.at(40.) {
            squash(rig, 0.9, 1.14);
        }
        if b.at(150.) {
            let year = wrapped.year.to_string();
            let size = self.fit(&year, 132., measure);
            let year = self.add(
                Look::Figure {
                    text: year.into(),
                    size,
                    tone: Tone::Text,
                },
                Role::Said,
                0.5,
                [middle, 296.],
            );
            self.pop_in(year, 1.6);
            play(Sound::Stamp);
        }
        if b.at(205.) {
            squash(rig, 0.8, 1.25);
        }
        if b.at(340.) {
            let note = self.add(
                Look::Words {
                    text: intro(wrapped).into(),
                    size: NOTE,
                    tone: Tone::Muted,
                    wrap: true,
                },
                Role::Said,
                0.5,
                [middle, 384.],
            );
            self.appear(note, RISE, 0.);
        }
    }

    fn copies(&mut self, b: Beats, rig: &mut Rig, wrapped: &Wrapped, measure: &dyn Measure) {
        let [width, _] = self.size;
        let best = wrapped.busiest_month().unwrap_or_default();
        let launches: usize = self.piles.iter().sum();
        let end = 1250. + launches as f32 * 6. + 700.;
        if b.at(0.) {
            self.lasts = end + 600.;
            self.dots = self.month_dots();
            self.landed = 0;
        }
        if b.at(420.) {
            self.eyes_to(rig, [INSET + 10., LABEL_Y], TOP_EYES[0], TOP_EYES[1], 520.);
        }
        if b.at(800.) {
            squash(rig, 1.25, 0.75);
            play(Sound::Perch);
            self.label = Some(self.said(
                "This year you copied",
                [INSET + LABEL_BESIDE, LABEL_Y],
                SAID,
                0.,
                0.,
            ));
        }
        if b.at(900.) {
            let total = grouped(wrapped.copies);
            let size = self.fit(&total, 96., measure);
            self.figure = Some(self.big(
                "0".into(),
                [INSET, 112.],
                size,
                Tone::Text,
                Role::Figure(Moment::Copies),
            ));
            self.counting = Some(0);
        }
        if b.at(1000.) {
            self.eyes_to(rig, [width / 2., 206.], 24., 9., 300.);
            let note = self.add(
                Look::Lit {
                    start: format!("{}, most of all in ", per_day_label(wrapped.per_day)).into(),
                    end: MONTHS[best].into(),
                },
                Role::Said,
                0.,
                [INSET, 176.],
            );
            self.appear(note, RISE, 0.);
            self.note = Some(note);
            let legend = self.add(
                Look::Legend {
                    text: match self.per_dot {
                        1 => "1 copy".into(),
                        each => format!("{} copies", grouped(each)).into(),
                    },
                },
                Role::Said,
                1.,
                [width - INSET, self.dock_y()],
            );
            self.appear(legend, 0., 0.);
            let pitch = self.month_pitch();
            for (i, letter) in MONTHS.iter().enumerate() {
                let x = INSET + 3. + i as f32 * pitch + DOT_PITCH / 2. + DOT / 2.;
                let letter = &letter[..1];
                self.said(letter, [x, MONTHS_BASE + 20.], SMALL, 0.5, i as f32 * 30.);
            }
            play_run(
                Sound::Glint,
                (0..6).map(|i| (i as f32 * 2. * 30., i - 5, 0.6)),
            );
        }
        if b.at(1060.)
            && let Some(label) = self.label.and_then(|label| self.actor(label))
        {
            label.x.to_with(INSET, SOFT);
        }
        for i in 0..launches {
            if b.at(1250. + i as f32 * 6.) {
                self.launch(i, rig);
            }
        }
        if let Some(shown) = self.counting {
            let now = (self.landed * self.per_dot).min(wrapped.copies);
            if now != shown {
                self.counting = Some(now);
                self.set_figure(grouped(now));
            }
        }
        if b.at(end) {
            self.counting = None;
            self.set_figure(grouped(wrapped.copies));
            if let Some(figure) = self.figure.and_then(|figure| self.actor(figure)) {
                figure.scale.kick(3.);
            }
            play(Sound::Tally);
            let x = INSET + 3. + best as f32 * self.month_pitch() + DOT_PITCH / 2. + DOT / 2.;
            let top = MONTHS_BASE - (self.piles[best].saturating_sub(1) / 2) as f32 * DOT_PITCH;
            self.eyes_to(rig, [x, top - 16.], 20., 7., 420.);
        }
        if b.at(end + 330.) {
            squash(rig, 1.4, 0.65);
            play(Sound::Perch);
            if let Some(note) = self.note.and_then(|note| self.actor(note)) {
                note.lit.to_with(1., motion::SLIDE);
            }
            let now = self.time;
            let mut pile: Vec<_> = self
                .dots
                .iter_mut()
                .filter(|dot| dot.group == best)
                .collect();
            pile.sort_by(|a, b| b.to[1].total_cmp(&a.to[1]));
            lights_up(pile.len(), 14.);
            for (k, dot) in pile.into_iter().enumerate() {
                dot.lights_at = now + k as f32 * 14.;
            }
        }
    }

    fn apps(&mut self, b: Beats, rig: &mut Rig, wrapped: &Wrapped, measure: &dyn Measure) {
        let [width, _] = self.size;
        let groups = app_groups(wrapped);
        if b.at(0.) {
            self.lasts = 2700.;
            if self.dots.is_empty() {
                self.dots = self.month_dots();
            }
            self.sort_dots(&groups);
        }
        // "Wee": the dots all leap to their app.
        if b.at(SORTS_AFTER) {
            play_with(Sound::Throw, 1., 0.7);
        }
        if b.at(300.) {
            self.eyes_to(rig, [width / 2., 200.], 24., 9., 360.);
        }
        if b.at(350.) {
            self.label = Some(self.said("Your favorite spot", [INSET, LABEL_Y], SAID, 0., 0.));
        }
        let Some(columns) = &self.columns else {
            return;
        };
        let middles: Vec<f32> = (0..groups.len()).map(|a| columns.middle(a)).collect();
        let top = columns.top(0) - columns.dot() / 2.;
        for (a, (x, copies)) in middles.iter().zip(&groups).enumerate() {
            if b.at(1500. + a as f32 * 90.) {
                let icon = self.add(
                    Look::Icon {
                        app: a,
                        size: APP_ICON,
                    },
                    Role::Said,
                    0.5,
                    [*x, 404.],
                );
                self.pop_in(icon, 0.3);
                play_note(Sound::Pop, a as i32);
                self.said(&grouped(*copies), [*x, 427.], SMALL, 0.5, 0.);
            }
        }
        if b.at(1950.) {
            self.eyes_to(rig, [middles[0], top - 11.5], 20., 7., 420.);
        }
        if b.at(2280.) {
            squash(rig, 1.4, 0.65);
            play(Sound::Perch);
            play(Sound::Stamp);
            self.light_group(0, 8.);
            let name = &wrapped.apps[0].name;
            let named = measure.figure(name, APP_FIGURE);
            let room = width - 2. * INSET + 1.;
            let size =
                APP_FIGURE.min(room / (APP_FIGURE_ICON + APP_FIGURE_GAP + named / APP_FIGURE));
            let figure = self.add(
                Look::App { size },
                Role::Figure(Moment::Apps),
                0.,
                [INSET - 1., 110.],
            );
            self.pop_in(figure, FIGURE_FROM);
            self.figure = Some(figure);
        }
        if b.at(2440.) {
            let share = wrapped.apps[0].copies as f32 / wrapped.copies.max(1) as f32;
            let note = format!("{}% of your copies came from it", percent(share));
            self.said(&note, [INSET, 164.], NOTE, 0., 0.);
        }
    }

    fn kinds(&mut self, b: Beats, rig: &mut Rig, wrapped: &Wrapped, measure: &dyn Measure) {
        let Some(&(top_kind, most)) = wrapped.kinds.first() else {
            return;
        };
        if b.at(0.) {
            self.lasts = 2300.;
            self.bars = wrapped
                .kinds
                .iter()
                .take(SHOWN_KINDS)
                .enumerate()
                .map(|(i, &(kind, copies))| {
                    let share = copies as f32 / wrapped.copies.max(1) as f32;
                    let label = format!("{}  {}", kind_label(kind), percent_label(share));
                    Bar {
                        label_width: measure.width(&label, BAR_TEXT, FontWeight::SEMIBOLD),
                        label: label.into(),
                        y: BARS_TOP + i as f32 * BAR_PITCH,
                        width: Spring::new(0., SOFT),
                        lit: i == 0,
                        length: copies as f32 / most.max(1) as f32 * BAR_LENGTH,
                        grows_at: f32::INFINITY,
                        shrinks_at: f32::INFINITY,
                        grows: spring(140. - 10. * i as f32, 18.),
                    }
                })
                .collect();
        }
        if b.at(380.) {
            self.eyes_to(rig, [INSET + 21., BARS_TOP], 22., 10., 380.);
        }
        if b.at(640.) {
            self.label = Some(self.said("What you copy the most", [INSET, LABEL_Y], SAID, 0., 0.));
            let kind = kind_label(top_kind);
            let size = self.fit(kind, 72., measure);
            self.figure = Some(self.big(
                kind.into(),
                [INSET, 110.],
                size,
                Tone::Text,
                Role::Figure(Moment::Kinds),
            ));
        }
        // They push the first bar out, and the others follow.
        if b.at(700.) {
            self.pushing = true;
            play(Sound::Push);
            let x = INSET + BAR_LENGTH + PUSH_GAP + 10.;
            self.place_eyes(rig, [[x, BARS_TOP], [x + 22., BARS_TOP]], 10., PUSH);
        }
        let now = self.time;
        for (i, bar) in self.bars.iter_mut().enumerate().skip(1) {
            if b.at(820. + i as f32 * 120.) {
                bar.grows_at = now;
                play_note(Sound::Zip, (bar.length / BAR_LENGTH * 5.).round() as i32);
            }
        }
        if b.at(2100.) {
            let at = self.eyes.at;
            self.place_eyes(rig, at, 10., motion::TRAVEL);
            for eye in &mut rig.eyes {
                eye.y.kick(-300.);
            }
            play(Sound::Paste);
            squash(rig, 0.75, 1.3);
            shapes(
                rig,
                match top_kind {
                    Kind::Code => [EyeShape::AngleLeft, EyeShape::AngleRight],
                    Kind::Image => [EyeShape::Square; 2],
                    _ => [EyeShape::Arch; 2],
                },
            );
        }
    }

    fn hours(&mut self, b: Beats, rig: &mut Rig, wrapped: &Wrapped, measure: &dyn Measure) {
        let [width, _] = self.size;
        let pitch = (width - 2. * INSET) / 24.;
        let rush = wrapped.rush_hour().unwrap_or_default();
        let night = at_night(wrapped);
        if b.at(0.) {
            self.lasts = 2700.;
            let now = self.time;
            if !self.bars.is_empty() {
                play(Sound::Retract);
            }
            // They pull the first bar back in on their way, and the others follow.
            self.place_eyes(
                rig,
                [[INSET + 10., BARS_TOP], [INSET + 32., BARS_TOP]],
                9.,
                motion::QUICK,
            );
            for (i, bar) in self.bars.iter_mut().enumerate().skip(1) {
                bar.shrinks_at = now + i as f32 * 50.;
            }
            self.bars_gone_at = now + 700.;
            let most = wrapped
                .hours
                .iter()
                .copied()
                .max()
                .unwrap_or_default()
                .max(1);
            self.hours = wrapped
                .hours
                .iter()
                .enumerate()
                .map(|(hour, copies)| HourBar {
                    x: INSET + hour as f32 * pitch,
                    width: pitch - HOUR_GAP,
                    height: (*copies as f32 / most as f32 * HOURS_HEIGHT).max(pitch - HOUR_GAP),
                    grown: Spring::new(0., HOUR_GROWS),
                    lit: 0.,
                    lit_to: 0.,
                    grows_at: now + 320. + hour as f32 * 22.,
                    fall: 0.,
                    speed: 0.,
                    drops_at: f32::INFINITY,
                })
                .collect();
        }
        if b.at(260.) {
            squash(rig, 1.35, 0.7);
            play(Sound::Perch);
        }
        // The day is heard as it rises: each hour as high as its copies.
        if b.at(320.) {
            play_run(
                Sound::Glint,
                self.hours.chunks(2).enumerate().map(|(i, hours)| {
                    let height = hours.iter().map(|hour| hour.height).fold(0., f32::max);
                    let share = height / HOURS_HEIGHT;
                    let note = LOWEST_HOUR + (share * HOUR_NOTES).round() as i32;
                    (i as f32 * RUN_EVERY, note, lerp(0.5, 1.4, share))
                }),
            );
        }
        if b.at(400.) {
            for (hour, tick) in [(0, "12 am"), (6, "6 am"), (12, "12 pm"), (18, "6 pm")] {
                let x = INSET + hour as f32 * pitch;
                self.said(tick, [x, HOURS_BASE + 16.], SMALL, 0., 0.);
            }
        }
        if b.at(520.) {
            // Let go of the first bar, or it would follow them along the hours.
            self.pushing = false;
            if let Some(first) = self.bars.first_mut() {
                first.width.to_with(0., motion::QUICK);
            }
            let mut path = Spring::new(INSET + 10., HOP_ALONG);
            path.to(INSET + rush as f32 * pitch + (pitch - HOUR_GAP) / 2.);
            self.path = Some(path);
        }
        if b.at(2200.) {
            self.path = None;
            let x = INSET + rush as f32 * pitch + (pitch - HOUR_GAP) / 2.;
            let top = self.hours.get_mut(rush).map_or(HOURS_BASE, |bar| {
                bar.lit_to = 1.;
                HOURS_BASE - bar.height
            });
            squash(rig, 1.4, 0.65);
            play(Sound::Perch);
            play_run(Sound::Glint, [(0., 2, 1.), (70., 4, 1.)]);
            self.eyes_to(rig, [x, top - 12.], 20., 7., 0.);
            if night {
                shapes(rig, [EyeShape::Sleepy; 2]);
            }
        }
        if b.at(2250.) {
            let label = if night {
                "Your rush hour. Go to bed"
            } else {
                "Your rush hour"
            };
            self.label = Some(self.said(label, [INSET, LABEL_Y], SAID, 0., 0.));
            let (hour, _) = twelve_hours(rush);
            self.figure = Some(self.big(
                hour.to_string().into(),
                [INSET, 120.],
                128.,
                Tone::Text,
                Role::Figure(Moment::Hours),
            ));
        }
        if b.at(2330.) {
            if night {
                play(Sound::Yawn);
            }
            let (hour, half) = twelve_hours(rush);
            let x = INSET - BEARING * 128. + measure.figure(&hour.to_string(), 128.) + 8.;
            self.said(half, [x, 152.], 34., 0., 0.);
        }
        if b.at(2450.) {
            let note = format!("You copy the most {}", between_label(rush));
            self.said(&note, [INSET, 200.], NOTE, 0., 0.);
        }
    }

    fn most_used(&mut self, b: Beats, rig: &mut Rig, wrapped: &Wrapped, measure: &dyn Measure) {
        let [width, _] = self.size;
        let uses = wrapped.most_used.as_ref().map_or(0, |(_, uses)| *uses);
        if b.at(0.) {
            self.lasts = 1600.;
            for eye in &mut rig.eyes {
                eye.y.kick(-700.);
            }
            play_with(Sound::Hop, 1., 1.8);
        }
        if b.at(300.) {
            self.eyes_to(rig, [width / 2., 120.], 60., 12., 0.);
        }
        if b.at(520.) {
            self.label =
                Some(self.said("The clip you used the most", [INSET, LABEL_Y], SAID, 0., 0.));
            let card = self.add(Look::Card, Role::Card, 0.5, [width / 2., CARD_Y]);
            if let Some(card) = self.actor(card) {
                card.y.jump(CARD_FROM);
                card.y.to_with(CARD_Y, motion::JELLY);
                card.blur.jump(0.);
                card.shows_at = 0.;
            }
            play(Sound::Card);
        }
        // They come down to hold the card by its top corners.
        if b.at(700.) {
            let top = CARD_Y - CARD_HEIGHT / 2.;
            self.place_eyes(
                rig,
                [[INSET + 8., top], [width - INSET - 8., top]],
                8.,
                motion::TRAVEL,
            );
        }
        if b.at(980.) {
            squash(rig, 1.4, 0.65);
            shapes(rig, [EyeShape::Heart; 2]);
            play(Sound::Perch);
        }
        if b.at(1150.) {
            let figure = grouped(uses);
            let size = self.fit(&figure, 88., measure);
            self.figure = Some(self.big(
                figure.into(),
                [INSET, 324.],
                size,
                Tone::Accent,
                Role::Figure(Moment::MostUsed),
            ));
            play(Sound::Love);
        }
        for (at, kick) in HEARTBEATS {
            if b.at(1150. + at) {
                rig.eye_scale.kick(kick);
            }
        }
        if b.at(1230.) {
            let x = INSET - BEARING * 88. + measure.figure(&grouped(uses), 88.) + 10.;
            let word = if uses == 1 { "time" } else { "times" };
            self.said(word, [x, 342.], 20., 0., 0.);
        }
        if b.at(1370.) {
            self.said(
                "Copied and pasted again and again",
                [INSET, 388.],
                NOTE,
                0.,
                0.,
            );
        }
    }

    fn colors(&mut self, b: Beats, rig: &mut Rig, wrapped: &Wrapped, measure: &dyn Measure) {
        let [width, _] = self.size;
        let Some(&top) = wrapped.colors.first() else {
            return;
        };
        let others = &wrapped.colors[1..wrapped.colors.len().min(SWATCHES + 1)];
        if b.at(0.) {
            self.lasts = 1850. + others.len() as f32 * 110. + 300.;
            self.eyes_to(rig, [width / 2., 210.], 40., 12., 0.);
        }
        if b.at(650.) {
            self.eyes_to(rig, [width / 2., 210.], 64., 22., 0.);
            squash(rig, 0.8, 1.25);
            play(Sound::Inhale);
        }
        // Mimiq takes the color from its eyes out, as its body does when one is copied.
        let mut color: Hsla = rgba(top).into();
        color.a = 1.;
        if b.at(820.) {
            let [x, y] = self.eyes_centre(rig);
            let mut radius = Spring::new(0., FLOOD);
            radius.to(FLOOD_RADIUS);
            self.flood = Some(Flood {
                color,
                x: Spring::new(x, SOFT),
                y: Spring::new(y, SOFT),
                radius,
                retracting: false,
                gone_at: f32::INFINITY,
            });
            squash(rig, 1.4, 0.65);
            play(Sound::Flood);
        }
        if b.at(880.) && is_light(color) {
            rig.tint.show(Paint::Eyes(self.ink), f32::INFINITY);
        }
        if b.at(1080.) {
            self.flooded.to_with(1., motion::SLIDE);
        }
        if b.at(1150.) {
            self.eyes_to(rig, [width - INSET - COLOR_EYES[0], 120.], 22., 9., 360.);
        }
        if b.at(1250.) {
            self.label = Some(self.said("Your color this year", [INSET, LABEL_Y], SAID, 0., 0.));
            let hex = hex_label(top);
            let room = width - 2. * INSET - COLOR_EYES[1];
            let size = fit_in(&hex, 64., room, measure);
            self.big(hex.into(), [INSET, 120.], size, Tone::Text, Role::Said);
        }
        if b.at(1410.) {
            self.said(
                "The one you copied the most, and this recap's color",
                [INSET, 176.],
                NOTE,
                0.,
                0.,
            );
        }
        if !others.is_empty() && b.at(1750.) {
            self.said("Also on your palette", [INSET, 250.], SAID, 0., 0.);
        }
        let pitch = (width - 2. * INSET - SWATCH) / (SWATCHES - 1) as f32;
        for (i, other) in others.iter().enumerate() {
            if b.at(1850. + i as f32 * 110.) {
                let x = INSET + SWATCH / 2. + i as f32 * pitch;
                let swatch = self.add(Look::Swatch(*other), Role::Said, 0.5, [x, 316.]);
                self.pop_in(swatch, 0.2);
                play_note(Sound::Pop, i as i32);
                self.said(&hex_label(*other), [x, 366.], SMALL, 0.5, 0.);
            }
        }
    }

    fn summary(&mut self, b: Beats, rig: &mut Rig, wrapped: &Wrapped, measure: &dyn Measure) {
        if b.at(0.) {
            let flooded = self.flood.is_some();
            let at = if flooded { 980. } else { 700. };
            let chips = self.dock().len() + usize::from(flooded);
            self.unfolds = (at, chips);
            self.lasts = at + 560. + chips as f32 * UNFOLDS_EVERY + 900.;
        }
        let (at, unfolding) = self.unfolds;
        // The color goes back into a chip, by the others.
        if self.flood.is_some() && b.at(380.) {
            play(Sound::Retract);
            play_run(Sound::Pop, [(460., Moment::Colors.note(), 0.7)]);
            let chip = self.chip(Moment::Colors, wrapped, measure);
            self.fit_dock(false);
            let now = self.time;
            let landed = self.actor(chip).map(|chip| {
                chip.x.jump(chip.x.target());
                chip.shows_at = now + 460.;
                chip.pop_from = Some(0.8);
                chip.x.target()
            });
            let dock_y = self.dock_y();
            if let (Some(x), Some(flood)) = (landed, &mut self.flood) {
                flood.x.to(x + CHIP_PADDING[0] + CHIP_DOT / 2.);
                flood.y.to(dock_y);
                flood.radius.to_with(FLOOD_LEFT, RETRACT);
                flood.retracting = true;
                flood.gone_at = now + 460.;
            }
        }
        if b.at(at) {
            self.eyes_to(rig, [INSET + 10., LABEL_Y], TOP_EYES[0], TOP_EYES[1], 420.);
        }
        if b.at(at + 380.) {
            squash(rig, 1.25, 0.75);
            play(Sound::Perch);
            self.said(
                &format!("That was your {}", wrapped.year),
                [INSET + LABEL_BESIDE, LABEL_Y],
                SAID,
                0.,
                0.,
            );
        }
        // Each chip rises and opens into its tile.
        for i in 0..unfolding {
            if b.at(at + 560. + i as f32 * UNFOLDS_EVERY) {
                self.unfold(wrapped);
                play_note(Sound::Unfold, i as i32);
            }
        }
        let unfolded = at + 560. + unfolding as f32 * UNFOLDS_EVERY;
        if b.at(unfolded + 560.) {
            let buttons = self.add(Look::Buttons, Role::Buttons, 0., [INSET, BUTTONS_Y]);
            self.pop_in(buttons, 0.85);
            play_note(Sound::Pop, 3);
        }
        if b.at(unfolded + 820.) {
            shapes(rig, [EyeShape::Arch; 2]);
            for eye in &mut rig.eyes {
                eye.y.kick(-240.);
            }
            squash(rig, 0.7, 1.3);
            play(Sound::Star);
        }
    }

    /// Clears what the moment `from` left on stage for `to`: its figure goes down into its
    /// chip, its words into the eyes, and the rest drops or falls away.
    fn leave(
        &mut self,
        from: Moment,
        to: Moment,
        rig: &mut Rig,
        wrapped: &Wrapped,
        measure: &dyn Measure,
    ) {
        if self.counting.take().is_some() {
            self.set_figure(grouped(wrapped.copies));
        }
        if from.docks() && !(from == Moment::Colors && self.flood.is_some()) {
            self.dock_figure(from, wrapped, measure);
        }
        self.gulp(rig);
        for dot in &mut self.dots {
            dot.lit_to = 0.;
            dot.lights_at = f32::INFINITY;
        }
        if to != Moment::Apps {
            self.drop_dots(300.);
        }
        if to != Moment::Hours {
            self.bars.clear();
            self.pushing = false;
        }
        self.path = None;
        self.drop_hours(400.);
        let now = self.time;
        for card in self
            .actors
            .iter_mut()
            .filter(|actor| actor.role == Role::Card)
        {
            card.role = Role::Leaving;
            card.y.kick(-260.);
            card.y.to_with(card.y.target() + 740., CARD_FALLS);
            card.opacity.to_with(0., CARD_FADES);
            card.gone_at = now + 1500.;
            play(Sound::CardOut);
        }
    }

    fn tick(&mut self, rig: &mut Rig) {
        let now = self.time;
        let dt = STEP / 1000.;
        let eyes = self.eyes_centre(rig);
        if now >= self.squash_at {
            self.squash_at = f32::INFINITY;
            squash(rig, 1.3, 1.3);
        }
        for actor in &mut self.actors {
            actor.tick(now, dt);
        }
        self.actors.retain(|actor| actor.gone_at > now);

        let landed = self.landed;
        for dot in &mut self.dots {
            if dot.tick(now, dt, eyes) {
                self.landed += 1;
            }
        }
        if self.landed != landed {
            play_note(Sound::Rain, RAIN[self.landed % RAIN.len()]);
        }
        let bottom = self.size[1] + DOT;
        self.dots.retain(|dot| !(dot.falling && dot.y > bottom));

        for bar in &mut self.bars {
            if now >= bar.grows_at {
                bar.grows_at = f32::INFINITY;
                bar.width.to_with(bar.length, bar.grows);
            }
            if now >= bar.shrinks_at {
                bar.shrinks_at = f32::INFINITY;
                bar.width.to_with(0., motion::QUICK);
            }
            bar.width.step(dt);
        }
        if self.pushing
            && let Some(first) = self.bars.first_mut()
        {
            let eye = &rig.eyes[0];
            let x = eye.x.value() - BORDER + self.panel[0];
            first
                .width
                .jump((x - eye.radius.value() - PUSH_GAP - INSET).max(0.));
        }
        if now >= self.bars_gone_at {
            self.bars_gone_at = f32::INFINITY;
            self.bars.clear();
            self.pushing = false;
        }

        for hour in &mut self.hours {
            if now >= hour.grows_at {
                hour.grows_at = f32::INFINITY;
                hour.grown.to(1.);
            }
            hour.grown.step(dt);
            hour.lit = approach(hour.lit, hour.lit_to, dt / LIGHTS_IN);
            if now >= hour.drops_at {
                hour.speed += DROP_GRAVITY * dt;
                hour.fall += hour.speed * dt;
            }
        }
        let bottom = self.size[1];
        self.hours
            .retain(|hour| hour.fall < bottom - HOURS_BASE + hour.height + DOT);
        if let Some(path) = &mut self.path {
            let before = path.value();
            path.step(dt);
            let x = path.value();
            let top = self.hour_top(x);
            let touched = |x: f32| (x / STRIDE / PI).floor();
            if touched(before) != touched(x) {
                let height = (HOURS_BASE - top) / HOURS_HEIGHT;
                play_note(Sound::Perch, (height * 5.).round() as i32);
            }
            let y = top - 14. - (x / STRIDE).sin().abs() * 12.;
            self.place_eyes(rig, [[x - 10., y], [x + 10., y]], 7., motion::QUICK);
        }

        if let Some(flood) = &mut self.flood {
            for spring in [&mut flood.x, &mut flood.y, &mut flood.radius] {
                spring.step(dt);
            }
            if flood.retracting && flood.radius.value() < FLOOD_LETS_GO {
                self.flooded.to_with(0., motion::QUICK);
                rig.tint.fade(motion::QUICK);
            }
            if now >= flood.gone_at {
                self.flood = None;
            }
        }
        self.flooded.step(dt);

        for tile in &mut self.tiles {
            if now >= tile.content_at {
                tile.content_at = f32::INFINITY;
                tile.content.to_with(1., SOFT);
            }
            for spring in [
                &mut tile.x,
                &mut tile.y,
                &mut tile.width,
                &mut tile.height,
                &mut tile.content,
            ] {
                spring.step(dt);
            }
        }
    }

    fn add(&mut self, look: Look, role: Role, anchor: f32, [x, y]: [f32; 2]) -> Id {
        let id = Id(self.next_id);
        self.next_id += 1;
        self.actors.push(Actor {
            id,
            role,
            look,
            anchor,
            width: 0.,
            x: Spring::new(x, SOFT),
            y: Spring::new(y, SOFT),
            scale: Spring::new(1., SOFT),
            opacity: Spring::new(0., motion::QUICK),
            blur: Spring::new(BLURRED, motion::QUICK),
            lit: Spring::new(0., motion::SLOW),
            rise: 0.,
            pop_from: None,
            shows_at: f32::INFINITY,
            fades_at: f32::INFINITY,
            gone_at: f32::INFINITY,
        });
        id
    }

    fn actor(&mut self, id: Id) -> Option<&mut Actor> {
        self.actors.iter_mut().find(|actor| actor.id == id)
    }

    /// Brings it on after `delay`, rising from `rise` below.
    fn appear(&mut self, id: Id, rise: f32, delay: f32) {
        let now = self.time;
        if let Some(actor) = self.actor(id) {
            actor.rise = rise;
            actor.shows_at = now + delay;
        }
    }

    /// Brings it on now, landing from `from` times its size.
    fn pop_in(&mut self, id: Id, from: f32) {
        let now = self.time;
        if let Some(actor) = self.actor(id) {
            actor.pop_from = Some(from);
            actor.shows_at = now;
        }
    }

    /// Muted words rising into place after `delay`.
    fn said(&mut self, text: &str, at: [f32; 2], size: f32, anchor: f32, delay: f32) -> Id {
        let look = Look::Words {
            text: text.to_owned().into(),
            size,
            tone: Tone::Muted,
            wrap: false,
        };
        let id = self.add(look, Role::Said, anchor, at);
        self.appear(id, RISE, delay);
        id
    }

    /// A figure landing big, its first glyph's edge at `x`.
    fn big(
        &mut self,
        text: SharedString,
        [x, y]: [f32; 2],
        size: f32,
        tone: Tone,
        role: Role,
    ) -> Id {
        let id = self.add(
            Look::Figure { text, size, tone },
            role,
            0.,
            [x - BEARING * size, y],
        );
        self.pop_in(id, FIGURE_FROM);
        play(Sound::Stamp);
        id
    }

    /// `size`, or smaller for `text` to fit across the stage.
    fn fit(&self, text: &str, size: f32, measure: &dyn Measure) -> f32 {
        fit_in(text, size, self.size[0] - 2. * INSET, measure)
    }

    fn set_figure(&mut self, value: String) {
        if let Some(Actor {
            look: Look::Figure { text, .. },
            ..
        }) = self.figure.and_then(|figure| self.actor(figure))
        {
            *text = value.into();
        }
    }

    /// The words on stage go into the eyes, which swell with them.
    fn gulp(&mut self, rig: &Rig) {
        let [x, y] = self.eyes_centre(rig);
        let now = self.time;
        let mut gulped = false;
        for actor in &mut self.actors {
            if !matches!(actor.role, Role::Said | Role::Figure(_)) {
                continue;
            }
            gulped = true;
            actor.role = Role::Leaving;
            actor.shows_at = f32::INFINITY;
            actor.x.to_with(x, motion::QUICK);
            actor.y.to_with(y, motion::QUICK);
            actor.scale.to_with(GULPED_SCALE, motion::QUICK);
            actor.blur.to_with(GULPED_BLUR, motion::QUICK);
            actor.fades_at = now + GULP_FADES;
            actor.gone_at = now + GULP_GONE;
        }
        if gulped {
            self.squash_at = now + GULP_FADES;
            play(Sound::Gulp);
        }
    }

    /// The chips in their row, left to right.
    fn dock(&self) -> Vec<Id> {
        let mut chips: Vec<_> = self
            .actors
            .iter()
            .filter_map(|actor| match actor.role {
                Role::Chip(moment) => Some((moment, actor.id)),
                _ => None,
            })
            .collect();
        chips.sort_by_key(|(moment, _)| *moment);
        chips.into_iter().map(|(_, id)| id).collect()
    }

    fn dock_y(&self) -> f32 {
        self.size[1] - DOCK_BOTTOM
    }

    /// Adds `moment`'s chip to the row, coming on a little later, as the newest.
    fn chip(&mut self, moment: Moment, wrapped: &Wrapped, measure: &dyn Measure) -> Id {
        let text = chip_text(moment, wrapped);
        let mark = match moment {
            Moment::Apps if wrapped.apps.first().is_some_and(|app| app.icon.is_some()) => {
                CHIP_ICON + CHIP_MARK_GAP
            }
            Moment::Colors => CHIP_DOT + CHIP_MARK_GAP,
            _ => 0.,
        };
        let width =
            measure.width(&text, CHIP_TEXT, FontWeight::MEDIUM) + 2. * CHIP_PADDING[0] + mark;
        for actor in &mut self.actors {
            if actor.is_chip() {
                actor.lit.to_with(0., motion::SLOW);
            }
        }
        let dock_y = self.dock_y();
        let id = self.add(
            Look::Chip {
                moment,
                text: text.into(),
            },
            Role::Chip(moment),
            0.,
            [INSET, dock_y],
        );
        let now = self.time;
        if let Some(chip) = self.actor(id) {
            chip.width = width;
            chip.lit.jump(1.);
            chip.pop_from = Some(CHIP_FROM);
            chip.shows_at = now + DOCK_LANDS;
        }
        id
    }

    /// The row's chips, side by side; once it is full, it slides left to make room.
    fn fit_dock(&mut self, at_once: bool) {
        let dock = self.dock();
        let widths: Vec<f32> = dock
            .iter()
            .filter_map(|id| self.actors.iter().find(|actor| actor.id == *id))
            .map(|chip| chip.width)
            .collect();
        let right =
            INSET + widths.iter().sum::<f32>() + DOCK_GAP * widths.len().saturating_sub(1) as f32;
        let mut x = INSET - (right - (self.size[0] - INSET)).max(0.);
        for (id, width) in dock.into_iter().zip(widths) {
            if let Some(chip) = self.actor(id) {
                if at_once {
                    chip.x.jump(x);
                } else {
                    chip.x.to_with(x, SOFT);
                }
            }
            x += width + DOCK_GAP;
        }
    }

    /// `moment`'s figure flies down and becomes its chip.
    fn dock_figure(&mut self, moment: Moment, wrapped: &Wrapped, measure: &dyn Measure) {
        play_run(Sound::Pop, [(DOCK_LANDS, moment.note(), 0.7)]);
        let chip = self.chip(moment, wrapped, measure);
        self.fit_dock(false);
        let x = self.actor(chip).map_or(INSET, |chip| chip.x.target());
        let dock_y = self.dock_y();
        let now = self.time;
        for figure in &mut self.actors {
            if figure.role != Role::Figure(moment) {
                continue;
            }
            figure.role = Role::Leaving;
            figure.anchor = 0.;
            figure.x.to_with(x, SOFT);
            figure.y.to_with(dock_y, SOFT);
            figure.scale.to_with(DOCKED_SCALE, SOFT);
            figure.fades_at = now + DOCK_FADES;
            figure.gone_at = now + DOCK_GONE;
        }
    }

    /// The first chip left rises and opens into its tile.
    fn unfold(&mut self, wrapped: &Wrapped) {
        let Some(&first) = self.dock().first() else {
            return;
        };
        let Some(i) = self.actors.iter().position(|actor| actor.id == first) else {
            return;
        };
        let chip = self.actors.remove(i);
        let Role::Chip(moment) = chip.role else {
            return;
        };
        let Some(&(_, [x, y, width, height])) = self
            .tile_rects(wrapped)
            .iter()
            .find(|(of, _)| *of == moment)
        else {
            return;
        };
        let spring = |from: f32, to: f32| {
            let mut spring = Spring::new(from, UNFOLD);
            spring.to(to);
            spring
        };
        self.tiles.push(Tile {
            moment,
            was: chip.look,
            x: spring(chip.x.value(), x),
            y: spring(chip.y.value() - CHIP_HEIGHT / 2., y),
            width: spring(chip.width, width),
            height: spring(CHIP_HEIGHT, height),
            size: [width, height],
            content: Spring::new(0., SOFT),
            content_at: self.time + 200.,
        });
    }

    /// Where each moment's tile goes in the summary: the copies across the top, the app, kind
    /// and rush hour side by side, then the clip on two thirds and the color on one.
    fn tile_rects(&self, wrapped: &Wrapped) -> Vec<(Moment, [f32; 4])> {
        let shown = Moment::of(wrapped);
        let has = |moment| shown.contains(&moment);
        let full = self.size[0] - 2. * INSET;
        let third = (full - 2. * TILE_GAP) / 3.;
        let mut rects = vec![(Moment::Copies, [INSET, ROWS[0][0], full, ROWS[0][1]])];
        let middle: Vec<_> = [Moment::Apps, Moment::Kinds, Moment::Hours]
            .into_iter()
            .filter(|moment| has(*moment))
            .collect();
        let width =
            (full - TILE_GAP * middle.len().saturating_sub(1) as f32) / middle.len().max(1) as f32;
        for (i, moment) in middle.into_iter().enumerate() {
            let x = INSET + i as f32 * (width + TILE_GAP);
            rects.push((moment, [x, ROWS[1][0], width, ROWS[1][1]]));
        }
        let [y, height] = ROWS[2];
        match (has(Moment::MostUsed), has(Moment::Colors)) {
            (true, true) => {
                rects.push((Moment::MostUsed, [INSET, y, 2. * third + TILE_GAP, height]));
                let x = INSET + 2. * (third + TILE_GAP);
                rects.push((Moment::Colors, [x, y, third, height]));
            }
            (true, false) => rects.push((Moment::MostUsed, [INSET, y, full, height])),
            (false, true) => rects.push((Moment::Colors, [INSET, y, full, height])),
            (false, false) => {}
        }
        rects
    }

    /// The copies' dots, hidden, each with its place in its month's pile: they fill the piles
    /// level by level.
    fn month_dots(&self) -> Vec<Dot> {
        let pitch = self.month_pitch();
        let highest = self.piles.iter().copied().max().unwrap_or_default();
        let mut dots = Vec::new();
        for k in 0..highest {
            for (month, pile) in self.piles.iter().enumerate() {
                if k < *pile {
                    let x =
                        INSET + 3. + month as f32 * pitch + (k % 2) as f32 * DOT_PITCH + DOT / 2.;
                    let y = MONTHS_BASE - (k / 2) as f32 * DOT_PITCH;
                    dots.push(Dot::new([x, y], month));
                }
            }
        }
        dots
    }

    fn month_pitch(&self) -> f32 {
        (self.size[0] - 2. * INSET) / 12.
    }

    /// Spits dot `i` out of the eyes.
    fn launch(&mut self, i: usize, rig: &mut Rig) {
        let [x, y] = self.eyes_centre(rig);
        let vy = -60. - self.random() * 180.;
        if let Some(dot) = self.dots.get_mut(i) {
            [dot.x, dot.y] = [x, y];
            dot.throw(vy);
            if i.is_multiple_of(25) {
                squash(rig, 1.25, 0.8);
                play_with(Sound::Hop, 1.5, 0.5);
            }
        }
    }

    /// Sorts the dots again, in random order, into a pile for each app and one for the others,
    /// each dot splitting into several when fewer copies per dot fill the piles better.
    fn sort_dots(&mut self, groups: &[usize]) {
        let each = per_app_dot(groups, self.per_dot);
        let piles: Vec<usize> = groups.iter().map(|copies| pile(*copies, each)).collect();
        let counts = if piles.iter().sum::<usize>() > self.dots.len() {
            piles
        } else {
            spread(self.dots.len(), groups)
        };
        self.split_dots(counts.iter().sum());
        let full = self.size[0] - 2. * INSET;
        let columns = groups.len().max(1);
        let width = (full - COLUMN_GAP * (columns - 1) as f32) / columns as f32;
        let most = counts.iter().copied().max().unwrap_or_default();
        let per_line = (MIN_PER_LINE..PER_LINE)
            .find(|per_line| most.div_ceil(*per_line) as f32 * DOT_PITCH <= PILE_HEIGHT)
            .unwrap_or(PER_LINE);
        let lines = most.div_ceil(per_line);
        let pitch = (PILE_HEIGHT / lines.max(1) as f32).clamp(MIN_PITCH, DOT_PITCH);
        let columns = Columns {
            counts,
            width,
            per_line,
            pitch,
        };
        let size = columns.dot();
        let mut slots: Vec<(usize, usize)> = columns
            .counts
            .iter()
            .enumerate()
            .flat_map(|(group, count)| (0..*count).map(move |j| (group, j)))
            .collect();
        for i in (1..slots.len()).rev() {
            let j = (self.random() * (i + 1) as f32) as usize;
            slots.swap(i, j.min(i));
        }
        let now = self.time;
        let row = per_line as f32 * pitch - (pitch - size);
        let thrown: Vec<f32> = (0..slots.len()).map(|_| self.random() * 140.).collect();
        for (i, ((dot, (group, j)), thrown)) in
            self.dots.iter_mut().zip(slots).zip(thrown).enumerate()
        {
            let x =
                columns.x(group) + (width - row) / 2. + size / 2. + (j % per_line) as f32 * pitch;
            let y = APPS_BASE - (j / per_line) as f32 * pitch;
            dot.sorts_at = now + SORTS_AFTER + i as f32 * 3.;
            dot.sorted = ([x, y], group, size, thrown);
        }
        self.columns = Some(columns);
    }

    /// Makes `count` dots out of the ones there are, the new ones on top of those they split
    /// from, in turn.
    fn split_dots(&mut self, count: usize) {
        let from = self.dots.len();
        for i in from..count {
            let dot = match self.dots.get(i % from.max(1)) {
                Some(parent) => {
                    let mut dot = Dot::new(parent.to, parent.group);
                    [dot.x, dot.y, dot.size] = [parent.x, parent.y, parent.size];
                    dot.landed = parent.shown();
                    dot
                }
                None => Dot::new([self.size[0] / 2., APPS_BASE], 0),
            };
            self.dots.push(dot);
        }
    }

    /// Lights a pile's dots from the bottom up, one every `every` ms.
    fn light_group(&mut self, group: usize, every: f32) {
        let now = self.time;
        let mut pile: Vec<_> = self
            .dots
            .iter_mut()
            .filter(|dot| dot.sorted.1 == group)
            .collect();
        pile.sort_by(|a, b| b.sorted.0[1].total_cmp(&a.sorted.0[1]));
        lights_up(pile.len(), every);
        for (k, dot) in pile.into_iter().enumerate() {
            dot.lights_at = now + k as f32 * every;
        }
    }

    /// The dots fall out of the bottom, each when its turn comes within `spread` ms.
    fn drop_dots(&mut self, spread: f32) {
        let now = self.time;
        self.dots.retain(Dot::shown);
        if !self.dots.is_empty() {
            play(Sound::Spill);
        }
        let kicks: Vec<[f32; 2]> = (0..self.dots.len())
            .map(|_| [self.random() * spread, -self.random() * 200.])
            .collect();
        for (dot, [after, speed]) in self.dots.iter_mut().zip(kicks) {
            dot.drops_at = now + after;
            dot.sorts_at = f32::INFINITY;
            dot.flying = false;
            dot.vy = speed;
        }
    }

    fn drop_hours(&mut self, spread: f32) {
        if !self.hours.is_empty() {
            play(Sound::Spill);
        }
        let now = self.time;
        let kicks: Vec<[f32; 2]> = (0..self.hours.len())
            .map(|_| [self.random() * spread, -self.random() * 200.])
            .collect();
        for (hour, [after, speed]) in self.hours.iter_mut().zip(kicks) {
            hour.drops_at = now + after;
            hour.speed = speed;
        }
    }

    /// The top of the hour under `x`.
    fn hour_top(&self, x: f32) -> f32 {
        let pitch = (self.size[0] - 2. * INSET) / 24.;
        let hour = (((x - INSET) / pitch).floor().max(0.) as usize).min(23);
        self.hours.get(hour).map_or(HOURS_BASE, HourBar::top)
    }

    /// Sends the eyes to `centre`, `apart` from each other and `radius` wide, thrown up by `hop`
    /// on the way.
    fn eyes_to(&mut self, rig: &mut Rig, [x, y]: [f32; 2], apart: f32, radius: f32, hop: f32) {
        let at = [[x - apart / 2., y], [x + apart / 2., y]];
        self.place_eyes(rig, at, radius, motion::TRAVEL);
        if hop > 0. {
            play(Sound::Hop);
            for eye in &mut rig.eyes {
                eye.y.kick(-hop);
            }
        }
    }

    fn place_eyes(&mut self, rig: &mut Rig, at: [[f32; 2]; 2], radius: f32, config: SpringConfig) {
        self.eyes = Placement { at, radius };
        for (eye, centre) in rig.eyes.iter_mut().zip(at) {
            eye.go_to(self.to_rig(centre), config);
            // As fast as they move apart, or big eyes overlap on the way.
            eye.radius.to_with(radius, config);
        }
    }

    fn eyes_centre(&self, rig: &Rig) -> [f32; 2] {
        let [left, right] = &rig.eyes;
        self.to_stage([
            (left.x.value() + right.x.value()) / 2.,
            (left.y.value() + right.y.value()) / 2.,
        ])
    }

    /// From the stage to the eyes' place, from the panel's bottom-right corner.
    pub fn to_rig(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        [x + BORDER - self.panel[0], y + BORDER - self.panel[1]]
    }

    fn to_stage(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        [x - BORDER + self.panel[0], y - BORDER + self.panel[1]]
    }

    fn random(&mut self) -> f32 {
        self.seed += 1;
        noise(self.seed, SALT)
    }
}

/// Squashes the eyes `x` wide and `y` tall, big eyes no wider than keeps them apart.
fn squash(rig: &mut Rig, x: f32, y: f32) {
    let [left, right] = &rig.eyes;
    let radius = left.radius.target().max(right.radius.target());
    let x = if radius > BIG_EYES {
        let apart = (right.x.target() - left.x.target()).abs();
        x.min((apart / (SQUASH_ROOM * radius)).max(1.))
    } else {
        x
    };
    for eye in &mut rig.eyes {
        eye.scale_x.jump(x);
        eye.scale_x.to_with(1., motion::JELLY);
        eye.scale_y.jump(y);
        eye.scale_y.to_with(1., motion::JELLY);
    }
}

fn shapes(rig: &mut Rig, shapes: [EyeShape; 2]) {
    for (eye, shape) in rig.eyes.iter_mut().zip(shapes) {
        eye.set_shape(shape, motion::POP);
    }
}

/// The run of notes of a pile lighting up, a dot every `every` ms.
fn lights_up(dots: usize, every: f32) {
    let notes = (dots as f32 * every / RUN_EVERY).clamp(3., 10.) as i32;
    play_run(
        Sound::Glint,
        (0..notes).map(|i| (i as f32 * RUN_EVERY, i - 3, 1.)),
    );
}

/// `size`, or smaller for `text` to fit in `room`.
fn fit_in(text: &str, size: f32, room: f32, measure: &dyn Measure) -> f32 {
    let width = measure.figure(text, size).max(1.);
    size.min(size * room / width)
}

/// `from`, moved `by` toward `to`, without passing it.
fn approach(from: f32, to: f32, by: f32) -> f32 {
    if from < to {
        (from + by).min(to)
    } else {
        (from - by).max(to)
    }
}

/// What a moment's chip says.
pub fn chip_text(moment: Moment, wrapped: &Wrapped) -> String {
    match moment {
        Moment::Copies => match wrapped.copies {
            1 => "1 copy".to_owned(),
            copies => format!("{} copies", grouped(copies)),
        },
        Moment::Apps => wrapped
            .apps
            .first()
            .map(|app| app.name.clone())
            .unwrap_or_default(),
        Moment::Kinds => wrapped
            .kinds
            .first()
            .map(|(kind, _)| format!("Mostly {}", kind_label(*kind).to_lowercase()))
            .unwrap_or_default(),
        Moment::Hours => wrapped.rush_hour().map(hour_label).unwrap_or_default(),
        Moment::MostUsed => wrapped
            .most_used
            .as_ref()
            .map(|(_, uses)| times_label(*uses))
            .unwrap_or_default(),
        Moment::Colors => wrapped
            .colors
            .first()
            .map(|color| hex_label(*color))
            .unwrap_or_default(),
        Moment::Year | Moment::Summary => String::new(),
    }
}

/// The copies of each top app, then of all the others when there are some.
pub fn app_groups(wrapped: &Wrapped) -> Vec<usize> {
    let mut groups: Vec<usize> = wrapped.apps.iter().map(|app| app.copies).collect();
    let others = wrapped.copies.saturating_sub(groups.iter().sum());
    if others > 0 {
        groups.push(others);
    }
    groups
}

/// `share` as a whole percentage.
pub fn percent(share: f32) -> u32 {
    (share * 100.).round() as u32
}

pub fn percent_label(share: f32) -> String {
    match percent(share) {
        0 => "<1%".to_owned(),
        percent => format!("{percent}%"),
    }
}

/// `(3, "pm")` for 15.
pub fn twelve_hours(hour: usize) -> (usize, &'static str) {
    let half = if hour < 12 { "am" } else { "pm" };
    match hour % 12 {
        0 => (12, half),
        hour => (hour, half),
    }
}

/// How many copies a dot stands for in the apps' piles: a round number, no more than in the months',
/// few enough for the tallest pile to fit `PILE_HEIGHT`, so it comes up as near it as it can.
fn per_app_dot(groups: &[usize], per_month_dot: usize) -> usize {
    let lines = (PILE_HEIGHT / DOT_PITCH) as usize;
    let fits = |each: usize| {
        let piles = groups.iter().map(|copies| pile(*copies, each));
        piles.clone().sum::<usize>() <= MAX_DOTS
            && piles.max().unwrap_or_default() <= lines * PER_LINE
    };
    let mut power = 1usize;
    while power < per_month_dot {
        for step in [1, 2, 5] {
            let each = step * power;
            if each >= per_month_dot {
                return per_month_dot;
            }
            if fits(each) {
                return each;
            }
        }
        power = power.saturating_mul(10);
    }
    per_month_dot
}

/// How many copies a dot stands for: a round number, few enough dots for the stage.
fn per_dot(months: &[usize; 12]) -> usize {
    let fits = |each: usize| {
        let piles = months.map(|copies| pile(copies, each));
        piles.iter().sum::<usize>() <= MAX_DOTS && piles.iter().all(|pile| *pile <= MAX_PILE)
    };
    let mut power = 1usize;
    loop {
        for step in [1, 2, 5] {
            let each = step * power;
            if fits(each) {
                return each;
            }
        }
        power = power.saturating_mul(10);
        if power == usize::MAX {
            return power;
        }
    }
}

/// The dots for `copies`, at least one when there are some.
fn pile(copies: usize, each: usize) -> usize {
    if copies == 0 {
        return 0;
    }
    ((copies as f64 / each as f64).round() as usize).max(1)
}

/// `total` shared out by `weights`, the remainders to the largest fractions, and one at least
/// to each weight there is, when another has some to spare.
fn spread(total: usize, weights: &[usize]) -> Vec<usize> {
    let sum = weights.iter().sum::<usize>().max(1) as f64;
    let exact: Vec<f64> = weights
        .iter()
        .map(|weight| *weight as f64 / sum * total as f64)
        .collect();
    let mut counts: Vec<usize> = exact.iter().map(|share| share.floor() as usize).collect();
    let mut order: Vec<usize> = (0..weights.len()).collect();
    order.sort_by(|a, b| {
        (exact[*b] - exact[*b].floor()).total_cmp(&(exact[*a] - exact[*a].floor()))
    });
    let left = total.saturating_sub(counts.iter().sum());
    for i in order.into_iter().cycle().take(left) {
        counts[i] += 1;
    }
    let missing: Vec<usize> = (0..counts.len())
        .filter(|i| counts[*i] == 0 && weights[*i] > 0)
        .collect();
    for i in missing {
        if let Some(most) = (0..counts.len()).max_by_key(|j| counts[*j])
            && counts[most] > 1
        {
            counts[most] -= 1;
            counts[i] += 1;
        }
    }
    counts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thrown_dot_comes_down_on_its_place() {
        // Spat down into a pile, then thrown up onto a higher one.
        for (from, to, vy) in [
            ([179., 206.], [24., 386.], -60.),
            ([60., 386.], [320., 250.], -40.),
        ] {
            let mut dot = Dot::new(to, 0);
            [dot.x, dot.y] = from;
            dot.throw(vy);
            let mut before_landing = dot.x;
            for _ in 0..2400 {
                if !dot.flying {
                    break;
                }
                before_landing = dot.x;
                dot.tick(0., STEP / 1000., from);
            }
            assert!(dot.landed);
            assert!(
                (before_landing - to[0]).abs() < 4.,
                "{before_landing} for {to:?}"
            );
        }
    }

    #[test]
    fn a_dot_stands_for_a_round_number_of_copies() {
        let mut months = [0; 12];
        assert_eq!(per_dot(&months), 1);
        months[3] = 12;
        assert_eq!(per_dot(&months), 1);
        months = [1450; 12];
        let each = per_dot(&months);
        assert_eq!(each, 100);
        assert!(
            months
                .map(|copies| pile(copies, each))
                .iter()
                .sum::<usize>()
                <= MAX_DOTS
        );
        assert_eq!(pile(3, 100), 1);
        assert_eq!(pile(0, 100), 0);
    }

    #[test]
    fn dots_are_shared_out_by_weight() {
        assert_eq!(spread(10, &[5, 3, 2]), [5, 3, 2]);
        assert_eq!(spread(10, &[1, 1, 1]).iter().sum::<usize>(), 10);
        assert_eq!(spread(4, &[1000, 1]), [3, 1]);
        assert_eq!(spread(0, &[1, 2]), [0, 0]);
    }

    #[test]
    fn app_dots_stand_for_fewer_copies_to_fill_the_piles() {
        assert_eq!(per_app_dot(&[122, 51, 25, 59], 10), 2);
        assert_eq!(per_app_dot(&[40, 10], 1), 1);
        assert_eq!(per_app_dot(&[5000, 3000], 100), 100);
        let each = per_app_dot(&[900, 300], 50);
        assert!(pile(900, each) <= (PILE_HEIGHT / DOT_PITCH) as usize * PER_LINE);
        assert!(pile(900, each) * 2 > (PILE_HEIGHT / DOT_PITCH) as usize * PER_LINE / 2);
    }

    #[test]
    fn hours_read_on_a_twelve_hour_clock() {
        assert_eq!(twelve_hours(0), (12, "am"));
        assert_eq!(twelve_hours(9), (9, "am"));
        assert_eq!(twelve_hours(12), (12, "pm"));
        assert_eq!(twelve_hours(15), (3, "pm"));
        assert_eq!(percent_label(0.004), "<1%");
        assert_eq!(percent_label(0.38), "38%");
    }
}
