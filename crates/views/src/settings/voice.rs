//! The volume, as Mimiq's voice: a wave of bars, and the giant number, which fills up
//! like a glass. Either can be dragged.

use gpui::{App, Bounds, Div, Pixels, Point, canvas, div, fill, point, prelude::*, px, size};
use ui::{ActiveTheme, Spring};

use super::FEET;
use super::sheet::{CAPITALS, WORD_SIZE, WORD_TOP};
use crate::companion::motion;

// The wave: a bar is a dot past the volume.
const BARS: usize = 31;
const WIDTH: f32 = 350.;
const PITCH: f32 = 10.;
const BAR: f32 = 4.;
const LOWEST: f32 = 6.;
const HIGHEST: f32 = 38.;
/// How tall it gets when it barely sings, for 1 at its loudest.
const QUIET: f32 = 0.3;

// Each bar dances at its own height and pace.
const HEIGHTS: [f32; 2] = [0.45, 0.55];
const DANCE: [f32; 2] = [0.62, 0.38];
const PACE: f32 = 5.;
const BEAT: f32 = 7.;

// What fills the number, for its capitals' height being 1: it goes a little past both ends, for the
// number to be full, or empty, and ripples less and less towards them.
const BRIM: f32 = 0.022;
const RIPPLE: f32 = 0.0195;
const CALM_WHEN_EMPTY: f32 = 8.;
const CALM_WHEN_FULL: f32 = 15.;
/// In pixels, and in radians per second.
const RIPPLE_LENGTH: f32 = 44.;
const RIPPLE_SPEED: f32 = 3.;

/// What is held to change the volume.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Handle {
    Wave,
    Number,
}

impl Handle {
    /// The volume where the cursor is, in the window.
    pub fn volume_at(self, at: Point<Pixels>) -> f32 {
        let volume = match self {
            Self::Wave => {
                let width = BARS as f32 * PITCH;
                (f32::from(at.x) - (FEET[0] - width / 2.)) / width
            }
            Self::Number => 1. - (f32::from(at.y) - WORD_TOP) / (WORD_SIZE * CAPITALS),
        };
        (volume.clamp(0., 1.) * 100.).round() / 100.
    }
}

/// The top of what fills the number.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Surface {
    level: f32,
    ripple: f32,
    phase: f32,
}

impl Surface {
    /// How far up the number it is, `x` pixels along: 0 at its foot, 1 at its top.
    pub fn at(&self, x: f32) -> f32 {
        self.level - self.ripple * (x / RIPPLE_LENGTH + self.phase).sin()
    }
}

pub struct Voice {
    pub held: Option<Handle>,
    clock: f32,
    /// How high each bar dances, from 0 to 1.
    bars: [Spring; BARS],
    volume: Spring,
}

impl Voice {
    pub fn new() -> Self {
        Self {
            held: None,
            clock: 0.,
            bars: [(); BARS].map(|()| Spring::new(0., motion::JELLY)),
            volume: Spring::new(0., motion::GLIDE),
        }
    }

    /// Empties, to fill up again.
    pub fn pour(&mut self) {
        self.volume.jump(0.);
        for bar in &mut self.bars {
            bar.jump(0.);
        }
    }

    /// `beat`: Mimiq starts a note.
    pub fn step(&mut self, volume: f32, beat: bool, dt: f32) {
        self.clock += dt;
        self.volume.to(volume);
        self.volume.step(dt);
        for (i, bar) in self.bars.iter_mut().enumerate() {
            let at = i as f32;
            let height =
                HEIGHTS[0] + HEIGHTS[1] * ((at * 1.7).sin() * (at * 0.63 + 1.).cos()).abs();
            let pace = PACE + (i % 3) as f32;
            let dance = DANCE[0] + DANCE[1] * (self.clock * pace + at * 1.3).sin();
            bar.to(if volume > 0. { height * dance } else { 0. });
            if beat {
                bar.kick(BEAT * height * volume);
            }
            bar.step(dt);
        }
    }

    /// What fills the number, unless it is empty.
    pub fn surface(&self) -> Option<Surface> {
        let volume = self.volume.value();
        let rough = (CALM_WHEN_EMPTY * volume).min(CALM_WHEN_FULL * (1. - volume));
        (volume > 0.002).then(|| Surface {
            level: volume * (1. + 2. * BRIM) - BRIM,
            ripple: RIPPLE * rough.clamp(0., 1.),
            phase: self.clock * RIPPLE_SPEED,
        })
    }

    pub fn wave(&self, cx: &App) -> Div {
        let theme = cx.theme();
        let (track, on) = (theme.colors.control_track, theme.colors.knob);
        let volume = self.volume.value().clamp(0., 1.);
        let loud = QUIET + (1. - QUIET) * volume;
        let bars: Vec<_> = self
            .bars
            .iter()
            .enumerate()
            .map(|(i, bar)| {
                let lit = (volume * BARS as f32 - i as f32).clamp(0., 1.);
                let tall = LOWEST + (HIGHEST - LOWEST) * bar.value().clamp(0., 1.) * loud;
                let height = BAR + (tall - BAR) * lit;
                (height, track.blend(on.opacity(lit)))
            })
            .collect();
        div()
            .w(px(WIDTH))
            .h(theme.metrics.control)
            .rounded_full()
            .bg(theme.colors.control)
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, _| {
                        let centre = bounds.center();
                        for (i, (height, color)) in bars.iter().enumerate() {
                            let x = (i as f32 - (BARS - 1) as f32 / 2.) * PITCH - BAR / 2.;
                            let origin = point(centre.x + px(x), centre.y - px(height / 2.));
                            let bar = Bounds::new(origin, size(px(BAR), px(*height)));
                            window.paint_quad(fill(bar, *color).corner_radii(px(BAR / 2.)));
                        }
                    },
                )
                .size_full(),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after_a_while(volume: f32) -> Voice {
        let mut voice = Voice::new();
        for frame in 0..120 {
            voice.step(volume, frame % 37 == 0, 1. / 60.);
        }
        voice
    }

    #[test]
    fn the_number_is_empty_full_or_in_between() {
        assert_eq!(after_a_while(0.).surface(), None);
        let across = |volume| {
            let surface = after_a_while(volume).surface().unwrap();
            (0..500).map(move |x| surface.at(x as f32))
        };
        assert!(across(1.).all(|top| top > 1.01));
        assert!(across(0.5).all(|top| (0.47..0.53).contains(&top)));
        assert!(across(0.5).fold(0., f32::max) > 0.51);
    }

    #[test]
    fn both_handles_go_from_silent_to_full() {
        let at = |x, y| point(px(x), px(y));
        let number = |y| Handle::Number.volume_at(at(452., y));
        assert_eq!([number(40.), number(411.)], [1., 0.]);
        assert!((number(192.) - 0.5).abs() < 0.01);
        let wave = |x| Handle::Wave.volume_at(at(x, 470.));
        assert_eq!([wave(280.), wave(452.), wave(620.)], [0., 0.5, 1.]);
    }
}
