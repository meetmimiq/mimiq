//! The entrance at launch: the companion sprouts from the taskbar, eyes shut, stretches, opens
//! one eye then the other, looks around, smiles at you and says its name.

use sound::{Sound, play};

use super::eye_shapes::EyeShape;
use super::{BLINK_HOLD_MS, BLINK_SHUT, Companion, motion};

/// Its width as it starts, flat on the taskbar.
const SPROUT_WIDTH: f32 = 0.5;
const SPROUT_AT: f32 = 250.;
const STRETCH_AT: f32 = 700.;
const STRETCH: [f32; 2] = [0.9, 1.16];
const STRETCH_EYES: f32 = 0.75;
const SETTLE_AT: f32 = 1250.;
/// The right eye opens first.
const EYES_OPEN_AT: [f32; 2] = [1500., 1420.];
const BLINKS_AT: [f32; 2] = [1680., 1880.];
const LOOKS: [(f32, [f32; 2]); 2] = [(2050., [-0.9, -0.1]), (2500., [0.9, -0.1])];
const GREET_AT: f32 = 2950.;
const GREET_CROUCH: [f32; 2] = [1.05, 0.93];
/// "Mi-miq": when each syllable sounds, and how much each eye bounces on it. The one whose note
/// it is leads.
const SYLLABLES: [(f32, [f32; 2]); 2] = [(20., [7., 3.5]), (185., [5., 10.])];
const GREET_HOP: f32 = -120.;
const LAST_NOTE_AT: f32 = 330.;
const GREET_FOR: f32 = 900.;

impl Companion {
    pub(super) fn enter(&mut self) {
        let rig = &mut self.rig;
        rig.body.scale_x.jump(SPROUT_WIDTH);
        rig.body.scale_y.jump(0.);
        for eye in &mut rig.eyes {
            eye.jump_shape(EyeShape::Closed);
        }
        rig.look_override = Some([0., 0.]);
        let timeline = &mut self.timeline;
        timeline.cue(SPROUT_AT, |rig| {
            play(Sound::Sprout);
            rig.body.scale_x.to_with(1., motion::JELLY);
            rig.body.scale_y.to_with(1., motion::JELLY);
        });
        timeline.cue(STRETCH_AT, |rig| {
            rig.body.scale_x.to_with(STRETCH[0], motion::SLOW);
            rig.body.scale_y.to_with(STRETCH[1], motion::SLOW);
            for eye in &mut rig.eyes {
                eye.scale_y.to_with(STRETCH_EYES, motion::SLOW);
            }
        });
        timeline.cue(SETTLE_AT, |rig| {
            rig.body.scale_x.to_with(1., motion::JELLY);
            rig.body.scale_y.to_with(1., motion::JELLY);
            rig.body.scale_y.kick(-1.5);
            for eye in &mut rig.eyes {
                eye.scale_y.to_with(1., motion::JELLY);
            }
        });
        for (i, at) in EYES_OPEN_AT.into_iter().enumerate() {
            timeline.cue(at, move |rig| {
                if i == 1 {
                    play(Sound::Wake);
                }
                rig.eyes[i].pop_open();
            });
        }
        for at in BLINKS_AT {
            for (i, stagger) in [0., 10.].into_iter().enumerate() {
                timeline.cue(at + stagger, move |rig| {
                    rig.eyes[i].blink.to_with(BLINK_SHUT, motion::BLINK);
                });
                timeline.cue(at + stagger + BLINK_HOLD_MS, move |rig| {
                    rig.eyes[i].blink.to_with(1., motion::BLINK);
                });
            }
        }
        for (at, look) in LOOKS {
            timeline.cue(at, move |rig| rig.look_override = Some(look));
        }
        timeline.cue(GREET_AT, |rig| {
            play(Sound::Hello);
            rig.look_override = None;
            for eye in &mut rig.eyes {
                eye.set_shape(EyeShape::Arch, motion::POP);
            }
            rig.body.scale_x.to_with(GREET_CROUCH[0], motion::GULP);
            rig.body.scale_y.to_with(GREET_CROUCH[1], motion::GULP);
        });
        for (at, bounces) in SYLLABLES {
            timeline.cue(GREET_AT + at, move |rig| {
                for (eye, bounce) in rig.eyes.iter_mut().zip(bounces) {
                    eye.scale_y.kick(bounce);
                    eye.scale_x.kick(-bounce / 2.);
                }
            });
        }
        // It hops on the second.
        timeline.cue(GREET_AT + SYLLABLES[1].0, |rig| {
            let body = &mut rig.body;
            body.scale_x.to_with(1., motion::JELLY);
            body.scale_y.to_with(1., motion::JELLY);
            body.scale_y.kick(2.);
            body.y.to_with(0., motion::BODY);
            body.y.kick(GREET_HOP);
        });
        timeline.cue(GREET_AT + LAST_NOTE_AT, |rig| rig.eye_scale.kick(4.));
        timeline.cue(GREET_AT + GREET_FOR, |rig| {
            for eye in &mut rig.eyes {
                eye.set_shape(EyeShape::Circle, motion::MORPH);
            }
        });
    }
}
