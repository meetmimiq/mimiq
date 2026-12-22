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
