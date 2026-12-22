//! The eye shapes, each sampled once into a contour of the same number of points, clockwise
//! on screen from the top centre, so a weighted average of contours morphs between shapes.
//! Unit space: a circle has radius 1.

use std::f32::consts::{PI, TAU};
use std::sync::LazyLock;

pub const POINTS: usize = 120;

pub type Contour = [[f32; 2]; POINTS];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EyeShape {
    Circle,
    /// Happy ^.
    Arch,
    /// Closed ‿.
    Closed,
    /// Only ever one, when both eyes merge into it.
    Star,
    /// Half closed.
    Sleepy,
    /// `<`, the left eye's when code is copied.
    AngleLeft,
    /// `>`, the right eye's when code is copied.
    AngleRight,
    /// A rounded square, framing a copied image.
    Square,
    Heart,
    /// Carved in a pumpkin.
    Triangle,
    /// A lens of sunglasses.
    Lens,
    /// The left end of a link, open towards the right one.
    LinkLeft,
    LinkRight,
    /// The left lobe of a ∞, which the right eye's completes.
    LoopLeft,
    LoopRight,
    Question,
    Exclamation,
    /// A ×.
    Cross,
}

static CONTOURS: LazyLock<[Contour; EyeShape::ALL.len()]> = LazyLock::new(|| {
    EyeShape::ALL.map(|shape| {
        let size = shape.size();
        resample(
            shape
                .outline()
                .into_iter()
                .map(|[x, y]| [x * size, y * size])
                .collect(),
        )
    })
});

impl EyeShape {
    pub const ALL: [Self; 18] = [
        Self::Circle,
        Self::Arch,
        Self::Closed,
        Self::Star,
        Self::Sleepy,
        Self::AngleLeft,
        Self::AngleRight,
        Self::Square,
        Self::Heart,
        Self::Triangle,
        Self::Lens,
        Self::LinkLeft,
        Self::LinkRight,
        Self::LoopLeft,
        Self::LoopRight,
        Self::Question,
        Self::Exclamation,
        Self::Cross,
    ];

    /// Has a hole or a dot apart: no other shape morphs into it nicely.
    pub fn is_sign(self) -> bool {
        matches!(
            self,
            Self::LoopLeft | Self::LoopRight | Self::Question | Self::Exclamation | Self::Cross
        )
    }

    pub fn contour(self) -> &'static Contour {
        &CONTOURS[self as usize]
    }

    /// Some outlines reach past the unit circle: brought back to an eye's size.
    fn size(self) -> f32 {
        match self {
            Self::Circle
            | Self::Sleepy
            | Self::AngleLeft
            | Self::AngleRight
            | Self::Heart
            | Self::Lens
            | Self::LinkLeft
            | Self::LinkRight
            | Self::LoopLeft
            | Self::LoopRight
            | Self::Question
            | Self::Exclamation
            | Self::Cross => 1.,
            Self::Arch | Self::Star => 0.8,
            Self::Closed => 0.85,
            Self::Square => 0.86,
            Self::Triangle => 0.9,
        }
    }

    fn outline(self) -> Vec<[f32; 2]> {
        match self {
            Self::Circle => ring(480, |t| [t.cos(), t.sin()]),
            Self::Arch => band(-0.28, 1.2, 0.74, 0.5, false),
            Self::Closed => band(0.16, 1.05, 0.74, -0.22, true),
            Self::Star => star(),
            Self::Sleepy => ring(480, |t| [t.cos(), t.sin().max(-0.05) + 0.05]),
            Self::AngleLeft => angle(),
            Self::AngleRight => angle().into_iter().map(|[x, y]| [-x, y]).collect(),
            Self::Square => ring(480, |t| [squircle(t.cos()), squircle(t.sin())]),
            Self::Heart => heart(),
            Self::Triangle => rounded(&TRIANGLE, |_| 0.45),
            Self::Lens => ring(480, lens),
            Self::LinkLeft => half_link().into_iter().map(|[x, y]| [-x, -y]).collect(),
            Self::LinkRight => half_link(),
            Self::LoopLeft => half_loop().into_iter().map(|[x, y]| [-x, -y]).collect(),
            Self::LoopRight => half_loop(),
            Self::Question => question(),
            Self::Exclamation => {
                const LINE: [[f32; 2]; 2] = [[0., -0.82], [0., 0.2]];
                dotted(stroke(&LINE, 0.22), [0., 0.74], 0.22)
            }
            Self::Cross => cross(),
        }
    }
}

const TRIANGLE: [[f32; 2]; 3] = [[0., -1.15], [1.15, 0.8], [-1.15, 0.8]];

fn ring(count: usize, point: impl Fn(f32) -> [f32; 2]) -> Vec<[f32; 2]> {
    (0..count)
        .map(|i| point(i as f32 / count as f32 * TAU))
        .collect()
}

/// A thick arc with round ends, between radii `outer` and `inner`, opening by `open` radians
/// below the horizontal.
fn band(open: f32, outer: f32, inner: f32, shift: f32, flip: bool) -> Vec<[f32; 2]> {
    let mid = (outer + inner) / 2.;
    let half = (outer - inner) / 2.;
    let mut points = Vec::new();
    let mut arc = |cx: f32, cy: f32, r: f32, from: f32, to: f32, count: usize| {
        for i in 0..count {
            let t = from + (to - from) * i as f32 / count as f32;
            points.push([cx + r * t.cos(), cy + r * t.sin()]);
        }
    };
    arc(0., 0., outer, PI - open, TAU + open, 260);
    arc(
        mid * open.cos(),
        mid * open.sin(),
        half,
        open,
        open + PI,
        60,
    );
    arc(0., 0., inner, TAU + open, PI - open, 200);
    let end = PI - open;
    arc(
        mid * end.cos(),
        mid * end.sin(),
        half,
        TAU - open,
        3. * PI - open,
        60,
    );
    points
        .into_iter()
        .map(|[x, y]| [x, (if flip { -y } else { y }) + shift])
        .collect()
}

/// Five plump branches with round tips and soft notches.
fn star() -> Vec<[f32; 2]> {
    let vertices: Vec<[f32; 2]> = (0..10)
        .map(|i| {
            let t = -PI / 2. + i as f32 * PI / 5.;
            let r = if i % 2 == 1 { 0.72 } else { 1.3 };
            [r * t.cos(), r * t.sin() + 0.1]
        })
        .collect();
    rounded(&vertices, |i| if i % 2 == 1 { 0.2 } else { 0.42 })
}

/// A polygon whose corners are rounded off, each `rounding(i)` along its two sides.
fn rounded(vertices: &[[f32; 2]], rounding: impl Fn(usize) -> f32) -> Vec<[f32; 2]> {
    let count = vertices.len();
    let mut points = Vec::new();
    for (i, &corner) in vertices.iter().enumerate() {
        let previous = vertices[(i + count - 1) % count];
        let next = vertices[(i + 1) % count];
        let rounding = rounding(i);
        let toward = |q: [f32; 2]| {
            let (dx, dy) = (q[0] - corner[0], q[1] - corner[1]);
            let length = dx.hypot(dy);
            [
                corner[0] + dx / length * rounding,
                corner[1] + dy / length * rounding,
            ]
        };
        let (a, b) = (toward(previous), toward(next));
        for k in 0..=10 {
            let t = k as f32 / 10.;
            let u = 1. - t;
            points.push([
                u * u * a[0] + 2. * u * t * corner[0] + t * t * b[0],
                u * u * a[1] + 2. * u * t * corner[1] + t * t * b[1],
            ]);
        }
    }
    points
}

/// A thick `<` with a round point and round ends.
fn angle() -> Vec<[f32; 2]> {
    const ARM: [f32; 2] = [0.42, 0.72];
    const HALF_WIDTH: f32 = 0.24;
    let point = [-ARM[0], 0.];
    let ends = [[ARM[0], -ARM[1]], [ARM[0], ARM[1]]];
    let inside = |p: [f32; 2]| {
        ends.iter()
            .any(|&end| distance_to_segment(p, point, end) <= HALF_WIDTH)
    };
    // Star-shaped around its point: each ray leaves it once.
    ring(1440, |t| {
        let direction = [t.cos(), t.sin()];
        let along = |r: f32| [point[0] + r * direction[0], point[1] + r * direction[1]];
        let (mut within, mut past) = (0., 2.);
        for _ in 0..24 {
            let r = (within + past) / 2.;
            if inside(along(r)) {
                within = r;
            } else {
                past = r;
            }
        }
        along(within)
    })
}

fn distance_to_segment(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let t = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / (dx * dx + dy * dy)).clamp(0., 1.);
    (p[0] - a[0] - t * dx).hypot(p[1] - a[1] - t * dy)
}

/// A coordinate of a superellipse's point, from the unit circle's.
fn squircle(v: f32) -> f32 {
    const ROUNDNESS: f32 = 0.4;
    v.signum() * v.abs().powf(ROUNDNESS)
}

/// Straight on top, round below.
fn lens(t: f32) -> [f32; 2] {
    let (sin, cos) = t.sin_cos();
    let y = if sin < 0. {
        0.5 * squircle(sin)
    } else {
        0.66 * sin.powf(0.8)
    };
    [0.98 * cos.signum() * cos.abs().powf(0.6), y]
}

pub const LINK_HALF_WIDTH: f32 = 0.21;

/// A link's right end: half a turn between two short legs. The left one is the same half a turn
/// round.
fn half_link() -> Vec<[f32; 2]> {
    const CENTRE: f32 = -0.2;
    const RADIUS: f32 = 0.67;
    const LEG: f32 = 0.22;
    const STEPS: usize = 60;
    let turn = (0..=STEPS).map(|i| {
        let (sin, cos) = (PI * (i as f32 / STEPS as f32 - 0.5)).sin_cos();
        [CENTRE + RADIUS * cos, RADIUS * sin]
    });
    let line: Vec<_> = std::iter::once([CENTRE - LEG, -RADIUS])
        .chain(turn)
        .chain([[CENTRE - LEG, RADIUS]])
        .collect();
    stroke(&line, LINK_HALF_WIDTH)
}

/// The outline of a line drawn `half_width` thick on each side, with round ends.
pub fn stroke(line: &[[f32; 2]], half_width: f32) -> Vec<[f32; 2]> {
    const END_STEPS: usize = 16;
    let last = line.len() - 1;
    // Square to the line at each point, on its left.
    let left: Vec<[f32; 2]> = (0..=last)
        .map(|i| {
            let (from, to) = (line[i.saturating_sub(1)], line[(i + 1).min(last)]);
            let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
            let length = dx.hypot(dy).max(f32::EPSILON);
            [dy / length * half_width, -dx / length * half_width]
        })
        .collect();
    let side = |i: usize, side: f32| [0, 1].map(|axis| line[i][axis] + side * left[i][axis]);
    // Half a turn round an end, from one side of the line to the other.
    let end = |i: usize, side: f32| {
        let ([x, y], [dx, dy]) = (line[i], left[i].map(|d| d * side));
        (1..END_STEPS).map(move |step| {
            let (sin, cos) = (PI * step as f32 / END_STEPS as f32).sin_cos();
            [x + dx * cos - dy * sin, y + dy * cos + dx * sin]
        })
    };
    (0..=last)
        .map(|i| side(i, 1.))
        .chain(end(last, 1.))
        .chain((0..=last).rev().map(|i| side(i, -1.)))
        .chain(end(0, -1.))
        .collect()
}

/// The right lobe of a ∞, whose middle is at -1. Its hole opens on that side by a slit of no width.
fn half_loop() -> Vec<[f32; 2]> {
    const HALF_WIDTH: f32 = 0.22;
    const REACH: [f32; 2] = [1.78, 2.1];
    const STEPS: usize = 160;
    // A lemniscate, from its middle, over the top and back.
    let line = |t: f32| {
        let (sin, cos) = t.sin_cos();
        let near = cos / (1. + sin * sin);
        [REACH[0] * near, REACH[1] * near * sin]
    };
    let beside = |by: f32| {
        (1..STEPS).map(move |i| {
            let t = PI * (i as f32 / STEPS as f32 - 0.5);
            let ([x, y], from, to) = (line(t), line(t - 0.001), line(t + 0.001));
            let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
            let length = dx.hypot(dy);
            ([x + dy / length * by, y - dx / length * by], t)
        })
    };
    let mut outside: Vec<_> = beside(HALF_WIDTH)
        .filter(|([x, _], _)| *x > 0.)
        .map(|(p, _)| p)
        .collect();
    let mut hole: Vec<_> = beside(-HALF_WIDTH)
        .filter(|([_, y], t)| y * t > 0.)
        .map(|(p, _)| p)
        .collect();
    // Right against the other lobe, and shut.
    for (line, axis) in [(&mut outside, 0), (&mut hole, 1)] {
        let last = line.len() - 1;
        line[0][axis] = 0.;
        line[last][axis] = 0.;
    }
    hole.reverse();
    let middle = [0., 0.];
    let around = POINTS / 2;
    thin(&outside, around)
        .chain([middle])
        .chain(thin(&hole, POINTS - around - 2))
        .chain([middle])
        .map(|[x, y]| [x - 1., y])
        .collect()
}

/// `count` of the points, evenly picked, both ends among them.
fn thin(points: &[[f32; 2]], count: usize) -> impl Iterator<Item = [f32; 2]> {
    (0..count).map(move |i| points[i * (points.len() - 1) / (count - 1)])
}

fn question() -> Vec<[f32; 2]> {
    const CENTRE_Y: f32 = -0.44;
    const RADIUS: f32 = 0.42;
    const FROM: f32 = PI + 0.1;
    const TO: f32 = TAU + 0.9;
    const STEPS: usize = 40;
    const TAIL_STEPS: usize = 12;
    const TAIL_Y: f32 = 0.24;
    let on_hook = |t: f32| [RADIUS * t.cos(), CENTRE_Y + RADIUS * t.sin()];
    let hook = (0..STEPS).map(|i| on_hook(FROM + (TO - FROM) * i as f32 / STEPS as f32));
    // It leaves the hook straight on, and ends straight down.
    let [x, y] = on_hook(TO);
    let bend_y = y + x / TO.tan();
    let tail = (0..=TAIL_STEPS).map(|i| {
        let t = i as f32 / TAIL_STEPS as f32;
        let u = 1. - t;
        [u * u * x, u * u * y + 2. * u * t * bend_y + t * t * TAIL_Y]
    });
    let line: Vec<_> = hook.chain(tail).collect();
    dotted(stroke(&line, 0.2), [0., 0.74], 0.21)
}

/// An outline with a dot under it, joined to it by a line of no width.
fn dotted(mut outline: Vec<[f32; 2]>, [x, y]: [f32; 2], radius: f32) -> Vec<[f32; 2]> {
    const DOT_STEPS: usize = 36;
    let lowest = (0..outline.len())
        .max_by(|&a, &b| outline[a][1].total_cmp(&outline[b][1]))
        .unwrap_or_default();
    outline.rotate_left(lowest);
    outline.push(outline[0]);
    let dot = (0..=DOT_STEPS).map(|i| {
        let (sin, cos) = (TAU * (i as f32 / DOT_STEPS as f32 - 0.25)).sin_cos();
        [x + radius * cos, y + radius * sin]
    });
    thin(&outline, POINTS - DOT_STEPS - 1).chain(dot).collect()
}

fn cross() -> Vec<[f32; 2]> {
    const REACH: f32 = 0.95;
    const HALF_WIDTH: f32 = 0.2;
    let vertices: Vec<_> = (0..4)
        .flat_map(|arm| {
            let (sin, cos) = (PI * (arm as f32 / 2. - 0.25)).sin_cos();
            let at =
                |along: f32, aside: f32| [along * cos - aside * sin, along * sin + aside * cos];
            [
                at(REACH, -HALF_WIDTH),
                at(REACH, HALF_WIDTH),
                at(HALF_WIDTH, HALF_WIDTH),
            ]
        })
        .collect();
    rounded(&vertices, |i| if i % 3 == 2 { 0.04 } else { 0.17 })
}

/// Two round lobes tapering to a round tip, with a soft notch.
fn heart() -> Vec<[f32; 2]> {
    const LOBE: [f32; 2] = [0.48, -0.3];
    const LOBE_RADIUS: f32 = 0.49;
    const TIP_Y: f32 = 0.52;
    const TIP_RADIUS: f32 = 0.32;
    const NOTCH_RADIUS: f32 = 0.05;
    let [x, y] = LOBE;
    // Where the right side's straight edge touches both the lobe and the tip.
    let taper = ((LOBE_RADIUS - TIP_RADIUS) / x.hypot(TIP_Y - y)).acos();
    let edge = (TIP_Y - y).atan2(-x) - taper;
    let notch_y = y - ((LOBE_RADIUS + NOTCH_RADIUS).powi(2) - x * x).sqrt();
    let notch = (notch_y - y).atan2(-x);
    [
        ([0., notch_y], NOTCH_RADIUS, -notch, notch + PI),
        (LOBE, LOBE_RADIUS, notch, edge),
        ([0., TIP_Y], TIP_RADIUS, edge, PI - edge),
        ([-x, y], LOBE_RADIUS, PI - edge, PI - notch),
    ]
    .into_iter()
    .flat_map(|([x, y], radius, from, to)| {
        (0..120).map(move |i| {
            let t = from + (to - from) * i as f32 / 120.;
            [x + radius * t.cos(), y + radius * t.sin()]
        })
    })
    .collect()
}

/// Resamples a closed outline by arc length into `POINTS` points, clockwise on screen (y down),
/// from its top centre.
fn resample(mut points: Vec<[f32; 2]>) -> Contour {
    // Already sampled, to keep its corners.
    if let Ok(contour) = points.as_slice().try_into() {
        return contour;
    }
    let count = points.len();
    let area: f32 = (0..count)
        .map(|i| {
            let (p, q) = (points[i], points[(i + 1) % count]);
            p[0] * q[1] - q[0] * p[1]
        })
        .sum();
    if area < 0. {
        points.reverse();
    }
    let top_centre = |p: &[f32; 2]| p[1] + 2. * p[0].abs();
    let start = points
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| top_centre(a).total_cmp(&top_centre(b)))
        .map_or(0, |(i, _)| i);
    points.rotate_left(start);

    let mut lengths = vec![0.; count + 1];
    for i in 1..=count {
        let (p, q) = (points[i - 1], points[i % count]);
        lengths[i] = lengths[i - 1] + (q[0] - p[0]).hypot(q[1] - p[1]);
    }
    let total = lengths[count];
    let mut contour = [[0.; 2]; POINTS];
    let mut j = 0;
    for (k, slot) in contour.iter_mut().enumerate() {
        let distance = k as f32 / POINTS as f32 * total;
        while lengths[j + 1] < distance {
            j += 1;
        }
        let (p, q) = (points[j], points[(j + 1) % count]);
        let segment = lengths[j + 1] - lengths[j];
        let f = if segment > 0. {
            (distance - lengths[j]) / segment
        } else {
            0.
        };
        *slot = [p[0] + (q[0] - p[0]) * f, p[1] + (q[1] - p[1]) * f];
    }
    contour
}

#[cfg(test)]
mod tests {
    use super::*;

    fn signed_area(contour: &Contour) -> f32 {
        (0..POINTS)
            .map(|i| {
                let (p, q) = (contour[i], contour[(i + 1) % POINTS]);
                p[0] * q[1] - q[0] * p[1]
            })
            .sum()
    }

    #[test]
    fn every_shape_is_clockwise_from_its_centre_line() {
        for shape in EyeShape::ALL {
            let contour = shape.contour();
            assert!(contour.iter().flatten().all(|v| v.is_finite()), "{shape:?}");
            assert!(signed_area(contour) > 0., "{shape:?} is not clockwise");
            // Signs don't morph.
            let on_centre = shape.is_sign() || contour[0][0].abs() < 0.2;
            assert!(on_centre, "{shape:?} starts off centre");
        }
    }

    #[test]
    fn every_shape_fits_an_eye() {
        for shape in EyeShape::ALL {
            let reach = shape.contour().iter().map(|p| p[0].hypot(p[1]));
            assert!(reach.fold(0., f32::max) < 1.1, "{shape:?} reaches too far");
        }
    }

    #[test]
    fn angles_point_outwards() {
        let point = |shape: EyeShape, side: f32| {
            *shape
                .contour()
                .iter()
                .max_by(|a, b| (a[0] * side).total_cmp(&(b[0] * side)))
                .unwrap()
        };
        let [x, y] = point(EyeShape::AngleLeft, -1.);
        assert!(x < -0.6 && y.abs() < 0.05);
        let [x, y] = point(EyeShape::AngleRight, 1.);
        assert!(x > 0.6 && y.abs() < 0.05);
    }

    #[test]
    fn the_loops_meet_in_the_middle() {
        let furthest = |shape: EyeShape, side: f32| {
            let along = shape.contour().iter().map(|p| p[0] * side);
            along.fold(f32::NEG_INFINITY, f32::max)
        };
        assert!((furthest(EyeShape::LoopLeft, 1.) - 1.).abs() < 0.05);
        assert!((furthest(EyeShape::LoopRight, -1.) - 1.).abs() < 0.05);
    }

    #[test]
    fn circle_is_the_unit_circle() {
        for [x, y] in EyeShape::Circle.contour() {
            assert!((x.hypot(*y) - 1.).abs() < 1e-3);
        }
    }
}
