//! Every animated value of the companion, each one its own spring. Actions change targets and
//! kick velocities, so any action can interrupt another without a jump.

use std::f32::consts::TAU;

use gpui::{Pixels, Point, SharedString};
use state::{Clip, ClipId, Form};
use ui::{Metrics, Spring};

use super::away::Hiding;
use super::celebrate::Confetti;
use super::eye::Eye;
use super::form::Morph;
use super::mimic::Tint;
use super::offer::Offer;
use super::outfit::Wardrobe;
use super::stack::Pile;
use super::unfold::Unfold;
use super::{lerp, motion};

// The eyes in the 200-unit design of the compact companion.
pub(super) const DESIGN: f32 = 200.;
pub(super) const CORNER: f32 = 52.;
pub(super) const EYE_X: [f32; 2] = [-138., -62.];
pub(super) const EYE_Y: f32 = -58.;
pub(super) const EYE_RADIUS: f32 = 32.;
// In the panel, the eyes sit at the right of the header.
const PANEL_EYE_X: [f32; 2] = [-47., -25.];
pub(super) const PANEL_EYE_TOP: f32 = 26.;
const PANEL_EYE_RADIUS: f32 = 6.5;
// Where panel items come from, below their place, and how far they sink as they leave.
const REVEAL_FROM: f32 = 8.;
const REVEAL_LEAVE: f32 = 4.;
// Both bubbles over the companion, the words and the paste order, pop up from below, a little
// small, and leave upwards without a bounce.
pub(super) const BUBBLE_RISE: f32 = 8.;
pub(super) const BUBBLE_FROM: f32 = 0.88;
pub(super) const BUBBLE_LEAVE: f32 = -4.;
/// Showing another clip, it swells a little.
const BUBBLE_FLIP_KICK: f32 = 1.5;
// The "+1" over a tab pops up from it, stays a moment, then drifts up as it fades.
const PLUS_ONE_RISE: f32 = -14.;
const PLUS_ONE_FROM: f32 = 0.5;
const PLUS_ONE_LEAVE: f32 = -8.;
const PLUS_ONE_FOR: f32 = 0.55;
/// A tab taking a clip swells by about a sixth: the velocity kick on its scale.
const SWELL_KICK: f32 = 6.;
// A new collection's tab buds, then opens on the second note of `hatch`, in seconds.
const BUD: f32 = 0.55;
const BUD_FOR: f32 = 0.13;
const HATCH_KICK: f32 = 2.;
const HATCH_BLUR: f32 = 3.;
/// How far the compact body turns to look aside, then up or down, in radians.
const TURN: [f32; 2] = [0.55, 0.4];
/// How far its eyes move instead in 2D, in sides of it.
const FLAT_LOOK: [f32; 2] = [0.075, 0.07];
/// How far a clip taken out drops as it crumples.
const LEAVE_DROP: f32 = 6.;

/// Sizes and eye positions of both poses, relative to the body's bottom-right corner.
#[derive(Clone, Copy, Debug)]
pub struct Geometry {
    pub companion: f32,
    pub companion_radius: f32,
    pub panel: [f32; 2],
    /// The body's bottom-right corner in the window, which also holds room for overshoot.
    pub anchor: [f32; 2],
    pub side_reach: f32,
    pub panel_radius: f32,
    pub eyes: [[f32; 2]; 2],
    pub eye_radius: f32,
    pub panel_eyes: [[f32; 2]; 2],
    pub panel_eye_radius: f32,
}

impl Geometry {
    pub fn new(metrics: &Metrics) -> Self {
        let companion = f32::from(metrics.companion);
        let unit = companion / DESIGN;
        let panel = [
            f32::from(metrics.panel.width),
            f32::from(metrics.panel.height),
        ];
        Self {
            companion,
            companion_radius: CORNER * unit,
            panel,
            anchor: panel.map(|side| side + f32::from(metrics.overshoot)),
            side_reach: f32::from(metrics.side_reach),
            panel_radius: f32::from(metrics.panel_radius),
            eyes: EYE_X.map(|x| [x * unit, EYE_Y * unit]),
            eye_radius: EYE_RADIUS * unit,
            panel_eyes: PANEL_EYE_X.map(|x| [x, -(panel[1] - PANEL_EYE_TOP)]),
            panel_eye_radius: PANEL_EYE_RADIUS,
        }
    }
}

pub struct Body {
    pub width: Spring,
    pub height: Spring,
    pub radius: Spring,
    pub x: Spring,
    pub y: Spring,
    /// Degrees, around the bottom centre.
    pub rotation: Spring,
    /// Squash and stretch, around the bottom centre.
    pub scale_x: Spring,
    pub scale_y: Spring,
}

/// A panel item that fades in while rising to its place.
pub struct Reveal {
    pub opacity: Spring,
    pub offset: Spring,
}

impl Reveal {
    fn hidden() -> Self {
        Self {
            opacity: Spring::new(0., motion::SLIDE),
            offset: Spring::new(REVEAL_FROM, motion::SLIDE),
        }
    }

    pub fn show(&mut self) {
        self.opacity.to_with(1., motion::SLIDE);
        self.offset.to_with(0., motion::SLIDE);
    }

    pub fn hide(&mut self) {
        self.opacity.to_with(0., motion::QUICK);
        self.offset
            .to_with(self.offset.target() + REVEAL_LEAVE, motion::SLIDE);
    }

    /// Starts again from below, hidden.
    pub fn reset(&mut self, from: f32) {
        self.opacity.jump(0.);
        self.offset.jump(from);
    }
}

/// The tab a clip was just dropped on, swelling with it, then settling back.
pub struct Swell {
    pub tab: Option<usize>,
    /// How much bigger it is, as a share of its size.
    pub grow: Spring,
}

impl Swell {
    pub fn show(&mut self, tab: usize) {
        self.tab = Some(tab);
        self.grow.jump(0.);
        self.grow.kick(SWELL_KICK);
    }

    /// The tab's scale, 1 at rest.
    pub fn scale(&self, tab: usize) -> f32 {
        if self.tab == Some(tab) {
            1. + self.grow.value()
        } else {
            1.
        }
    }
}

/// The tab of a collection just made, coming out in its place.
pub struct Hatching {
    /// The collection's number.
    pub tab: Option<usize>,
    /// Seconds before the bud opens.
    left: f32,
    pub open: Spring,
}

impl Hatching {
    pub fn show(&mut self, tab: usize) {
        self.tab = Some(tab);
        self.left = BUD_FOR;
        self.open.jump(0.);
        self.open.to_with(BUD, motion::GULP);
    }

    pub fn budding(&self) -> bool {
        self.left > 0.
    }

    /// The tab's scale, its opacity and its blur: 1, 1 and 0 at rest.
    pub fn look(&self, tab: usize) -> [f32; 3] {
        if self.tab == Some(tab) {
            let open = self.open.value();
            let blur = HATCH_BLUR * (1. - open).clamp(0., 1.);
            [open.max(0.01), (open / BUD).clamp(0., 1.), blur]
        } else {
            [1., 1., 0.]
        }
    }

    fn step(&mut self, dt: f32) {
        if self.budding() {
            self.left -= dt;
            if !self.budding() {
                self.open.to_with(1., motion::HATCH);
                self.open.kick(HATCH_KICK);
            }
        } else if self.open.is_at_rest() {
            self.tab = None;
        }
    }
}

/// The "+1" over the tab a clip was just dropped on.
pub struct PlusOne {
    /// The collection's number.
    pub tab: Option<usize>,
    /// Seconds before it leaves.
    left: f32,
    pub y: Spring,
    pub scale: Spring,
    pub opacity: Spring,
}

impl PlusOne {
    pub fn show(&mut self, tab: usize) {
        self.tab = Some(tab);
        self.left = PLUS_ONE_FOR;
        self.opacity.jump(1.);
        self.y.jump(0.);
        self.y.to_with(PLUS_ONE_RISE, motion::POP);
        self.scale.jump(PLUS_ONE_FROM);
        self.scale.to_with(1., motion::POP);
    }

    fn step(&mut self, dt: f32) {
        if self.left > 0. {
            self.left -= dt;
            if self.left <= 0. {
                self.opacity.to_with(0., motion::SLIDE);
                self.y
                    .to_with(PLUS_ONE_RISE + PLUS_ONE_LEAVE, motion::SLIDE);
            }
        }
    }
}

/// A clip taken out of the list, crumpling up where it was as it fades.
pub struct Leaving {
    /// The clip, and its row's place in the list, or its card's: `[left, top]`.
    pub clip: Option<(Clip, [f32; 2])>,
    /// From 0 to 1 as it crumples in from the sides.
    pub squeeze: Spring,
    pub drop: Spring,
    pub opacity: Spring,
}

impl Leaving {
    pub fn show(&mut self, clip: Clip, at: [f32; 2]) {
        self.clip = Some((clip, at));
        self.squeeze.jump(0.);
        self.squeeze.to(1.);
        self.drop.jump(0.);
        self.drop.to(LEAVE_DROP);
        self.opacity.jump(1.);
        self.opacity.to(0.);
    }

    fn step(&mut self) {
        if self.clip.is_some() && self.opacity.value() < 0.01 {
            self.clip = None;
        }
    }
}

/// A deleted collection's tab, closing up in its place among the tabs.
pub struct Closing {
    pub tab: Option<ClosedTab>,
    /// From 1 (its full width) to 0.
    pub open: Spring,
}

pub struct ClosedTab {
    pub name: SharedString,
    /// Its place among the collections after History.
    pub index: usize,
    pub width: f32,
    pub active: bool,
}

impl Closing {
    pub fn show(&mut self, tab: ClosedTab) {
        self.tab = Some(tab);
        self.open.jump(1.);
        self.open.to(0.);
    }

    fn step(&mut self) {
        if self.tab.is_some() && self.open.value() < 0.01 {
            self.tab = None;
        }
    }
}

/// The trash of the row hovered coming in, and of the one left going out.
pub struct Hover {
    current: (Option<ClipId>, Spring),
    previous: (Option<ClipId>, Spring),
}

impl Hover {
    pub fn enter(&mut self, clip: ClipId) {
        if self.current.0 != Some(clip) {
            std::mem::swap(&mut self.current, &mut self.previous);
            self.previous.1.to_with(0., motion::QUICK);
            self.current.0 = Some(clip);
            self.current.1.jump(0.);
        }
        self.current.1.to_with(1., motion::HOVER);
    }

    pub fn leave(&mut self, clip: ClipId) {
        if self.current.0 == Some(clip) {
            self.current.1.to_with(0., motion::QUICK);
        }
    }

    pub fn clear(&mut self) {
        for (clip, shown) in [&mut self.current, &mut self.previous] {
            *clip = None;
            shown.jump(0.);
        }
    }

    /// From 0 to 1 as the clip's trash comes in.
    pub fn shown(&self, clip: ClipId) -> f32 {
        [&self.current, &self.previous]
            .into_iter()
            .find(|(hovered, _)| *hovered == Some(clip))
            .map_or(0., |(_, shown)| shown.value().clamp(0., 1.))
    }
}

/// The word bubble above the compact companion.
pub struct Bubble {
    pub text: SharedString,
    /// The clip it tells of, pictured next to the text.
    pub clip: Option<Clip>,
    /// Seconds before it leaves.
    left: f32,
    pub y: Spring,
    pub scale: Spring,
    pub opacity: Spring,
}

impl Bubble {
    pub fn show(&mut self, text: impl Into<SharedString>, ms: f32) {
        self.text = text.into();
        self.clip = None;
        self.left = ms / 1000.;
        self.opacity.to_with(1., motion::QUICK);
        self.y.jump(BUBBLE_RISE);
        self.y.to_with(0., motion::POP);
        self.scale.jump(BUBBLE_FROM);
        self.scale.to_with(1., motion::POP);
    }

    /// Shows `clip` and its name, instead of the clip it already shows.
    pub fn flip_to(&mut self, clip: Clip, name: impl Into<SharedString>, ms: f32) {
        if self.opacity.target() < 1. {
            self.show(name, ms);
        } else {
            self.text = name.into();
            self.left = ms / 1000.;
            self.scale.kick(BUBBLE_FLIP_KICK);
        }
        self.clip = Some(clip);
    }

    pub fn hide(&mut self) {
        self.left = 0.;
        self.opacity.to_with(0., motion::QUICK);
        self.y.to_with(BUBBLE_LEAVE, motion::QUICK);
    }

    /// Or on its way out.
    pub fn is_hidden(&self) -> bool {
        self.opacity.target() == 0.
    }

    fn step(&mut self, dt: f32) {
        if self.left > 0. {
            self.left -= dt;
            if self.left <= 0. {
                self.hide();
            }
        }
    }
}

pub struct Rig {
    pub geometry: Geometry,
    pub body: Body,
    pub eyes: [Eye; 2],
    pub eye_scale: Spring,
    /// From 0 to 1 as a bar comes out between the eyes, the two ends of a link.
    pub link_bar: Spring,
    /// How far the eyes slide in the panel, in pixels, to look around.
    pub look: [Spring; 2],
    /// The compact body's yaw and pitch, in radians, as it turns to look.
    pub turn: [Spring; 2],
    /// How far round it turned on itself besides, in radians.
    pub spin: Spring,
    /// From 0 (3D) to 1 (2D).
    pub flat: Spring,
    /// The shape of the compact body.
    pub form: Morph,
    /// Where the eyes look while an action directs them, from -1 to 1 on each axis.
    pub look_override: Option<[f32; 2]>,
    pub header: Reveal,
    pub search: Reveal,
    pub rows: Vec<Reveal>,
    pub footer: Reveal,
    /// How far the clip list is scrolled down, in pixels.
    pub scroll: Spring,
    pub scrollbar: Spring,
    /// How far the tabs are scrolled right, in pixels.
    pub tabs_offset: Spring,
    /// The list's sideways offset, in pixels, as it slides in from the side of the tab shown.
    pub tab_slide: Spring,
    pub tab_fade: Spring,
    /// A clip's row unfolding into its details, over the clip list.
    pub page: Unfold,
    /// How far a clip's details are scrolled down, in pixels.
    pub details_scroll: Spring,
    /// How far the text of a clip's details is scrolled down in its box, in pixels.
    pub text_scroll: Spring,
    pub text_scrollbar: Spring,
    /// From 0 (folded) to 1 (unfolded): the text read in the image of a clip's details.
    pub read_text: Spring,
    pub plus_one: PlusOne,
    pub swell: Swell,
    /// From 0 (the + button) to 1 (the field where a new collection's name is typed).
    pub new_field: Spring,
    pub hatching: Hatching,
    pub closing: Closing,
    pub leaving: Leaving,
    pub hover: Hover,
    /// The section whose first row was taken out: its header stays while the rows below
    /// move up to it.
    pub held_header: Option<usize>,
    /// Each clip's offset, `[x, y]`, while one is dragged through a collection: they part where
    /// it would go. In the grid, the cards also glide on them to their new places.
    pub sort: Vec<[Spring; 2]>,
    /// Each collection's tab offset while one is dragged along them: they part where it would
    /// go.
    pub tab_sort: Vec<Spring>,
    /// From 0 (awake) to 1 (asleep): deepens and slows the breathing.
    pub sleep: Spring,
    /// Moves the whole companion off its anchor, while the window moves to make room for the
    /// panel.
    pub shift: [Spring; 2],
    pub hiding: Hiding,
    pub bubble: Bubble,
    pub pile: Pile,
    pub offer: Offer,
    pub tint: Tint,
    pub wardrobe: Wardrobe,
    pub confetti: Confetti,
    /// From 0 (the clip list) to 1 (the year in review over it).
    pub wrapped: Spring,
}

impl Rig {
    pub fn compact(geometry: Geometry, rows: usize) -> Self {
        let spring = |value, config| Spring::new(value, config);
        Self {
            geometry,
            body: Body {
                width: spring(geometry.companion, motion::PANEL),
                height: spring(geometry.companion, motion::PANEL),
                radius: spring(geometry.companion_radius, motion::PANEL),
                x: spring(0., motion::BODY),
                y: spring(0., motion::BODY),
                rotation: spring(0., motion::BODY),
                scale_x: spring(1., motion::JELLY),
                scale_y: spring(1., motion::JELLY),
            },
            eyes: geometry
                .eyes
                .map(|centre| Eye::new(centre, geometry.eye_radius)),
            eye_scale: spring(1., motion::POP),
            link_bar: spring(0., motion::POP),
            look: [spring(0., motion::LOOK), spring(0., motion::LOOK)],
            turn: [spring(0., motion::LOOK), spring(0., motion::LOOK)],
            spin: spring(0., motion::TWIRL),
            flat: spring(0., motion::SLOW),
            form: Morph::new(Form::default()),
            look_override: None,
            header: Reveal::hidden(),
            search: Reveal::hidden(),
            rows: (0..rows).map(|_| Reveal::hidden()).collect(),
            footer: Reveal::hidden(),
            scroll: spring(0., motion::GLIDE),
            scrollbar: spring(0., motion::QUICK),
            tabs_offset: spring(0., motion::GLIDE),
            tab_slide: spring(0., motion::SLIDE),
            tab_fade: spring(1., motion::SLIDE),
            page: Unfold::new(),
            details_scroll: spring(0., motion::GLIDE),
            text_scroll: spring(0., motion::GLIDE),
            text_scrollbar: spring(0., motion::QUICK),
            read_text: spring(0., motion::SLIDE),
            swell: Swell {
                tab: None,
                grow: spring(0., motion::POP),
            },
            plus_one: PlusOne {
                tab: None,
                left: 0.,
                y: spring(0., motion::POP),
                scale: spring(1., motion::POP),
                opacity: spring(0., motion::SLIDE),
            },
            new_field: spring(0., motion::MORPH),
            hatching: Hatching {
                tab: None,
                left: 0.,
                open: spring(1., motion::POP),
            },
            closing: Closing {
                tab: None,
                open: spring(0., motion::QUICK),
            },
            hover: Hover {
                current: (None, spring(0., motion::QUICK)),
                previous: (None, spring(0., motion::QUICK)),
            },
            leaving: Leaving {
                clip: None,
                squeeze: spring(0., motion::GULP),
                drop: spring(0., motion::QUICK),
                opacity: spring(0., motion::SLIDE),
            },
            held_header: None,
            sort: Vec::new(),
            tab_sort: Vec::new(),
            sleep: spring(0., motion::SLOW),
            shift: [spring(0., motion::GLIDE), spring(0., motion::GLIDE)],
            hiding: Hiding::new(),
            bubble: Bubble {
                text: SharedString::default(),
                clip: None,
                left: 0.,
                y: spring(BUBBLE_RISE, motion::POP),
                scale: spring(BUBBLE_FROM, motion::POP),
                opacity: spring(0., motion::QUICK),
            },
            pile: Pile::new(),
            offer: Offer::new(),
            tint: Tint::new(),
            wardrobe: Wardrobe::new(),
            confetti: Confetti::default(),
            wrapped: spring(0., motion::QUICK),
        }
    }

    /// From 0 (compact) to 1 (panel), following the body's height.
    pub fn panelness(&self) -> f32 {
        let compact = self.geometry.companion;
        ((self.body.height.value() - compact) / (self.geometry.panel[1] - compact)).clamp(0., 1.)
    }

    /// Which way `cursor` is from its eyes, from -1 to 1 on each axis, all the way from `range`
    /// pixels. `anchor` is its bottom-right corner.
    pub fn gaze(&self, [ax, ay]: [f32; 2], cursor: Point<Pixels>, range: f32) -> [f32; 2] {
        let [left, right] = &self.eyes;
        let dx = f32::from(cursor.x) - ax - (left.x.value() + right.x.value()) / 2.;
        let dy = f32::from(cursor.y) - ay - (left.y.value() + right.y.value()) / 2.;
        let distance = dx.hypot(dy).max(1.);
        let reach = (distance / range).min(1.);
        [dx / distance * reach, dy / distance * reach]
    }

    /// Looks that way: the compact body turns its head, the panel's eyes move `in_panel` pixels.
    pub fn look_toward(&mut self, toward: [f32; 2], in_panel: [f32; 2]) {
        let panelness = self.panelness();
        for axis in [0, 1] {
            self.turn[axis].to(toward[axis] * TURN[axis]);
            let compact = FLAT_LOOK[axis] * self.geometry.companion * self.flat.value();
            self.look[axis].to(toward[axis] * lerp(compact, in_panel[axis], panelness));
        }
    }

    /// Turns all the way round, back to facing us.
    pub fn twirl(&mut self) {
        self.spin.jump(self.spin.value() - TAU);
        self.spin.to_with(0., motion::TWIRL);
    }

    pub fn step(&mut self, dt: f32) {
        self.bubble.step(dt);
        self.tint.step(dt);
        self.wardrobe.step(dt);
        self.confetti.step(dt);
        self.plus_one.step(dt);
        self.leaving.step();
        self.hatching.step(dt);
        self.closing.step();
        self.page.step(dt);
        self.for_each_spring(&mut |spring| {
            spring.step(dt);
        });
    }

    fn for_each_spring(&mut self, f: &mut impl FnMut(&mut Spring)) {
        let body = &mut self.body;
        for spring in [
            &mut body.width,
            &mut body.height,
            &mut body.radius,
            &mut body.x,
            &mut body.y,
            &mut body.rotation,
            &mut body.scale_x,
            &mut body.scale_y,
            &mut self.eye_scale,
            &mut self.spin,
            &mut self.flat,
            &mut self.link_bar,
            &mut self.scroll,
            &mut self.scrollbar,
            &mut self.tabs_offset,
            &mut self.tab_slide,
            &mut self.tab_fade,
            &mut self.details_scroll,
            &mut self.text_scroll,
            &mut self.text_scrollbar,
            &mut self.read_text,
            &mut self.swell.grow,
            &mut self.plus_one.y,
            &mut self.plus_one.scale,
            &mut self.plus_one.opacity,
            &mut self.new_field,
            &mut self.hatching.open,
            &mut self.closing.open,
            &mut self.hover.current.1,
            &mut self.hover.previous.1,
            &mut self.leaving.squeeze,
            &mut self.leaving.drop,
            &mut self.leaving.opacity,
            &mut self.sleep,
            &mut self.hiding.out,
            &mut self.bubble.y,
            &mut self.bubble.scale,
            &mut self.bubble.opacity,
            &mut self.tint.amount,
            &mut self.wardrobe.shades,
            &mut self.wardrobe.lit,
            &mut self.wardrobe.christmas.lights,
            &mut self.wardrobe.christmas.race,
            &mut self.wrapped,
        ] {
            f(spring);
        }
        self.form.springs().for_each(&mut *f);
        self.look.iter_mut().for_each(&mut *f);
        self.turn.iter_mut().for_each(&mut *f);
        self.sort.iter_mut().flatten().for_each(&mut *f);
        self.tab_sort.iter_mut().for_each(&mut *f);
        self.shift.iter_mut().for_each(&mut *f);
        self.pile.springs().into_iter().for_each(&mut *f);
        self.offer.springs().for_each(&mut *f);
        for eye in &mut self.eyes {
            eye.for_each_spring(f);
        }
        let reveals = [&mut self.header, &mut self.search, &mut self.footer]
            .into_iter()
            .chain(self.rows.iter_mut());
        for reveal in reveals {
            f(&mut reveal.opacity);
            f(&mut reveal.offset);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn twirls_once_and_ends_facing_us() {
        let mut rig = Rig::compact(Geometry::new(&ui::Theme::dark().metrics), 0);
        rig.twirl();
        assert!((rig.spin.value().cos() - 1.).abs() < 1e-3);
        let mut away = 1_f32;
        for _ in 0..180 {
            rig.step(1. / 60.);
            away = away.min(rig.spin.value().cos());
        }
        assert!(away < -0.9);
        assert!(rig.spin.value().abs() < 0.01);
    }

    #[test]
    fn a_new_tab_buds_then_opens_on_the_second_note() {
        let mut hatching = Hatching {
            tab: None,
            left: 0.,
            open: Spring::new(1., motion::POP),
        };
        assert_eq!(hatching.look(3), [1., 1., 0.]);
        hatching.show(3);
        assert_eq!(hatching.look(2), [1., 1., 0.]);
        let mut run = |seconds: f32| {
            for _ in 0..(seconds * 240.).round() as usize {
                hatching.step(1. / 240.);
                hatching.open.step(1. / 240.);
            }
            hatching.look(3)
        };
        let [bud, _, blur] = run(BUD_FOR - 0.01);
        assert!((bud - BUD).abs() < 0.05 && blur > 1., "{bud} {blur}");
        let [open, opacity, blur] = run(0.14);
        assert!((1.03..1.05).contains(&open), "{open}");
        assert_eq!([opacity, blur], [1., 0.]);
        assert_eq!(run(2.), [1., 1., 0.]);
        assert_eq!(hatching.tab, None);
    }
}
