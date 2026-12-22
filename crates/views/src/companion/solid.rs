//! The companion's volume: a block whose corners are spheres, turned towards what it looks at and
//! seen in perspective. It has no shading: its silhouette and its eyes, laid on its front, tell
//! which way it faces. Positions are relative to its centre, z towards us.

use std::f32::consts::TAU;

/// From its middle to its front, and how far it is seen from, in sides of the compact body.
const DEPTH: f32 = 0.39;
const SEEN_FROM: f32 = 4.5;
const SILHOUETTE_POINTS: usize = 96;
/// How much what goes past the edge still faces us, in corner radii: only turning hides it.
const EDGE_FACES: f32 = 0.15;
const GLOW_POINTS: usize = 24;

#[derive(Clone, Copy, Debug)]
pub struct Solid {
    /// The centre of the front bottom right sphere, the others mirroring it.
    core: [f32; 3],
    radius: f32,
    /// Sines and cosines.
    yaw: (f32, f32),
    pitch: (f32, f32),
    /// One over the distance it is seen from: 0 without perspective.
    near: f32,
}

impl Solid {
    /// `turn` is its yaw, to the right, and its pitch, downwards, in radians. `flatness` goes from
    /// 0 to 1, a plain rounded rectangle facing us. `side` is the compact body's.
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
        Self {
            core: [
                (width / 2. - radius).max(0.),
                (height / 2. - radius).max(0.),
                (depth - radius).max(0.) * volume,
            ],
            radius,
            yaw,
            pitch,
            near: volume / (SEEN_FROM * side),
        }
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

    /// How large what is at `z` looks: facing us, the body keeps its size.
    fn scale(&self, z: f32) -> f32 {
        (1. - self.core[2] * self.near) / (1. - z * self.near)
    }

    fn project(&self, [x, y, z]: [f32; 3]) -> [f32; 2] {
        let scale = self.scale(z);
        [x * scale, y * scale]
    }

    /// The body's outline, `inset` inside its edge: its corner spheres tightly wrapped together.
    pub fn silhouette(&self, inset: f32) -> Vec<[f32; 2]> {
        let corners: [_; 8] = std::array::from_fn(|i| {
            let side = |axis: usize| if i >> axis & 1 == 0 { 1. } else { -1. };
            let at = self.turn([0, 1, 2].map(|axis| side(axis) * self.core[axis]));
            let [x, y] = self.project(at);
            (x, y, (self.radius * self.scale(at[2]) - inset).max(0.))
        });
        // In each direction, the sphere that goes the furthest. Reaching a little past its circle,
        // the points' own edges touch it: straight sides fall right on the body's.
        let step = TAU / SILHOUETTE_POINTS as f32;
        let reach = 1. / (step / 2.).cos();
        (0..SILHOUETTE_POINTS)
            .map(|i| {
                let (sin, cos) = ((i as f32 + 0.5) * step).sin_cos();
                let goes = |&(x, y, r): &(f32, f32, f32)| x * cos + y * sin + r;
                let (x, y, r) = corners
                    .iter()
                    .copied()
                    .max_by(|a, b| goes(a).total_cmp(&goes(b)))
                    .unwrap_or_default();
                [x + r * reach * cos, y + r * reach * sin]
            })
            .collect()
    }

    /// How much what is at `at` faces us, `normal` pointing out of it: not at all below 0.
    fn faces_us(&self, at: [f32; 3], normal: [f32; 3]) -> f32 {
        let outwards: f32 = at.iter().zip(normal).map(|(p, n)| p * n).sum();
        normal[2] - self.near * outwards
    }

    /// An outline drawn on the front, laid on its curves and cut where it goes round the back.
    pub fn on_front(&self, outline: impl IntoIterator<Item = [f32; 2]>) -> Vec<[f32; 2]> {
        let points: Vec<_> = outline.into_iter().map(|p| self.lay(p)).collect();
        cut(&points)
    }

    /// `N` points `inset` inside its silhouette, evenly spread when it faces us. As it turns, each
    /// stays the same way from its centre: counted along the silhouette, they would jump.
    pub fn around<const N: usize>(&self, inset: f32) -> [[f32; 2]; N] {
        let ways: [[f32; 2]; N] = std::array::from_fn(|i| {
            let [x, y] = self.along_edge(inset, (i as f32 + 0.5) / N as f32);
            let away = x.hypot(y).max(f32::EPSILON);
            [x / away, y / away]
        });
        let room = room(&self.silhouette(inset), [0., 0.], ways);
        std::array::from_fn(|i| ways[i].map(|way| way * room[i]))
    }

    /// A point of the front `inset` inside its edge, `share` of the way round it from its top left.
    fn along_edge(&self, inset: f32, share: f32) -> [f32; 2] {
        const SIDES: [[f32; 2]; 4] = [[1., 0.], [0., 1.], [-1., 0.], [0., -1.]];
        let [width, height, _] = self.core;
        let radius = (self.radius - inset).max(0.);
        let corner = TAU / 4. * radius;
        let mut left = share.rem_euclid(1.) * (4. * (width + height) + 4. * corner);
        for [dx, dy] in SIDES {
            // The way out, across this side.
            let [nx, ny] = [dy, -dx];
            let along = dx.abs() * width + dy.abs() * height;
            let out = nx.abs() * width + ny.abs() * height;
            if left <= 2. * along {
                let (along, out) = (left - along, out + radius);
                return [dx * along + nx * out, dy * along + ny * out];
            }
            left -= 2. * along;
            if left <= corner {
                let (sin, cos) = (left / radius.max(f32::EPSILON)).sin_cos();
                let (along, out) = (along + radius * sin, out + radius * cos);
                return [dx * along + nx * out, dy * along + ny * out];
            }
            left -= corner;
        }
        [-width, -height - radius]
    }

    /// Where a point of the front is seen, and how much the body faces us there.
    fn lay(&self, [x, y]: [f32; 2]) -> ([f32; 2], f32) {
        let past = |v: f32, core: f32| v.signum() * (v.abs() - core).max(0.);
        let (dx, dy) = (past(x, self.core[0]), past(y, self.core[1]));
        let dz = (self.radius * self.radius - dx * dx - dy * dy)
            .max(0.)
            .sqrt();
        let at = self.turn([x, y, self.core[2] + dz]);
        let normal = self.turn([dx, dy, dz.max(EDGE_FACES * self.radius)]);
        (self.project(at), self.faces_us(at, normal))
    }
}

/// Circles of light one within the other around `at`, `radii` wide, kept inside `edge`, a
/// silhouette around it.
pub fn glow(
    [x, y]: [f32; 2],
    radii: impl Iterator<Item = f32>,
    edge: &[[f32; 2]],
) -> impl Iterator<Item = Vec<[f32; 2]>> {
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

fn ways() -> [[f32; 2]; GLOW_POINTS] {
    std::array::from_fn(|i| {
        let (sin, cos) = (i as f32 / GLOW_POINTS as f32 * TAU).sin_cos();
        [cos, sin]
    })
}

/// How far a convex `edge`, its points going round clockwise, is from a point inside it, each of
/// `ways`.
fn room<const N: usize>(edge: &[[f32; 2]], [x, y]: [f32; 2], ways: [[f32; 2]; N]) -> [f32; N] {
    let cross = |a: [f32; 2], b: [f32; 2]| a[0] * b[1] - a[1] * b[0];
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

/// What is left of an outline where the number that goes with each point is over 0.
fn cut(points: &[([f32; 2], f32)]) -> Vec<[f32; 2]> {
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
        let solid = compact([0., 0.]);
        let round: Vec<_> = (0..=200)
            .map(|i| solid.along_edge(3., i as f32 / 200.))
            .collect();
        let length = 4. * 2. * 11.5 + TAU * 9.5;
        for step in round.windows(2) {
            assert!((apart(step[0], step[1]) - length / 200.).abs() < 0.02);
        }
        assert!(round.iter().all(|[x, y]| x.abs().max(y.abs()) < 21.01));
    }

    #[test]
    fn what_is_around_it_never_jumps_as_it_turns() {
        let around = |turn: f32| compact([turn, -turn / 2.]).around::<16>(3.);
        for (i, at) in around(0.).into_iter().enumerate() {
            let even = compact([0., 0.]).along_edge(3., (i as f32 + 0.5) / 16.);
            assert!(apart(at, even) < 0.05);
        }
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
            let edge = solid.silhouette(1.);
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
            let silhouette = compact([0., 0.]).silhouette(inset);
            for axis in [0, 1] {
                let [from, to] = extent(&silhouette, axis);
                assert!(close(from, inset - 24.) && close(to, 24. - inset));
            }
        }
    }

    #[test]
    fn flat_it_leaves_everything_in_place() {
        let panel = Solid::new([360., 480.], 22., [0.5, -0.4], 1., 48.);
        let [from, to] = extent(&panel.silhouette(0.), 1);
        assert!(close(from, -240.) && close(to, 240.));
        // The last one is past the rounded corner.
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
            let silhouette = solid.silhouette(0.);
            for axis in [0, 1] {
                let [from, to] = extent(&silhouette, axis);
                for p in solid.on_front(EYE) {
                    assert!((from - 0.1..=to + 0.1).contains(&p[axis]), "{turn:?}");
                }
            }
        }
    }
}
