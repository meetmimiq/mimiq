//! The shapes it can take when it is closed. Each one is a skin stretched around balls, as its
//! block is: from a shape to another, and to the panel, the balls only move and grow.

use state::Form;
use ui::Spring;

use super::motion;
use super::rig::DESIGN;

/// Two balls and all there is between them, side by side: `[left, right, y, z, radius]`, from the
/// middle of the body. They have mirrors at the back.
pub type Row = [f32; 5];
/// Around a top row, a middle one and a bottom one.
pub type Skin = [Row; 3];

// In the 200-unit design.
const BLOCK: Skin = straight([-48., 48., -48., 26., 52.], [-48., 48., 48., 26., 52.]);
const JELLY: Skin = straight([-17., 17., -23., 6., 75.], [-60., 60., 64., 36., 36.]);
const ONIGIRI: Skin = straight([0., 0., -42., 26., 48.], [-54., 54., 52., 26., 48.]);
const GEM: Skin = [
    [0., 0., -62., 24., 36.],
    [-59., 59., 4., 24., 38.],
    [0., 0., 64., 24., 36.],
];

/// Going straight from a top row to a bottom one: the middle one is halfway.
pub const fn straight(top: Row, bottom: Row) -> Skin {
    let mut middle = top;
    let mut i = 0;
    while i < middle.len() {
        middle[i] = (top[i] + bottom[i]) / 2.;
        i += 1;
    }
    [top, middle, bottom]
}

fn skin(form: Form) -> Skin {
    match form {
        Form::Block => BLOCK,
        Form::Jelly => JELLY,
        Form::Onigiri => ONIGIRI,
        Form::Gem => GEM,
    }
}

/// How large the eyes are for there to be room for them, and how much lower they are.
fn eyes(form: Form) -> [f32; 2] {
    match form {
        Form::Block => [1., 0.],
        Form::Jelly => [0.97, -6.],
        Form::Onigiri => [0.91, 2.],
        Form::Gem => [0.92, -36.],
    }
}

/// The body going from a shape to another.
pub struct Morph {
    form: Form,
    skin: [[Spring; 5]; 3],
    eyes: [Spring; 2],
}

impl Morph {
    pub fn new(form: Form) -> Self {
        let spring = |value| Spring::new(value, motion::FORM);
        Self {
            form,
            skin: skin(form).map(|row| row.map(spring)),
            eyes: eyes(form).map(spring),
        }
    }

    /// The shape it has, or is taking.
    pub fn form(&self) -> Form {
        self.form
    }

    pub fn to(&mut self, form: Form) {
        self.form = form;
        let values = skin(form).into_iter().flatten();
        for (spring, value) in self.skin.iter_mut().flatten().zip(values) {
            spring.to(value);
        }
        for (spring, value) in self.eyes.iter_mut().zip(eyes(form)) {
            spring.to(value);
        }
    }

    /// What sets it apart from a block, a compact body being `side` wide.
    pub fn added(&self, side: f32) -> Skin {
        [0, 1, 2].map(|row| {
            std::array::from_fn(|i| (self.skin[row][i].value() - BLOCK[row][i]) * side / DESIGN)
        })
    }

    /// How large the eyes are and how much lower, a compact body being `side` wide.
    pub fn eyes(&self, side: f32) -> [f32; 2] {
        let [size, lower] = &self.eyes;
        [size.value(), lower.value() * side / DESIGN]
    }

    pub fn springs(&mut self) -> impl Iterator<Item = &mut Spring> {
        self.skin.iter_mut().flatten().chain(&mut self.eyes)
    }
}

#[cfg(test)]
mod tests {
    use gpui::{point, px};

    use super::super::eye_shapes::EyeShape;
    use super::super::pose::Pose;
    use super::super::rig::{Geometry, Rig};
    use super::super::solid::{Solid, glow};
    use super::*;

    const SIDE: f32 = 48.;
    const TURNS: [[f32; 2]; 5] = [
        [0., 0.],
        [0.55, 0.4],
        [-0.55, 0.4],
        [0.5, -0.4],
        [-0.3, -0.4],
    ];

    fn solid(morph: &Morph, turn: [f32; 2]) -> Solid {
        Solid::new([SIDE, SIDE], 0.26 * SIDE, turn, 0., SIDE).shaped(morph.added(SIDE))
    }

    /// How far inside an outline a point is, below 0 when it is out of it.
    fn inside(outline: &[[f32; 2]], [x, y]: [f32; 2]) -> f32 {
        let (mut within, mut away) = (false, f32::INFINITY);
        for (i, a) in outline.iter().enumerate() {
            let b = outline[(i + 1) % outline.len()];
            if (a[1] > y) != (b[1] > y) && x < a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) {
                within = !within;
            }
            let side = [b[0] - a[0], b[1] - a[1]];
            let long = (side[0] * side[0] + side[1] * side[1]).max(f32::EPSILON);
            let along = ((x - a[0]) * side[0] + (y - a[1]) * side[1]) / long;
            let along = along.clamp(0., 1.);
            away = away.min((x - a[0] - side[0] * along).hypot(y - a[1] - side[1] * along));
        }
        if within { away } else { -away }
    }

    #[test]
    fn every_shape_stands_on_the_ground_and_fits_in_the_block() {
        for form in Form::ALL {
            let outline = solid(&Morph::new(form), [0., 0.]).seen().silhouette(0.);
            let lowest = outline.iter().fold(f32::MIN, |low, at| low.max(at[1]));
            assert!((lowest - SIDE / 2.).abs() < 0.5, "{form:?} {lowest}");
            for at in outline.iter().flatten() {
                assert!(at.abs() < SIDE / 2. + 0.5, "{form:?} {at}");
            }
        }
    }

    #[test]
    fn its_eyes_stay_on_every_shape() {
        for form in Form::ALL {
            let mut rig = Rig::compact(Geometry::new(&ui::Theme::dark().metrics), 0);
            rig.form = Morph::new(form);
            for shape in EyeShape::ALL {
                for i in [0, 1] {
                    rig.eyes[i].jump_shape(shape);
                    let pose = Pose::new(&rig, [0., 0.], 0.);
                    for [x, y] in rig.eyes[i].contour([0., 0.], 1.) {
                        let [x, y] = pose.eyes_at([x, y]);
                        let at = point(px(x - SIDE / 2.), px(y - SIDE / 2.));
                        assert!(pose.contains(at), "{form:?} {shape:?} {x} {y}");
                    }
                }
            }
        }
    }

    #[test]
    fn its_star_stays_on_every_shape() {
        for form in Form::ALL {
            let mut rig = Rig::compact(Geometry::new(&ui::Theme::dark().metrics), 0);
            rig.form = Morph::new(form);
            let star = &mut rig.eyes[0];
            star.x.jump(-SIDE / 2.);
            star.y.jump(-SIDE / 2. + 1.);
            star.jump_shape(EyeShape::Star);
            let pose = Pose::new(&rig, [0., 0.], 0.);
            for at in rig.eyes[0].contour([0., 0.], 1.15) {
                let [x, y] = pose.eyes_at(at);
                let at = point(px(x - SIDE / 2.), px(y - SIDE / 2.));
                assert!(pose.contains(at), "{form:?} {x} {y}");
            }
        }
    }

    #[test]
    fn clicks_go_through_around_an_onigiri() {
        let [block, onigiri] =
            [Form::Block, Form::Onigiri].map(|form| solid(&Morph::new(form), [0., 0.]));
        for at in [[18., -16.], [-18., -16.]] {
            assert!(block.covers(at) && !onigiri.covers(at));
        }
        assert!(onigiri.covers([0., -16.]) && onigiri.covers([18., 14.]));
    }

    #[test]
    fn clicks_go_through_all_around_a_gem() {
        let gem = solid(&Morph::new(Form::Gem), [0., 0.]);
        for at in [[16., -16.], [-16., -16.], [16., 16.], [-16., 16.]] {
            assert!(!gem.covers(at), "{at:?}");
        }
        for at in [[0., -22.], [0., 22.], [22., 1.], [-22., 1.], [0., 0.]] {
            assert!(gem.covers(at), "{at:?}");
        }
    }

    #[test]
    fn nothing_jumps_from_a_shape_to_another() {
        for from in Form::ALL {
            for to in Form::ALL {
                let mut morph = Morph::new(from);
                morph.to(to);
                for frame in 0..90 {
                    let solid = solid(&morph, TURNS[frame / 20]);
                    for inset in [0., 1., 0.15 * SIDE] {
                        let outline = solid.seen().silhouette(inset);
                        let middle = [0., 0.2 * SIDE];
                        assert!(inside(&outline, middle) > 1., "{from:?} {to:?}");
                        // Gone round once, without a gap.
                        for (i, a) in outline.iter().enumerate() {
                            let b = outline[(i + 1) % outline.len()];
                            assert!((a[0] - b[0]).hypot(a[1] - b[1]) < SIDE, "{from:?} {to:?}");
                        }
                    }
                    morph.springs().for_each(|spring| {
                        spring.step(1. / 60.);
                    });
                }
            }
        }
    }

    #[test]
    fn lights_follow_the_edge_of_every_shape() {
        for form in Form::ALL {
            let morph = Morph::new(form);
            let around = |turn: f32| solid(&morph, [turn, -turn / 2.]).around::<16>(3.);
            for step in -55..55 {
                let turn = step as f32 / 100.;
                let outline = solid(&morph, [turn, -turn / 2.]).seen().silhouette(0.);
                for (at, next) in around(turn).into_iter().zip(around(turn + 0.01)) {
                    assert!((at[0] - next[0]).hypot(at[1] - next[1]) < 0.3, "{form:?}");
                    assert!(
                        (2.0..4.5).contains(&inside(&outline, at)),
                        "{form:?} {at:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn light_never_leaves_a_shape() {
        for form in Form::ALL {
            for turn in TURNS {
                let solid = solid(&Morph::new(form), turn);
                let outline = solid.seen().silhouette(1.);
                for at in solid.around::<16>(3.) {
                    for circle in glow(at, [9., 4.].into_iter(), &outline) {
                        for at in circle {
                            assert!(inside(&outline, at) > -0.05, "{form:?} {turn:?} {at:?}");
                        }
                    }
                }
            }
        }
    }
}
