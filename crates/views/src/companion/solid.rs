use std::f32::consts::TAU;

use super::form::{self, Skin};
use super::lerp;

const DEPTH: f32 = 0.39;
const SEEN_FROM: f32 = 4.5;
const OUTLINE_POINTS: usize = 96;
const EDGE_FACES: f32 = 0.15;
const HALVINGS: usize = 10;
const COMPARED: f32 = 1e-3;
const OFF_SKIN: f32 = 4.;
const LEFT_FIRST: f32 = 1e-3;
const GLOW_POINTS: usize = 24;

type At = [f32; 2];

#[derive(Clone, Copy, Debug)]
pub struct Solid {
    skin: Skin,
    front: f32,
    volume: f32,
    yaw: (f32, f32),
    pitch: (f32, f32),
    near: f32,
}

impl Solid {
    pub fn new(
        [width, height]: [f32; 2],
        radius: f32,
        turn: [f32; 2],
        flatness: f32,
        side: f32,
    ) -> Self {
        let volume = 1. - flatness.clamp(0., 1.);
        let depth = DEPTH * side.min(width).min(height);
        let [yaw, pitch] = turn.map(|angle| (angle * volume).sin_cos());
        let [x, y, z] = [width / 2., height / 2., depth].map(|half| (half - radius).max(0.));
        let z = z * volume;
        Self {
            skin: form::straight([-x, x, -y, z, radius], [-x, x, y, z, radius]),
            front: z,
            volume,
            yaw,
            pitch,
            near: volume / (SEEN_FROM * side),
        }
    }

    pub fn shaped(mut self, added: Skin) -> Self {
        for (row, added) in self.skin.iter_mut().zip(added) {
            for (value, added) in row.iter_mut().zip(added) {
                *value += added;
            }
            let [left, right, _, z, radius] = row;
            *z -= added[3] * (1. - self.volume);
            *radius = radius.max(0.);
            // Springs can go past each other.
            if left > right {
                let middle = (*left + *right) / 2.;
                (*left, *right) = (middle, middle);
            }
        }
        self
    }

    fn turn(&self, [x, y, z]: [f32; 3]) -> [f32; 3] {
        let ((sin_yaw, cos_yaw), (sin_pitch, cos_pitch)) = (self.yaw, self.pitch);
        let (x, z) = (x * cos_yaw + z * sin_yaw, z * cos_yaw - x * sin_yaw);
        [
            x,
            y * cos_pitch + z * sin_pitch,
            z * cos_pitch - y * sin_pitch,
        ]
    }

    fn scale(&self, z: f32) -> f32 {
        (1. - self.front * self.near) / (1. - z * self.near)
    }

    fn project(&self, [x, y, z]: [f32; 3]) -> At {
        let scale = self.scale(z);
        [x * scale, y * scale]
    }

    pub fn seen(&self) -> Seen {
        let balls: [_; 12] = std::array::from_fn(|i| {
            let [left, right, y, z, radius] = self.skin[i / 4];
            let x = if i & 1 == 0 { left } else { right };
            let at = self.turn([x, y, if i & 2 == 0 { z } else { -z }]);
            let [x, y] = self.project(at);
            [x, y, radius * self.scale(at[2])]
        });
        let furthest = |[cos, sin]: At| {
            let goes = |&[x, y, r]: &[f32; 3]| x * cos + y * sin + r;
            balls
                .into_iter()
                .max_by(|a, b| goes(a).total_cmp(&goes(b)))
                .unwrap_or_default()
        };
        Seen(directions().map(furthest).collect())
    }

    fn faces_us(&self, at: [f32; 3], normal: [f32; 3]) -> f32 {
        let outwards: f32 = at.iter().zip(normal).map(|(p, n)| p * n).sum();
        normal[2] - self.near * outwards
    }

    pub fn on_front(&self, outline: impl IntoIterator<Item = At>) -> Vec<At> {
        let points: Vec<_> = outline.into_iter().map(|p| self.lay(p)).collect();
        cut(&points)
    }

    pub fn covers(&self, at: At) -> bool {
        let [x, y, _, radius] = ball_under(&self.skin, at);
        (at[0] - x).hypot(at[1] - y) <= radius
    }

    /// Counted along the silhouette, the points would jump as it turns.
    pub fn around<const N: usize>(&self, inset: f32) -> [At; N] {
        let facing = Self {
            yaw: (0., 1.),
            pitch: (0., 1.),
            ..*self
        };
        let ways = evenly::<N>(&facing.seen().silhouette(inset)).map(|[x, y]| {
            let away = x.hypot(y).max(f32::EPSILON);
            [x / away, y / away]
        });
        let room = room(&self.seen().silhouette(inset), [0., 0.], ways);
        std::array::from_fn(|i| ways[i].map(|way| way * room[i]))
    }

    fn lay(&self, at: At) -> (At, f32) {
        let [x, y, z, radius] = ball_under(&self.skin, at);
        let (dx, dy) = (at[0] - x, at[1] - y);
        let dz = (radius * radius - dx * dx - dy * dy).max(0.).sqrt();
        let at = self.turn([at[0], at[1], z + dz]);
        let normal = self.turn([dx, dy, dz.max(EDGE_FACES * radius)]);
        (self.project(at), self.faces_us(at, normal))
    }
}

fn ball_under([top, middle, bottom]: &Skin, at: At) -> [f32; 4] {
    let in_row = |[left, right, y, z, radius]: [f32; 5]| [at[0].max(left).min(right), y, z, radius];
    let alike = |i: usize| top[i] == middle[i] && middle[i] == bottom[i];
    if [0, 1, 3, 4].into_iter().all(alike) {
        let [left, right, _, z, radius] = *top;
        return in_row([left, right, at[1].min(bottom[2]).max(top[2]), z, radius]);
    }
    let ball = |share: f32| {
        let (from, to, share) = if share < 0.5 {
            (top, middle, share * 2.)
        } else {
            (middle, bottom, share * 2. - 1.)
        };
        in_row(std::array::from_fn(|i| lerp(from[i], to[i], share)))
    };
    let (mut from, mut to) = (0., 1.);
    for _ in 0..HALVINGS {
        let half = (from + to) / 2.;
        if forward(ball(half - COMPARED), at) < forward(ball(half + COMPARED), at) {
            from = half;
        } else {
            to = half;
        }
    }
    ball((from + to) / 2.)
}

fn forward([x, y, z, radius]: [f32; 4], at: At) -> f32 {
    let (dx, dy) = (at[0] - x, at[1] - y);
    let (away, reach) = (dx * dx + dy * dy, radius * radius);
    if away < reach {
        z + (reach - away).sqrt()
    } else {
        z - (away.sqrt() - radius) * OFF_SKIN
    }
}

pub struct Seen(Vec<[f32; 3]>);

impl Seen {
    pub fn silhouette(&self, inset: f32) -> Vec<At> {
        // A little past their ball, for the edges between the points to touch it.
        let reach = 1. / (TAU / OUTLINE_POINTS as f32 / 2.).cos();
        let point = |(&[x, y, radius], [cos, sin]): (&[f32; 3], At)| {
            let radius = (radius - inset).max(0.) * reach;
            [x + radius * cos, y + radius * sin]
        };
        self.0.iter().zip(directions()).map(point).collect()
    }
}

fn directions() -> impl Iterator<Item = At> {
    (0..OUTLINE_POINTS).map(|i| {
        let (sin, cos) = ((i as f32 + 0.5) / OUTLINE_POINTS as f32 * TAU).sin_cos();
        [cos, sin]
    })
}

fn evenly<const N: usize>(outline: &[At]) -> [At; N] {
    let high = |at: &At| at[1] + at[0] * LEFT_FIRST;
    let first = (0..outline.len())
        .min_by(|&a, &b| high(&outline[a]).total_cmp(&high(&outline[b])))
        .unwrap_or_default();
    let side = |i: usize| {
        let [from, to] = [i, i + 1].map(|i| outline[(first + i) % outline.len()]);
        (from, to, (to[0] - from[0]).hypot(to[1] - from[1]))
    };
    let length: f32 = (0..outline.len()).map(|i| side(i).2).sum();
    let (mut i, mut gone) = (0, 0.);
    std::array::from_fn(|n| {
        let along = (n as f32 + 0.5) / N as f32 * length;
        while i + 1 < outline.len() && gone + side(i).2 < along {
            gone += side(i).2;
            i += 1;
        }
        let (from, to, long) = side(i);
        let share = (along - gone) / long.max(f32::EPSILON);
        [0, 1].map(|axis| lerp(from[axis], to[axis], share))
    })
}

pub fn glow(
    [x, y]: At,
    radii: impl Iterator<Item = f32>,
    edge: &[At],
) -> impl Iterator<Item = Vec<At>> {
    let room = room(edge, [x, y], ways());
    radii.map(move |radius| {
        room.into_iter()
            .zip(ways())
            .map(|(room, [cos, sin])| {
                let reach = radius.min(room);
                [x + reach * cos, y + reach * sin]
            })
            .collect()
    })
}

fn ways() -> [At; GLOW_POINTS] {
    std::array::from_fn(|i| {
        let (sin, cos) = (i as f32 / GLOW_POINTS as f32 * TAU).sin_cos();
        [cos, sin]
    })
}

fn room<const N: usize>(edge: &[At], [x, y]: At, ways: [At; N]) -> [f32; N] {
    let cross = |a: At, b: At| a[0] * b[1] - a[1] * b[0];
    let corner = |i: usize| {
        let [ex, ey] = edge[i % edge.len()];
        [ex - x, ey - y]
    };
    let mut i = 0;
    ways.map(|way| {
        for _ in 0..edge.len() {
            if cross(corner(i), way) >= 0. && cross(way, corner(i + 1)) >= 0. {
                break;
            }
            i += 1;
        }
        let (from, to) = (corner(i), corner(i + 1));
        let side = [to[0] - from[0], to[1] - from[1]];
        let slant = cross(way, side);
        if slant.abs() < f32::EPSILON {
            from[0].hypot(from[1])
        } else {
            (cross(from, side) / slant).max(0.)
        }
    })
}

fn cut(points: &[(At, f32)]) -> Vec<At> {
    let mut left = Vec::with_capacity(points.len());
    for (i, &(at, inside)) in points.iter().enumerate() {
        let (next, next_inside) = points[(i + 1) % points.len()];
        if inside > 0. {
            left.push(at);
        }
        if (inside > 0.) != (next_inside > 0.) {
            let along = inside / (inside - next_inside);
            left.push([0, 1].map(|axis| at[axis] + (next[axis] - at[axis]) * along));
        }
    }
    left
}

#[cfg(test)]
mod tests {
    use std::f32::consts::PI;

    use super::*;

    const EYE: [[f32; 2]; 4] = [[4., 6.], [14., 6.], [14., 16.], [4., 16.]];

    fn compact(turn: [f32; 2]) -> Solid {
        Solid::new([48., 48.], 12.5, turn, 0., 48.)
    }

    fn apart([ax, ay]: [f32; 2], [bx, by]: [f32; 2]) -> f32 {
        (ax - bx).hypot(ay - by)
    }

    #[test]
    fn its_edge_is_gone_round_evenly() {
        let round = compact([0., 0.]).around::<200>(3.);
        let length = 4. * 2. * 11.5 + TAU * 9.5;
        for step in round.windows(2) {
            assert!((apart(step[0], step[1]) - length / 200.).abs() < 0.02);
        }
        assert!(apart(round[0], [-11.5 + length / 400., -21.]) < 0.4);
        assert!(round.iter().all(|[x, y]| x.abs().max(y.abs()) < 21.01));
    }

    #[test]
    fn what_is_around_it_never_jumps_as_it_turns() {
        let around = |turn: f32| compact([turn, -turn / 2.]).around::<16>(3.);
        for step in -70..70 {
            let turn = step as f32 / 100.;
            for (from, to) in around(turn).into_iter().zip(around(turn + 0.01)) {
                assert!(apart(from, to) < 0.2, "{turn} {from:?} {to:?}");
            }
        }
    }

    #[test]
    fn light_stays_on_the_body() {
        for turn in [[0., 0.], [0.5, 0.3], [-0.4, 0.2]] {
            let solid = compact(turn);
            let edge = solid.seen().silhouette(1.);
            for (i, at) in solid.around::<16>(3.).into_iter().enumerate() {
                let circles: Vec<_> = glow(at, [9., 4.].into_iter(), &edge).collect();
                assert_eq!(circles.len(), 2);
                for [x, y] in circles.into_iter().flatten() {
                    let inside = edge.iter().enumerate().all(|(i, from)| {
                        let to = edge[(i + 1) % edge.len()];
                        let side = [to[0] - from[0], to[1] - from[1]];
                        side[0] * (y - from[1]) - side[1] * (x - from[0]) > -0.01
                    });
                    assert!(inside, "{turn:?} {i} {x} {y}");
                }
            }
        }
    }

    fn extent(points: &[[f32; 2]], axis: usize) -> [f32; 2] {
        let along = || points.iter().map(|p| p[axis]);
        [
            along().fold(f32::INFINITY, f32::min),
            along().fold(f32::NEG_INFINITY, f32::max),
        ]
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    #[test]
    fn facing_us_it_keeps_its_size() {
        for inset in [0., 1., 5.] {
            let silhouette = compact([0., 0.]).seen().silhouette(inset);
            for axis in [0, 1] {
                let [from, to] = extent(&silhouette, axis);
                assert!(close(from, inset - 24.) && close(to, 24. - inset));
            }
        }
    }

    #[test]
    fn flat_it_leaves_everything_in_place() {
        let panel = Solid::new([360., 480.], 22., [0.5, -0.4], 1., 48.);
        let [from, to] = extent(&panel.seen().silhouette(0.), 1);
        assert!(close(from, -240.) && close(to, 240.));
        let outline = [[150., -200.], [170., -225.], [179., -239.]];
        for (seen, drawn) in panel.on_front(outline).iter().zip(outline) {
            assert!(close(seen[0], drawn[0]) && close(seen[1], drawn[1]));
        }
        assert_eq!(panel.on_front(outline).len(), outline.len());
    }

    #[test]
    fn turning_carries_the_eyes_and_narrows_them() {
        let [ahead, right] = [0., 0.6].map(|yaw| extent(&compact([yaw, 0.]).on_front(EYE), 0));
        assert!(right[0] > ahead[0] && right[1] > ahead[1]);
        assert!(right[1] - right[0] < ahead[1] - ahead[0]);
        let [ahead, down] = [0., 0.4].map(|pitch| extent(&compact([0., pitch]).on_front(EYE), 1));
        assert!(down[0] > ahead[0]);
    }

    #[test]
    fn from_behind_the_eyes_are_hidden() {
        assert_eq!(compact([0., 0.]).on_front(EYE).len(), EYE.len());
        assert!(compact([PI, 0.]).on_front(EYE).is_empty());
    }

    #[test]
    fn the_eyes_never_leave_the_body() {
        for i in 0..24 {
            let turn = [i as f32 / 24. * TAU, 0.3];
            let solid = compact(turn);
            let silhouette = solid.seen().silhouette(0.);
            for axis in [0, 1] {
                let [from, to] = extent(&silhouette, axis);
                for p in solid.on_front(EYE) {
                    assert!((from - 0.1..=to + 0.1).contains(&p[axis]), "{turn:?}");
                }
            }
        }
    }
}
