//! What a frame of the companion is painted from: its body, then its eyes and what they wear.

use gpui::{Hsla, Path, Window, linear_color_stop, linear_gradient};
use ui::Colors;

use super::christmas::Lamp;
use super::eye::Eye;
use super::eye_shapes::Contour;
use super::outfit::{Part, Stuff};
use super::pose::Pose;
use super::rig::DESIGN;
use super::rig::Rig;
use super::{goo, link, panel};

/// The border's light comes from the top left.
const BORDER_ANGLE: f32 = 135.;
/// How much of its eyes and of its border is still seen without any light.
const SEEN_IN_SHADE: f32 = 0.4;

pub struct Figure {
    pose: Pose,
    body: Hsla,
    border: [Hsla; 2],
    /// Lights the body up towards its edge.
    halo: Hsla,
    eyes: [Contour; 2],
    eyes_color: Hsla,
    /// The bar joining the eyes into a link.
    link_bar: Option<Vec<[f32; 2]>>,
    /// What makes sunglasses of the eyes, and how much of it shows.
    over: Vec<Part>,
    shades: f32,
    /// The fairy lights, under the eyes.
    lights: Vec<Lamp>,
    /// Close to each other, the eyes flow into one.
    flowing: bool,
}

impl Figure {
    /// `offsets` are how far each eye is drawn from its place.
    pub fn new(rig: &Rig, pose: Pose, offsets: [[f32; 2]; 2], halo: Hsla, colors: &Colors) -> Self {
        let scale = rig.eye_scale.value();
        let [body, eyes_color] = rig.tint.colors(
            [colors.body, rig.wardrobe.eyes(colors.eye)],
            rig.panelness(),
        );
        let christmas = &rig.wardrobe.christmas;
        let unit = rig.geometry.companion / DESIGN;
        let sleep = rig.sleep.value().clamp(0., 1.);
        let left = &rig.eyes[0];
        let radius = left.radius.value() * scale;
        let lens = [
            radius * left.scale_x.value(),
            radius * left.scale_y.value() * left.blink.value(),
        ];
        let centres = [0, 1].map(|i| {
            let eye = &rig.eyes[i];
            [eye.x.value() + offsets[i][0], eye.y.value() + offsets[i][1]]
        });
        Self {
            lights: christmas.lights(&pose, body, unit, sleep),
            pose,
            body,
            border: [colors.body_border_from, colors.body_border_to],
            halo,
            eyes: [0, 1].map(|i| rig.eyes[i].contour(offsets[i], scale)),
            eyes_color,
            link_bar: link::bar(rig, offsets),
            over: rig.wardrobe.over(centres, lens),
            shades: rig.wardrobe.shades_shown(),
            flowing: !rig.eyes.iter().any(Eye::is_sign),
        }
    }

    /// `lit` is how much of the light around it reaches it, from 0 to 1.
    pub fn in_light(mut self, lit: f32) -> Self {
        let seen = SEEN_IN_SHADE + (1. - SEEN_IN_SHADE) * lit;
        self.halo = self.halo.opacity(lit);
        self.border = self.border.map(|color| color.opacity(seen));
        self.eyes_color = self.body.blend(self.eyes_color.opacity(seen));
        self
    }

    pub fn moved(mut self, by: [f32; 2]) -> Self {
        self.pose = self.pose.moved(by);
        self
    }

    pub fn paint_body(&self, window: &mut Window) {
        if let Some(outline) = self.pose.body() {
            let [from, to] = self.border;
            let border = linear_gradient(
                BORDER_ANGLE,
                linear_color_stop(from, 0.),
                linear_color_stop(to, 1.),
            );
            window.paint_path(outline, border);
        }
        for (fill, halo) in self.pose.fills(panel::BORDER) {
            window.paint_path(fill, self.body.blend(self.halo.opacity(halo)));
        }
        for (light, color) in self.pose.glows(&self.lights, panel::BORDER) {
            window.paint_path(light, color);
        }
        for lamp in &self.lights {
            if let Some(path) = self.pose.lamp(lamp) {
                window.paint_path(path, lamp.color);
            }
        }
    }

    pub fn paint_eyes(&self, window: &mut Window) {
        let [left, right] = &self.eyes;
        let merged = self.flowing.then(|| goo::merge(left, right)).flatten();
        let outlines: Vec<&[[f32; 2]]> = match &merged {
            Some(outlines) => outlines.iter().map(Vec::as_slice).collect(),
            None => vec![left, right],
        };
        let paint = |outline: &[[f32; 2]], color: Hsla, window: &mut Window| {
            let path: Option<Path> = self.pose.on_front(outline);
            if let Some(path) = path {
                window.paint_path(path, color);
            }
        };
        for outline in outlines.into_iter().chain(self.link_bar.as_deref()) {
            paint(outline, self.eyes_color, window);
        }
        for Part { outline, stuff } in &self.over {
            let color = match stuff {
                Stuff::Eyes => self.eyes_color,
                Stuff::Body => self.body,
            };
            paint(outline, color.opacity(self.shades), window);
        }
    }
}
