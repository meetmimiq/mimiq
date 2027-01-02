use super::eye_shapes::EyeShape;
use super::motion;
use super::rig::Rig;

pub const BLINK_SHUT: f32 = 0.05;
pub const BLINK_HOLD_MS: f32 = 85.;

type Run = Box<dyn FnOnce(&mut Rig, &mut Timeline)>;
type Ready = Box<dyn Fn(&Rig) -> bool>;

struct Cue {
    at: f64,
    deadline: f64,
    ready: Option<Ready>,
    part_of_action: bool,
    run: Run,
}

#[derive(Default)]
pub struct Timeline {
    /// After a day, a frame's time is too small to add to an `f32`: the clock would stop.
    now: f64,
    cues: Vec<Cue>,
}

impl Timeline {
    pub fn now(&self) -> f64 {
        self.now
    }

    pub fn busy(&self) -> bool {
        self.cues.iter().any(|cue| cue.part_of_action)
    }

    pub fn interrupt(&mut self) {
        self.cues.retain(|cue| !cue.part_of_action);
    }

    pub fn cue(&mut self, ms: f32, run: impl FnOnce(&mut Rig) + 'static) {
        self.push(ms, ms, None, true, Box::new(|rig, _| run(rig)));
    }

    pub fn when(
        &mut self,
        max_ms: f32,
        ready: impl Fn(&Rig) -> bool + 'static,
        run: impl FnOnce(&mut Rig, &mut Timeline) + 'static,
    ) {
        self.push(0., max_ms, Some(Box::new(ready)), true, Box::new(run));
    }

    pub fn after(&mut self, ms: f32, run: impl FnOnce(&mut Rig) + 'static) {
        self.push(ms, ms, None, false, Box::new(|rig, _| run(rig)));
    }

    pub fn blink(&mut self, eye: usize, delay: f32) {
        self.after(delay, move |rig| {
            if !rig.eyes[eye].rests_as(EyeShape::Lens) {
                rig.eyes[eye].blink.to_with(BLINK_SHUT, motion::BLINK);
            }
        });
        self.after(delay + BLINK_HOLD_MS, move |rig| {
            rig.eyes[eye].blink.to_with(1., motion::BLINK)
        });
    }

    pub fn advance(&mut self, dt: f32, rig: &mut Rig) {
        self.now += f64::from(dt);
        let now = self.now;
        let mut i = 0;
        while i < self.cues.len() {
            let cue = &self.cues[i];
            let due = now >= cue.at
                && (now >= cue.deadline || cue.ready.as_ref().is_none_or(|ready| ready(rig)));
            if due {
                (self.cues.remove(i).run)(rig, self);
            } else {
                i += 1;
            }
        }
    }

    fn push(
        &mut self,
        ms: f32,
        deadline_ms: f32,
        ready: Option<Ready>,
        part_of_action: bool,
        run: Run,
    ) {
        self.cues.push(Cue {
            at: self.now + f64::from(ms) / 1000.,
            deadline: self.now + f64::from(deadline_ms) / 1000.,
            ready,
            part_of_action,
            run,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::companion::rig::Geometry;

    fn rig() -> Rig {
        Rig::compact(Geometry::new(&ui::Theme::dark().metrics), 0)
    }

    #[test]
    fn interrupting_keeps_ambient_steps() {
        let (mut timeline, mut rig) = (Timeline::default(), rig());
        timeline.cue(10., |rig| rig.eye_scale.jump(2.));
        timeline.after(10., |rig| rig.look_override = Some([1., 0.]));
        timeline.interrupt();
        assert!(!timeline.busy());
        timeline.advance(0.02, &mut rig);
        assert_eq!(rig.eye_scale.value(), 1.);
        assert_eq!(rig.look_override, Some([1., 0.]));
    }

    #[test]
    fn waits_for_its_condition_until_its_deadline() {
        let (mut timeline, mut rig) = (Timeline::default(), rig());
        timeline.when(100., |_| false, |rig, _| rig.eye_scale.jump(2.));
        timeline.advance(0.05, &mut rig);
        assert_eq!(rig.eye_scale.value(), 1.);
        timeline.advance(0.06, &mut rig);
        assert_eq!(rig.eye_scale.value(), 2.);
    }

    #[test]
    fn keeps_time_after_weeks() {
        const FRAME: f32 = 1. / 480.;
        let mut rig = rig();
        let mut timeline = Timeline {
            now: 30. * 24. * 3600.,
            ..Default::default()
        };
        timeline.cue(245., |rig| rig.eye_scale.jump(2.));
        let mut frames = 0;
        while timeline.busy() && frames < 480 {
            timeline.advance(FRAME, &mut rig);
            frames += 1;
        }
        let late = frames as f32 * FRAME - 0.245;
        assert!((0. ..FRAME * 1.5).contains(&late), "{late}");
        assert_eq!(rig.eye_scale.value(), 2.);
    }
}
