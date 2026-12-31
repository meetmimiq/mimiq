//! What the companion wears on some days, made of its eyes. On Halloween, they are carved as a
//! pumpkin's, lit from inside. To nap in summer, they turn into sunglasses. It has fairy
//! lights from December 1st to Christmas. Or the one chosen in the settings, every day.

use gpui::Hsla;
use jiff::Zoned;
use jiff::civil::Date;
use state::Wear;
use ui::Spring;

use super::celebrate::new_year;
use super::christmas::Christmas;
use super::eye::Eye;
use super::eye_shapes::EyeShape;
use super::mimic::{self, ORANGE, YELLOW};
use super::rig::Rig;
use super::{Companion, Mode, motion};

/// Seconds between two looks at the calendar: the new year is celebrated on time.
const CHECK_EVERY: f64 = 1.;
/// Past this, the body is too far into the panel to wear anything.
const COMPACT: f32 = 0.02;
const GONE: f32 = 0.01;

// On the lenses, their radius being 1.
const BRIDGE: [f32; 2] = [-0.42, -0.2];
/// The bridge goes this far into each lens.
const BRIDGE_FROM: f32 = 0.7;
const GLARES: [[[f32; 2]; 4]; 2] = [
    [[0.02, -0.3], [0.3, -0.3], [-0.12, 0.36], [-0.4, 0.36]],
    [[0.44, -0.3], [0.56, -0.3], [0.14, 0.36], [0.02, 0.36]],
];

/// How fast the light in the pumpkin flickers, in radians per second, and how much it yellows.
const FLICKER: [f64; 2] = [5.3, 8.9];
const FLICKER_DEPTH: f32 = 0.3;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outfit {
    Pumpkin,
    /// Only worn asleep, unless it was chosen.
    Sunglasses,
    Lights,
}

impl Outfit {
    pub fn of(today: Date) -> Option<Self> {
        match (today.month(), today.day()) {
            (10, 31) => Some(Self::Pumpkin),
            (6..=8, _) => Some(Self::Sunglasses),
            (12, 1..=25) => Some(Self::Lights),
            _ => None,
        }
    }

    /// The one to wear, `of_day` being what the day calls for.
    pub fn to_wear(wear: Wear, of_day: Option<Self>) -> Option<Self> {
        match wear {
            Wear::Automatic => of_day,
            Wear::Nothing => None,
            Wear::Pumpkin => Some(Self::Pumpkin),
            Wear::Sunglasses => Some(Self::Sunglasses),
            Wear::Lights => Some(Self::Lights),
        }
    }
}

/// What a part of an outfit is made of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stuff {
    Body,
    Eyes,
}

pub struct Part {
    pub outline: Vec<[f32; 2]>,
    pub stuff: Stuff,
}

pub struct Wardrobe {
    /// From 0 to 1 as what makes sunglasses of the eyes comes on.
    pub shades: Spring,
    /// From 0 to 1 as the eyes light up as a pumpkin's.
    pub lit: Spring,
    pub christmas: Christmas,
    clock: f64,
}

impl Wardrobe {
    pub fn new() -> Self {
        Self {
            shades: Spring::new(0., motion::POP),
            lit: Spring::new(0., motion::SLOW),
            christmas: Christmas::new(),
            clock: 0.,
        }
    }

    pub fn step(&mut self, dt: f32) {
        self.clock += f64::from(dt);
        self.christmas.step(dt);
    }

    /// Dresses `eyes`: `rest` is what they look like when round, and what makes sunglasses of them
    /// comes on once they are lenses. Only a pumpkin's eyes stay when it is not `compact`.
    pub fn dress(
        &mut self,
        outfit: Option<Outfit>,
        eyes: &mut [Eye; 2],
        rest: EyeShape,
        compact: bool,
    ) {
        let shaded = compact
            && outfit == Some(Outfit::Sunglasses)
            && eyes.iter().all(|eye| eye.looks_like(EyeShape::Lens));
        let coming = if shaded { motion::POP } else { motion::QUICK };
        self.shades.to_with(f32::from(shaded), coming);
        self.lit.to(f32::from(outfit == Some(Outfit::Pumpkin)));
        self.christmas
            .wear(compact && outfit == Some(Outfit::Lights));
        for eye in eyes {
            eye.set_rest(rest);
        }
    }

    pub fn shades_shown(&self) -> f32 {
        self.shades.value().clamp(0., 1.)
    }

    /// The eyes' color, from their own.
    pub fn eyes(&self, own: Hsla) -> Hsla {
        let flicker = FLICKER
            .map(|speed| (self.clock * speed).sin() as f32)
            .iter()
            .sum::<f32>()
            / 4.
            + 0.5;
        let light =
            mimic::color(ORANGE).blend(mimic::color(YELLOW).opacity(flicker * FLICKER_DEPTH));
        own.blend(light.opacity(self.lit.value().clamp(0., 1.)))
    }

    /// What makes sunglasses of two lenses, their radius given on each axis: a bridge, and the light
    /// on them.
    pub fn over(&self, [left, right]: [[f32; 2]; 2], [radius, half_height]: [f32; 2]) -> Vec<Part> {
        if self.shades_shown() < GONE {
            return Vec::new();
        }
        let [top, bottom] = BRIDGE.map(|y| y * half_height);
        let (from, to) = (
            left[0] + BRIDGE_FROM * radius,
            right[0] - BRIDGE_FROM * radius,
        );
        let mut parts = vec![Part {
            outline: vec![
                [from, left[1] + top],
                [to, right[1] + top],
                [to, right[1] + bottom],
                [from, left[1] + bottom],
            ],
            stuff: Stuff::Eyes,
        }];
        for [x, y] in [left, right] {
            parts.extend(GLARES.map(|glare| {
                Part {
                    outline: glare
                        .map(|[dx, dy]| [x + dx * radius, y + dy * half_height])
                        .into(),
                    stuff: Stuff::Body,
                }
            }));
        }
        parts
    }
}

impl Rig {
    /// Puts `outfit` on a compact body that shows what it looks like, whatever it does.
    pub fn model(&mut self, outfit: Option<Outfit>) {
        let rest = match outfit {
            Some(Outfit::Pumpkin) => EyeShape::Triangle,
            Some(Outfit::Sunglasses) => EyeShape::Lens,
            _ => EyeShape::Circle,
        };
        self.wardrobe.dress(outfit, &mut self.eyes, rest, true);
    }
}

impl Companion {
    /// Puts on what was chosen, or what the day calls for. A pumpkin's eyes stay. Sunglasses come off
    /// to open, and for its eyes to show how it feels.
    pub(super) fn dress(&mut self, now: f64) {
        if now - self.calendar_seen_at > CHECK_EVERY {
            self.calendar_seen_at = now;
            let today = Zoned::now().date();
            if self.dressed_for != Some(today) {
                if let Some(new_year) = self.dressed_for.and_then(|day| new_year(day, today)) {
                    self.milestone = Some(new_year);
                }
                self.dressed_for = Some(today);
                self.outfit_of_day = Outfit::of(today);
            }
        }
        self.outfit = Outfit::to_wear(self.wear, self.outfit_of_day);
        let compact = self.mode == Mode::Idle && self.rig.panelness() < COMPACT;
        let rest = match self.outfit {
            Some(Outfit::Pumpkin) => EyeShape::Triangle,
            Some(Outfit::Sunglasses)
                if self.wear == Wear::Sunglasses
                    && compact
                    && !self.timeline.busy()
                    && !self.petted()
                    && !self.carrying_files
                    && !self.asleep() =>
            {
                EyeShape::Lens
            }
            _ => EyeShape::Circle,
        };
        let Rig { wardrobe, eyes, .. } = &mut self.rig;
        wardrobe.dress(self.outfit, eyes, rest, compact);
    }
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    #[test]
    fn dresses_for_the_day() {
        let on = |month, day| Outfit::of(date(2026, month, day));
        assert_eq!(on(10, 31), Some(Outfit::Pumpkin));
        assert_eq!(on(10, 30), None);
        assert_eq!(on(7, 14), Some(Outfit::Sunglasses));
        assert_eq!(on(11, 30), None);
        assert_eq!(on(12, 1), Some(Outfit::Lights));
        assert_eq!(on(12, 25), Some(Outfit::Lights));
        assert_eq!(on(12, 26), None);
    }

    #[test]
    fn the_outfit_chosen_comes_before_the_day_s() {
        let halloween = Some(Outfit::Pumpkin);
        let wears = |wear| Outfit::to_wear(wear, halloween);
        assert_eq!(wears(Wear::Automatic), halloween);
        assert_eq!(wears(Wear::Nothing), None);
        assert_eq!(wears(Wear::Sunglasses), Some(Outfit::Sunglasses));
        assert_eq!(Outfit::to_wear(Wear::Automatic, None), None);
    }
}
