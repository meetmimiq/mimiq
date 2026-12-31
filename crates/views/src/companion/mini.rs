//! The companion in small, to pick what it looks like.

use gpui::{Hsla, Pixels, Point};
use state::{Form, Wear};
use ui::{Colors, Metrics};

use super::figure::Figure;
use super::form::Morph;
use super::link;
use super::outfit::Outfit;
use super::pose::Pose;
use super::rig::{Geometry, Rig};

const GAZE_RANGE: f32 = 260.;
// When it is picked.
const HOP: f32 = -170.;
const HOP_STRETCH: f32 = 3.;

pub struct Mini {
    rig: Rig,
    outfit: Option<Outfit>,
    /// The bottom-right corner of its body.
    anchor: [f32; 2],
}

impl Mini {
    /// It is `side` wide, its middle at `middle`.
    pub fn new(
        form: Form,
        flat: bool,
        wear: Wear,
        [x, y]: [f32; 2],
        side: Pixels,
        metrics: &Metrics,
    ) -> Self {
        let geometry = Geometry::new(&Metrics {
            companion: side,
            ..*metrics
        });
        let mut rig = Rig::compact(geometry, 0);
        rig.form = Morph::new(form);
        rig.flat.jump(f32::from(flat));
        let half = f32::from(side) / 2.;
        Self {
            rig,
            outfit: Outfit::to_wear(wear, None),
            anchor: [x + half, y + half],
        }
    }

    pub fn flatten(&mut self, flat: bool) {
        self.rig.flat.to(f32::from(flat));
    }

    pub fn form(&mut self, form: Form) {
        self.rig.form.to(form);
    }

    pub fn hop(&mut self) {
        self.rig.body.y.kick(HOP);
        self.rig.body.scale_y.kick(HOP_STRETCH);
    }

    pub fn advance(&mut self, cursor: Point<Pixels>, dt: f32) {
        let toward = self.rig.gaze(self.anchor, cursor, GAZE_RANGE);
        self.rig.look_toward(toward, [0., 0.]);
        self.rig.model(self.outfit);
        self.rig.step(dt);
    }

    pub fn figure(&self, halo: Hsla, colors: &Colors) -> Figure {
        let look = [0, 1].map(|axis| self.rig.look[axis].value());
        let pose = Pose::new(&self.rig, self.anchor, 0.);
        Figure::new(
            &self.rig,
            pose,
            link::offsets(&self.rig, look),
            halo,
            colors,
        )
    }
}
