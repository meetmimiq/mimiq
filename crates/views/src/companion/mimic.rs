use gpui::{Hsla, Rgba, SpringConfig, rgb, rgba};
use state::{Clip, Kind, are_image_files};
use ui::Spring;

use super::eye_shapes::EyeShape;
use super::motion;

const LIGHT_TEXT: f32 = 200.;
const HEAVY_TEXT: f32 = 20_000.;
const HEAVY_FILES: f32 = 10.;
const LIGHT_IMAGE: f32 = 100_000.;
const HEAVY_IMAGE: f32 = 4096. * 4096.;
const COLOR_FOR: f32 = 2400.;
const EQUAL_CONTRAST: f32 = 0.179;

pub const RED: u32 = 0xff4d6d;
pub const PINK: u32 = 0xff7eb6;
pub const ORANGE: u32 = 0xff9f43;
pub const YELLOW: u32 = 0xffd43b;
pub const LIME: u32 = 0xc0eb75;
pub const GREEN: u32 = 0x51cf66;
pub const BLUE: u32 = 0x4dabf7;
pub const LIGHT_BLUE: u32 = 0x99e9f2;
pub const CYAN: u32 = 0x3bc9db;
pub const PURPLE: u32 = 0xb197fc;
const BROWN: u32 = 0xb07d62;
const GREY: u32 = 0xadb5bd;

const HEARTS: [(char, Option<u32>); 27] = [
    ('❤', Some(RED)),
    ('♥', Some(RED)),
    ('❣', Some(RED)),
    ('😍', Some(RED)),
    ('🥰', Some(RED)),
    ('😻', Some(RED)),
    ('💓', Some(PINK)),
    ('💕', Some(PINK)),
    ('💖', Some(PINK)),
    ('💗', Some(PINK)),
    ('💘', Some(PINK)),
    ('💝', Some(PINK)),
    ('💞', Some(PINK)),
    ('💟', Some(PINK)),
    ('🩷', Some(PINK)),
    ('🧡', Some(ORANGE)),
    ('💛', Some(YELLOW)),
    ('💚', Some(GREEN)),
    ('💙', Some(BLUE)),
    ('🩵', Some(LIGHT_BLUE)),
    ('💜', Some(PURPLE)),
    ('🤎', Some(BROWN)),
    ('🩶', Some(GREY)),
    ('♡', None),
    ('🖤', None),
    ('🤍', None),
    ('🫶', None),
];
/// Joins the parts of some emoji, or asks for their colored form.
const EMOJI_GLUE: [char; 2] = ['\u{200d}', '\u{fe0f}'];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mimic {
    Smile,
    Color(Hsla),
    Code,
    Image,
    Link,
    Heart(Option<Hsla>),
}

impl Mimic {
    pub fn of(kind: Kind, content: &str) -> Self {
        match kind {
            Kind::Color => {
                Kind::color(content).map_or(Self::Smile, |hex| Self::Color(rgba(hex).into()))
            }
            Kind::Code => Self::Code,
            Kind::Image => Self::Image,
            Kind::Text => heart(content).map_or(Self::Smile, Self::Heart),
            Kind::Link => Self::Link,
            Kind::Files if are_image_files(content) => Self::Image,
            Kind::Files => Self::Smile,
        }
    }

    pub fn eyes(self) -> [EyeShape; 2] {
        match self {
            Self::Smile | Self::Color(_) => [EyeShape::Arch; 2],
            Self::Code => [EyeShape::AngleLeft, EyeShape::AngleRight],
            Self::Image => [EyeShape::Square; 2],
            Self::Link => [EyeShape::LinkLeft, EyeShape::LinkRight],
            Self::Heart(_) => [EyeShape::Heart; 2],
        }
    }

    pub fn smiles(self) -> bool {
        matches!(self, Self::Smile | Self::Color(_))
    }

    pub fn paint(self, tint: &mut Tint, ms: f32) {
        match self {
            Self::Color(color) => tint.show(Paint::Body(color), COLOR_FOR),
            Self::Heart(Some(color)) => tint.show(Paint::Eyes(color), ms),
            Self::Smile | Self::Code | Self::Image | Self::Link | Self::Heart(None) => {}
        }
    }
}

pub fn weight(clip: &Clip) -> f32 {
    let pixels = clip
        .image
        .as_ref()
        .map_or(0., |image| image.width as f32 * image.height as f32);
    weight_of(clip.kind, &clip.content, pixels)
}

fn weight_of(kind: Kind, content: &str, pixels: f32) -> f32 {
    let (amount, light, heavy) = match kind {
        Kind::Files => (Kind::paths(content).count() as f32, 1., HEAVY_FILES),
        Kind::Image => (pixels, LIGHT_IMAGE, HEAVY_IMAGE),
        _ => (content.len() as f32, LIGHT_TEXT, HEAVY_TEXT),
    };
    ((amount.max(light) / light).ln() / (heavy / light).ln()).clamp(0., 1.)
}

fn heart(text: &str) -> Option<Option<Hsla>> {
    let text = text.trim();
    if text == "<3" {
        return Some(Some(color(RED)));
    }
    let mut hearts = text
        .chars()
        .filter(|c| !c.is_whitespace() && !EMOJI_GLUE.contains(c))
        .map(|c| {
            HEARTS
                .iter()
                .find(|(heart, _)| *heart == c)
                .map(|(_, hex)| *hex)
        });
    let first = hearts.next()??;
    hearts
        .all(|heart| heart.is_some())
        .then(|| first.map(color))
}

pub fn color(hex: u32) -> Hsla {
    rgb(hex).into()
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Paint {
    Body(Hsla),
    Eyes(Hsla),
    Inverted,
}

pub struct Tint {
    pub paint: Paint,
    left: f32,
    pub amount: Spring,
}

impl Tint {
    pub fn new() -> Self {
        Self {
            paint: Paint::Inverted,
            left: 0.,
            amount: Spring::new(0., motion::SLOW),
        }
    }

    pub fn show(&mut self, paint: Paint, ms: f32) {
        self.paint = paint;
        self.left = ms / 1000.;
        self.amount.to_with(1., motion::SLIDE);
    }

    pub fn flash(&mut self, paint: Paint) {
        self.paint = paint;
        self.left = 0.;
        self.amount.jump(1.);
        self.amount.to_with(0., motion::SLIDE);
    }

    pub fn fade(&mut self, config: SpringConfig) {
        self.left = 0.;
        self.amount.to_with(0., config);
    }

    pub fn step(&mut self, dt: f32) {
        if self.left > 0. {
            self.left -= dt;
            if self.left <= 0. {
                self.fade(motion::SLOW);
            }
        }
    }

    pub fn colors(&self, [body, eyes]: [Hsla; 2], panelness: f32) -> [Hsla; 2] {
        let amount = self.amount.value().clamp(0., 1.);
        let on_body = amount * (1. - panelness).powi(2);
        let mix = |from: Hsla, to: Hsla, t: f32| from.blend(to.opacity(t));
        match self.paint {
            Paint::Body(color) => {
                let shown = if is_light(body.blend(color)) {
                    body
                } else {
                    eyes
                };
                [mix(body, color, on_body), mix(eyes, shown, on_body)]
            }
            Paint::Eyes(color) => [body, mix(eyes, color, amount)],
            Paint::Inverted => [mix(body, eyes, on_body), mix(eyes, body, on_body)],
        }
    }
}

pub(super) fn is_light(color: Hsla) -> bool {
    let Rgba { r, g, b, .. } = color.to_rgb();
    let linear = |c: f32| {
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b) > EQUAL_CONTRAST
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLACK: u32 = 0x0a0a0a;
    const WHITE: u32 = 0xffffff;

    fn own() -> [Hsla; 2] {
        [color(BLACK), color(WHITE)]
    }

    fn close(a: Hsla, b: Hsla) -> bool {
        let (a, b) = (a.to_rgb(), b.to_rgb());
        [(a.r, b.r), (a.g, b.g), (a.b, b.b)]
            .iter()
            .all(|(x, y)| (x - y).abs() < 0.01)
    }

    #[test]
    fn takes_after_each_kind() {
        assert_eq!(Mimic::of(Kind::Color, "#4dabf7"), Mimic::Color(color(BLUE)));
        assert_eq!(Mimic::of(Kind::Code, "fn main() {}"), Mimic::Code);
        assert_eq!(Mimic::of(Kind::Image, ""), Mimic::Image);
        assert_eq!(Mimic::of(Kind::Files, "C:\\a.txt"), Mimic::Smile);
        assert_eq!(
            Mimic::of(Kind::Color, "rgb(77, 171, 247)"),
            Mimic::Color(color(BLUE))
        );
        assert_eq!(
            Mimic::of(Kind::Color, "#4dabf780"),
            Mimic::Color(rgba(BLUE << 8 | 0x80).into())
        );
        assert_eq!(Mimic::of(Kind::Text, "hello"), Mimic::Smile);
        assert_eq!(Mimic::of(Kind::Link, "https://a.b"), Mimic::Link);
    }

    #[test]
    fn image_files_are_taken_for_images() {
        let files = |paths| Mimic::of(Kind::Files, paths);
        assert_eq!(files("C:\\a.png"), Mimic::Image);
        assert_eq!(files("C:\\a.JPG\nC:\\b.svg"), Mimic::Image);
        assert_eq!(files("C:\\a.png\nC:\\b.txt"), Mimic::Smile);
        assert_eq!(files("C:\\photos"), Mimic::Smile);
    }

    #[test]
    fn hearts_take_their_color() {
        let heart = |text| Mimic::of(Kind::Text, text);
        assert_eq!(heart("❤️"), Mimic::Heart(Some(color(RED))));
        assert_eq!(heart(" 💙💙 "), Mimic::Heart(Some(color(BLUE))));
        assert_eq!(heart("💚❤"), Mimic::Heart(Some(color(GREEN))));
        assert_eq!(heart("<3"), Mimic::Heart(Some(color(RED))));
        assert_eq!(heart("🖤"), Mimic::Heart(None));
        assert_eq!(heart("❤️ you"), Mimic::Smile);
        assert_eq!(heart("❤️‍🔥"), Mimic::Smile);
        assert_eq!(heart(""), Mimic::Smile);
    }

    #[test]
    fn the_more_there_is_the_heavier() {
        let text = |bytes: usize| weight_of(Kind::Text, &"a".repeat(bytes), 0.);
        assert_eq!(text(1), 0.);
        assert!((text(2000) - 0.5).abs() < 0.01);
        assert!(text(2000) < text(5000));
        assert_eq!(text(50_000), 1.);

        let files = |count: usize| weight_of(Kind::Files, &vec!["C:\\a"; count].join("\n"), 0.);
        assert_eq!(files(1), 0.);
        assert!(files(1) < files(3) && files(3) < files(10));
        assert_eq!(files(40), 1.);

        let image = |width: f32, height: f32| weight_of(Kind::Image, "key", width * height);
        assert_eq!(image(64., 64.), 0.);
        let screenshot = image(1920., 1080.);
        assert!(0.3 < screenshot && screenshot < 0.8);
        assert_eq!(image(8000., 6000.), 1.);
    }

    #[test]
    fn eyes_show_on_a_painted_body() {
        let mut tint = Tint::new();
        let [body, eyes] = tint.colors(own(), 0.);
        assert!(close(body, color(BLACK)) && close(eyes, color(WHITE)));

        tint.show(Paint::Body(color(YELLOW)), 1000.);
        tint.amount.jump(1.);
        let [body, eyes] = tint.colors(own(), 0.);
        assert!(close(body, color(YELLOW)) && close(eyes, color(BLACK)));

        tint.show(Paint::Body(color(0x1c3d8f)), 1000.);
        let [_, eyes] = tint.colors(own(), 0.);
        assert!(close(eyes, color(WHITE)));
    }

    #[test]
    fn the_panel_keeps_its_own_body() {
        let mut tint = Tint::new();
        tint.flash(Paint::Inverted);
        let [body, eyes] = tint.colors(own(), 0.);
        assert!(close(body, color(WHITE)) && close(eyes, color(BLACK)));
        let [body, eyes] = tint.colors(own(), 1.);
        assert!(close(body, color(BLACK)) && close(eyes, color(WHITE)));
    }

    #[test]
    fn lets_go_after_a_while() {
        let mut tint = Tint::new();
        tint.show(Paint::Eyes(color(RED)), 100.);
        for _ in 0..240 {
            tint.step(1. / 240.);
            tint.amount.step(1. / 240.);
        }
        assert_eq!(tint.amount.target(), 0.);
    }
}
