use std::f32::consts::PI;

use gpui::Hsla;
use ui::Spring;

use super::mimic;
use super::motion;
use super::pose::Pose;

const LIGHT_RADIUS: f32 = 6.2;
const LIGHT_GLOW: f32 = 40.;
const LIGHTS_INSET: f32 = 13.;

const LIGHTS: usize = 16;
const COLORS: [(u32, f32); 2] = [(0xff2e43, 0.62), (0xffffff, 0.42)];
const WAVE: f32 = 4.;
const PACE: f32 = 1.1;
const RUSH: f32 = 16.;
const DIMMED: f32 = 0.45;
const RACE: f32 = 5.;
const SLEEPY: f32 = 0.6;
const GONE: f32 = 0.01;

pub struct Lamp {
    pub at: [f32; 2],
    pub radius: f32,
    pub color: Hsla,
    pub reach: f32,
    pub strength: f32,
}

pub struct Christmas {
    pub lights: Spring,
    pub race: Spring,
    running: f32,
}

impl Christmas {
    pub fn new() -> Self {
        Self {
            lights: Spring::new(0., motion::POP),
            race: Spring::new(0., motion::RACE),
            running: 0.,
        }
    }

    pub fn step(&mut self, dt: f32) {
        self.running = (self.running + dt * (PACE + RUSH * self.race.value().max(0.))) % 2.;
    }

    pub fn wear(&mut self, on: bool) {
        let coming = if on { motion::POP } else { motion::QUICK };
        self.lights.to_with(f32::from(on), coming);
    }

    pub fn cheer(&mut self) {
        self.race.kick(RACE);
    }

    pub fn lights(&self, pose: &Pose, body: Hsla, unit: f32, sleep: f32) -> Vec<Lamp> {
        let worn = self.lights.value();
        if worn < GONE {
            return Vec::new();
        }
        pose.around::<LIGHTS>(LIGHTS_INSET * unit)
            .into_iter()
            .enumerate()
            .map(|(i, at)| {
                let phase = self.running - i as f32 / WAVE;
                let on = (0.5 + 0.75 * (phase * PI).sin()).clamp(0.08, 1.);
                let on = on * (1. - SLEEPY * sleep);
                let (color, strength) = COLORS[i % COLORS.len()];
                let color = mimic::color(color);
                let off = body.blend(color.opacity(DIMMED));
                Lamp {
                    at,
                    radius: LIGHT_RADIUS * unit * worn,
                    color: off.blend(color.opacity(on)),
                    reach: LIGHT_GLOW * unit,
                    strength: strength * on * worn.min(1.),
                }
            })
            .collect()
    }
}
