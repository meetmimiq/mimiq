//! The companion's pose for one frame: its volume plus a transform (offset, rotation, squash and
//! stretch around its bottom centre) that the eyes share, turned into paths.

use std::f32::consts::TAU;

use gpui::{Bounds, Hsla, Path, PathBuilder, Pixels, Point, point, px, size};

use super::christmas::Lamp;
use super::rig::{DESIGN, Rig};
use super::shape::Shape;
use super::solid::{self, Solid};

const MIN_SIZE: f32 = 6.;
const MIN_RADIUS: f32 = 2.;
// Breathing, a slow stretch of the compact body that fades out as it opens, deeper asleep.
const BREATH_DEPTH: f32 = 0.014;
const SLEEP_BREATH_DEPTH: f32 = 0.035;
/// How far into the panel the body is flat, facing us and without its halo, as it always is in 2D:
/// before the content comes.
const FLAT_BY: f32 = 0.7;
// The halo inside the body's edge, painted as bodies one within the other.
const HALO_WIDTH: f32 = 30. / DESIGN;
/// At least: one a pixel when it is drawn large.
const HALO_STEPS: usize = 14;
/// A lamp's light is painted the same way: a circle every so many pixels at most, and only as many
/// as its strength needs to look smooth.
const GLOW_STEP: f32 = 1.5;
const GLOW_STEPS: f32 = 60.;
const LAMP_POINTS: usize = 24;
/// Too little light to be seen.
const DARK: f32 = 0.01;

#[derive(Clone, Copy, Debug)]
pub struct Pose {
    /// The body's bottom-right corner before the transform, window-local.
    anchor: [f32; 2],
    width: f32,
    height: f32,
    radius: f32,
    solid: Solid,
    halo_width: f32,
    /// From 0 to 1.
    halo: f32,
    offset: [f32; 2],
    scale: [f32; 2],
    sin_cos: (f32, f32),
}

impl Pose {
    /// `breath` is the breathing phase, from -1 to 1.
    pub fn new(rig: &Rig, anchor: [f32; 2], breath: f32) -> Self {
        let body = &rig.body;
        let width = body.width.value().max(MIN_SIZE);
        let height = body.height.value().max(MIN_SIZE);
        let radius = body
            .radius
            .value()
            .min(width / 2.)
            .min(height / 2.)
            .max(MIN_RADIUS);
        let side = rig.geometry.companion;
        let panelness = rig.panelness();
        let flatness = (panelness / FLAT_BY).max(rig.flat.value()).clamp(0., 1.);
        let sleep = rig.sleep.value();
        let depth = (BREATH_DEPTH + (SLEEP_BREATH_DEPTH - BREATH_DEPTH) * sleep) * (1. - panelness);
        Self {
            anchor,
            width,
            height,
            radius,
            solid: Solid::new(
                [width, height],
                radius,
                [rig.turn[0].value() + rig.spin.value(), rig.turn[1].value()],
                flatness,
                side,
            ),
            halo_width: (HALO_WIDTH * side).min(radius),
            halo: 1. - flatness,
            offset: [body.x.value(), body.y.value()],
            scale: [
                body.scale_x.value() * (1. - depth * 0.5 * breath),
                body.scale_y.value() * (1. + depth * breath),
            ],
            sin_cos: body.rotation.value().to_radians().sin_cos(),
        }
    }

    fn origin(&self) -> [f32; 2] {
        [self.anchor[0] - self.width / 2., self.anchor[1]]
    }

    fn apply(&self, [x, y]: [f32; 2]) -> Point<Pixels> {
        let [ox, oy] = self.origin();
        let (dx, dy) = ((x - ox) * self.scale[0], (y - oy) * self.scale[1]);
        let (sin, cos) = self.sin_cos;
        point(
            px(ox + self.offset[0] + dx * cos - dy * sin),
            px(oy + self.offset[1] + dx * sin + dy * cos),
        )
    }

    /// The transformed body without its rotation, for hit testing and the panel's content.
    pub fn shape(&self) -> Shape {
        let [ox, oy] = self.origin();
        let left = ox + self.offset[0] - self.width / 2. * self.scale[0];
        let top = oy + self.offset[1] - self.height * self.scale[1];
        Shape {
            bounds: Bounds::new(
                point(px(left), px(top)),
                size(
                    px(self.width * self.scale[0]),
                    px(self.height * self.scale[1]),
                ),
            ),
            radius: px(self.radius * self.scale[0].min(self.scale[1])),
        }
    }

    /// The transformed path of an outline given relative to the body's centre, if any is left.
    fn path(&self, outline: Vec<[f32; 2]>) -> Option<Path> {
        if outline.len() < 3 {
            return None;
        }
        let [ox, oy] = self.origin();
        let points: Vec<_> = outline
            .into_iter()
            .map(|[x, y]| self.apply([ox + x, oy - self.height / 2. + y]))
            .collect();
        polygon(&points)
    }

    fn centred(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        [x + self.width / 2., y + self.height / 2.]
    }

    /// The body's outline, `inset` inside its edge.
    pub fn body(&self, inset: f32) -> Option<Path> {
        self.path(self.solid.silhouette(inset))
    }

    /// What fills the body, `inset` inside its edge, from the back to the front, and how strong
    /// the halo is on each.
    pub fn fills(&self, inset: f32) -> Vec<(Path, f32)> {
        let steps = HALO_STEPS.max(self.halo_width.ceil() as usize);
        let shown = if self.halo > 0. { steps } else { 0 };
        (0..=shown)
            .filter_map(|step| {
                let inwards = step as f32 / steps as f32;
                let path = self.body(inset + (self.halo_width - inset).max(0.) * inwards)?;
                Some((path, self.halo * (1. - inwards).powi(2)))
            })
            .collect()
    }

    /// `N` points around the body, as `Solid::around`, relative to its bottom-right corner.
    pub fn around<const N: usize>(&self, inset: f32) -> [[f32; 2]; N] {
        self.solid
            .around(inset)
            .map(|[x, y]| [x - self.width / 2., y - self.height / 2.])
    }

    /// What the light of `lamps` adds to the body, `inset` inside its edge: each path, its color
    /// and how much of it.
    pub fn glows(&self, lamps: &[Lamp], inset: f32) -> Vec<(Path, Hsla)> {
        let edge = self.solid.silhouette(inset);
        lamps
            .iter()
            .filter(|lamp| lamp.strength > DARK)
            .flat_map(|lamp| {
                let strength = lamp.strength;
                let steps = (strength * GLOW_STEPS).min(lamp.reach / GLOW_STEP);
                let steps = steps.ceil().max(4.) as usize;
                let share = move |step: usize| step as f32 / steps as f32;
                let radii = (0..steps).map(move |step| lamp.reach * (1. - share(step)));
                // Seen through one another, they add up to this.
                let shown = move |step: usize| strength * share(step);
                solid::glow(self.centred(lamp.at), radii, &edge)
                    .enumerate()
                    .filter_map(move |(step, outline)| {
                        let adds = 1. - (1. - shown(step + 1)) / (1. - shown(step)).max(DARK);
                        Some((self.path(outline)?, lamp.color.opacity(adds)))
                    })
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    pub fn lamp(&self, lamp: &Lamp) -> Option<Path> {
        let [x, y] = self.centred(lamp.at);
        let outline = (0..LAMP_POINTS).map(|i| {
            let (sin, cos) = (i as f32 / LAMP_POINTS as f32 * TAU).sin_cos();
            [x + lamp.radius * cos, y + lamp.radius * sin]
        });
        self.path(outline.collect())
    }

    /// The outline of something on the front of the body, as its eyes, given relative to the
    /// body's bottom-right corner. There is none once it faces away.
    pub fn on_front(&self, contour: &[[f32; 2]]) -> Option<Path> {
        self.path(
            self.solid
                .on_front(contour.iter().map(|&p| self.centred(p))),
        )
    }
}

pub fn polygon(points: &[Point<Pixels>]) -> Option<Path> {
    let mut builder = PathBuilder::fill();
    builder.add_polygon(points, true);
    builder.build().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::companion::rig::Geometry;

    #[test]
    fn compact_body_hugs_the_anchor() {
        let metrics = ui::Theme::dark().metrics;
        let rig = Rig::compact(Geometry::new(&metrics), 0);
        let shape = Pose::new(&rig, [328., 440.], 0.).shape();
        assert_eq!(shape.bounds.bottom_right(), point(px(328.), px(440.)));
        assert_eq!(
            shape.bounds.size,
            size(metrics.companion, metrics.companion)
        );
    }

    #[test]
    fn in_2d_it_neither_turns_nor_lights_up() {
        let mut rig = Rig::compact(Geometry::new(&ui::Theme::dark().metrics), 0);
        let facing = Pose::new(&rig, [328., 440.], 0.);
        rig.turn[0].jump(0.5);
        let turned = Pose::new(&rig, [328., 440.], 0.);
        rig.flat.jump(1.);
        let flat = Pose::new(&rig, [328., 440.], 0.);
        assert_eq!(
            [turned, flat].map(|pose| pose.fills(1.).len()),
            [HALO_STEPS + 1, 1]
        );
        let far = |a: Pose, b: Pose| {
            let (a, b) = (a.solid.silhouette(0.), b.solid.silhouette(0.));
            a.iter()
                .zip(&b)
                .any(|(a, b)| (a[0] - b[0]).hypot(a[1] - b[1]) > 0.01)
        };
        assert!(far(facing, turned) && !far(facing, flat));
    }

    #[test]
    fn squash_keeps_the_bottom_centre() {
        let metrics = ui::Theme::dark().metrics;
        let mut rig = Rig::compact(Geometry::new(&metrics), 0);
        rig.body.scale_x.jump(1.2);
        rig.body.scale_y.jump(0.5);
        let bounds = Pose::new(&rig, [328., 440.], 0.).shape().bounds;
        assert_eq!(bounds.bottom(), px(440.));
        assert_eq!(bounds.center().x, px(328.) - metrics.companion / 2.);
    }
}
