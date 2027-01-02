use super::eye_shapes::{LINK_HALF_WIDTH, stroke};
use super::motion;
use super::rig::Rig;
use super::timeline::Timeline;

const BAR_AFTER: f32 = 260.;
const BAR_STOPS: f32 = 0.41;
const CLOSER: f32 = 0.32;
const GONE: f32 = 0.01;

pub fn link(timeline: &mut Timeline, at: f32, until: f32) {
    timeline.cue(at + BAR_AFTER, |rig| {
        rig.link_bar.to_with(1., motion::POP);
    });
    timeline.cue(until, |rig| rig.link_bar.to_with(0., motion::QUICK));
}

pub fn offsets(rig: &Rig, look: [f32; 2]) -> [[f32; 2]; 2] {
    let closer = CLOSER * rig.link_bar.value() * rig.eye_scale.value();
    [0, 1].map(|i| {
        let side = if i == 0 { 1. } else { -1. };
        [
            look[0] + side * closer * rig.eyes[i].radius.value(),
            look[1],
        ]
    })
}

pub fn bar(rig: &Rig, offsets: [[f32; 2]; 2]) -> Option<Vec<[f32; 2]>> {
    let out = rig.link_bar.value();
    if out < GONE {
        return None;
    }
    let radius = rig.eyes[1].radius.value() * rig.eye_scale.value();
    let [left, right] = [0, 1].map(|i| {
        let eye = &rig.eyes[i];
        [eye.x.value() + offsets[i][0], eye.y.value() + offsets[i][1]]
    });
    let (dx, dy) = (right[0] - left[0], right[1] - left[1]);
    let stops = BAR_STOPS * radius / dx.hypot(dy).max(f32::EPSILON);
    let reach = (1. - 2. * stops).max(0.) * out;
    let middle = [(left[0] + right[0]) / 2., (left[1] + right[1]) / 2.];
    Some(stroke(
        &[-0.5, 0.5].map(|side| [middle[0] + side * dx * reach, middle[1] + side * dy * reach]),
        LINK_HALF_WIDTH * radius * out.min(1.),
    ))
}
