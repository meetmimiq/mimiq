//! When the companion blinks and where it glances while nothing happens. Left alone, it now and then
//! turns round to see what is behind it.

use std::time::{SystemTime, UNIX_EPOCH};

const BLINK_EVERY: (f32, f32) = (2., 4.);
const DOUBLE_BLINK: f32 = 0.22;
const SACCADE_EVERY: (f32, f32) = (1.1, 2.2);
const SACCADE_AHEAD: f32 = 0.35;
const SACCADE_REACH: [f32; 2] = [0.9, 0.6];
/// Rare: it often falls asleep, or something happens, before.
const BEHIND_AFTER: (f32, f32) = (6., 60.);
const BEHIND_FOR: f64 = 1.4;
/// In radians: its eyes are out of sight.
const BEHIND: f32 = 2.6;

pub struct Idle {
    seed: u64,
    blink_at: f64,
    saccade_at: f64,
    saccade: [f32; 2],
    behind_at: f64,
    behind: f32,
}

impl Idle {
    pub fn new() -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.subsec_nanos());
        Self {
            seed: u64::from(nanos) | 1,
            blink_at: f64::from(BLINK_EVERY.0),
            saccade_at: 0.,
            saccade: [0., 0.],
            behind_at: 0.,
            behind: BEHIND,
        }
    }

    /// When a blink is due, schedules the next one and says whether this one is double.
    pub fn blink(&mut self, now: f64) -> Option<bool> {
        if now < self.blink_at {
            return None;
        }
        self.blink_at = now + self.wait(BLINK_EVERY);
        Some(self.random() < DOUBLE_BLINK)
    }

    /// Where to glance, from -1 to 1 on each axis.
    pub fn saccade(&mut self, now: f64) -> [f32; 2] {
        if now > self.saccade_at {
            self.saccade = if self.random() < SACCADE_AHEAD {
                [0., 0.]
            } else {
                [
                    (self.random() * 2. - 1.) * SACCADE_REACH[0],
                    (self.random() * 2. - 1.) * SACCADE_REACH[1],
                ]
            };
            self.saccade_at = now + self.wait(SACCADE_EVERY);
        }
        self.saccade
    }

    /// How far round to turn, in radians: 0 but for the moments, once a while `alone`, when it looks
    /// behind it.
    pub fn look_behind(&mut self, now: f64, alone: bool) -> f32 {
        if !alone || now > self.behind_at + BEHIND_FOR {
            self.behind_at = now + self.wait(BEHIND_AFTER);
            self.behind = if self.random() < 0.5 { -BEHIND } else { BEHIND };
        }
        if now < self.behind_at {
            0.
        } else {
            self.behind
        }
    }

    /// At least so many seconds, and up to so many more.
    fn wait(&mut self, (least, more): (f32, f32)) -> f64 {
        f64::from(least + self.random() * more)
    }

    /// Xorshift, in [0, 1).
    fn random(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        (self.seed >> 40) as f32 / (1u64 << 24) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f64 = 1. / 60.;
    const LEAST: f64 = BEHIND_AFTER.0 as f64;

    /// When it starts looking behind it within `seconds`, alone only from `alone_from`.
    fn looks(seconds: f64, alone_from: f64) -> Vec<f64> {
        let mut idle = Idle::new();
        let mut at = Vec::new();
        let mut before = 0.;
        for i in 0..(seconds / FRAME) as usize {
            let now = i as f64 * FRAME;
            let turn = idle.look_behind(now, now >= alone_from);
            if turn != 0. && before == 0. {
                at.push(now);
            }
            before = turn;
        }
        at
    }

    #[test]
    fn looks_behind_now_and_then() {
        let at = looks(600., 0.);
        assert!(at.len() >= 600 / 70, "{at:?}");
        assert!(at.windows(2).all(|two| two[1] - two[0] >= LEAST));
    }

    #[test]
    fn looks_behind_only_once_left_alone() {
        assert!(looks(100., 100.).is_empty());
        let at = looks(200., 100.);
        assert!(
            at.iter().all(|at| *at >= 100. + LEAST - FRAME * 2.),
            "{at:?}"
        );
    }
}
