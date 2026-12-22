//! A poster's sheet of color, which spreads from Mimiq's feet over the one before, and the giant
//! word on it.

use gpui::{
    App, Bounds, ContentMask, Div, Font, FontWeight, Hsla, LetterSpacing, Pixels, ShapedLine,
    SharedString, SpringConfig, TextAlign, TextRun, Window, canvas, div, font, point, prelude::*,
    px, white,
};
use ui::{ActiveTheme, Spring};

use super::FEET;
use super::poster::Poster;
use super::voice::{Surface, Voice};

/// The color spreads from here, until its radius is `SPREAD`. It covers the window from `COVERED`.
const FROM: [f32; 2] = [FEET[0], 330.];
const SPREAD: f32 = 640.;
const COVERED: f32 = 565.;
const SPREADING: SpringConfig = SpringConfig::new(70., 16., 1.);
/// The floor is the same color, in the shade.
const FLOOR_SHADE: f32 = 0.13;

// The word: as big as it fits in its width, its capitals down to a line unless they are too tall.
const WORD_LEFT: f32 = 164.;
pub const WORD_SIZE: f32 = 400.;
const WORD_WIDTH: f32 = 510.;
pub const WORD_TOP: f32 = 50.;
const WORD_BASELINE: f32 = 250.;
const WORD_LIGHTER: f32 = 0.34;
const TIGHT: f32 = -0.045;
/// Left on both sides of the word, in ems: some letters go past their own width, and what is out
/// of its box is cropped while it stands up.
const ROOM: f32 = 0.05;
// Outfit's, in ems.
const LINE: f32 = 1.26;
const ASCENT: f32 = 1.;
pub const CAPITALS: f32 = 0.709;
/// How many shades smooth the surface of what fills it, the last one being opaque.
const SHADES: usize = 4;
// It stands up from behind.
const RISING: SpringConfig = SpringConfig::new(300., 21., 1.);
const RISES_BY: f32 = 70.;
const RISES_FROM: f32 = 0.86;

pub struct Sheet {
    pub poster: Poster,
    radius: Spring,
    word: SharedString,
    risen: Spring,
}

impl Sheet {
    /// Already all over the window.
    pub fn spread(poster: Poster) -> Self {
        Self {
            radius: Spring::new(SPREAD, SPREADING),
            ..Self::over(poster)
        }
    }

    /// Spreads over the one before.
    pub fn over(poster: Poster) -> Self {
        let mut radius = Spring::new(0., SPREADING);
        radius.to(SPREAD);
        Self {
            poster,
            radius,
            word: SharedString::default(),
            risen: Spring::new(0., RISING),
        }
    }

    pub fn covers(&self) -> bool {
        self.radius.value() >= COVERED
    }

    /// `word` stands up, or takes the place of the last one if it is `at_once`.
    pub fn say(&mut self, word: SharedString, at_once: bool) {
        if word == self.word {
            return;
        }
        let in_place = at_once && !self.word.is_empty();
        self.word = word;
        self.risen.jump(f32::from(in_place));
        self.risen.to(1.);
    }

    pub fn step(&mut self, dt: f32) {
        self.radius.step(dt);
        self.risen.step(dt);
    }

    pub fn draw(&self, voice: &Voice, window: &Window, cx: &App) -> Div {
        let theme = cx.theme();
        let size = theme.metrics.settings_window;
        let color = self.poster.color();
        let sheet = div()
            .absolute()
            .w(size.width)
            .h(size.height)
            .bg(color)
            .child(self.draw_word(voice, window, cx))
            .when(self.poster.has_floor(), |sheet| {
                sheet.child(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .top(px(FEET[1]))
                        .bottom_0()
                        .bg(color.blend(theme.colors.ink.opacity(FLOOR_SHADE))),
                )
            });
        if self.covers() {
            return sheet.left_0().top_0();
        }
        let radius = self.radius.value();
        if radius < 1. {
            return div();
        }
        let [left, top] = FROM.map(|at| at - radius);
        div()
            .absolute()
            .left(px(left))
            .top(px(top))
            .size(px(2. * radius))
            .rounded(px(radius))
            .overflow_hidden()
            .clip_corners()
            .child(sheet.left(px(-left)).top(px(-top)))
    }

    fn draw_word(&self, voice: &Voice, window: &Window, cx: &App) -> Div {
        let tight = tightness(&self.word);
        let shape = |word: &str, size: f32, color: Hsla| -> ShapedLine {
            let run = TextRun {
                len: word.len(),
                font: Font {
                    weight: FontWeight::EXTRA_BOLD,
                    letter_spacing: LetterSpacing(tight),
                    ..font(cx.theme().font_family)
                },
                color,
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            window
                .text_system()
                .shape_line(word.to_owned().into(), px(size), &[run], None)
        };
        // Up to the end of the last letter, which is brought closer too, to nothing.
        let width = |line: &ShapedLine, size: f32| f32::from(line.width()) - tight * size;
        let color = self.poster.color().blend(white().opacity(WORD_LIGHTER));
        // Numbers are as wide as their digits are many, for them not to change size as they go by.
        let sample = self.word.replace(|c: char| c.is_ascii_digit(), "0");
        let size = word_size(width(&shape(&sample, WORD_SIZE, color), WORD_SIZE));
        let word = shape(&self.word, size, color);
        let surface = (self.poster == Poster::Voice)
            .then(|| voice.surface())
            .flatten();
        let pieces: Vec<Piece> = cuts(&self.word)
            .windows(2)
            .map(|cut| {
                let text = &self.word[cut[0]..cut[1]];
                let [from, to] = [cut[0], cut[1]].map(|at| f32::from(word.x_for_index(at)));
                Piece {
                    from,
                    to,
                    word: shape(text, size, color),
                    shades: std::array::from_fn(|i| {
                        let opacity = (i + 1) as f32 / SHADES as f32;
                        shape(text, size, cx.theme().colors.knob.opacity(opacity))
                    }),
                }
            })
            .collect();

        let height = px(LINE * size);
        let risen = self.risen.value();
        div()
            .absolute()
            .left(px(WORD_LEFT))
            .right_0()
            .top_0()
            // It stands up from behind the floor.
            .map(|word| match self.poster.has_floor() {
                true => word.h(px(FEET[1])),
                false => word.bottom_0(),
            })
            .overflow_hidden()
            .flex()
            .items_start()
            .justify_center()
            .child(
                div()
                    .relative()
                    .top(px(word_top(size)))
                    .flex_none()
                    .w(px(width(&word, size) + 2. * ROOM * size))
                    .h(height)
                    .when(!self.risen.is_at_rest(), |word| {
                        word.opacity(risen.clamp(0., 1.))
                            .layer_translate(point(px(0.), px((1. - risen) * RISES_BY)))
                            .layer_scale(RISES_FROM + (1. - RISES_FROM) * risen)
                    })
                    .child(
                        canvas(
                            |_, _, _| (),
                            move |bounds, _, window, cx| {
                                let scale_factor = window.scale_factor();
                                let room = px(ROOM * size);
                                let paint =
                                    |piece: &Piece,
                                     line: &ShapedLine,
                                     window: &mut Window,
                                     cx: &mut App| {
                                        let x = f32::from(bounds.left() + room) + piece.from;
                                        let x = (x * scale_factor).round() / scale_factor;
                                        let origin = point(px(x), bounds.top());
                                        let _ = line.paint(
                                            origin,
                                            height,
                                            TextAlign::Left,
                                            None,
                                            window,
                                            cx,
                                        );
                                    };
                                for piece in &pieces {
                                    paint(piece, &piece.word, window, cx);
                                }
                                let Some(surface) = surface else {
                                    return;
                                };
                                for (shade, mask) in filled(surface, size, bounds, scale_factor) {
                                    // Its ink goes no further than this.
                                    let shown = pieces.iter().filter(|piece| {
                                        let from = bounds.left() + px(piece.from);
                                        let to = bounds.left() + px(piece.to) + room * 2.;
                                        from < mask.right() && to > mask.left()
                                    });
                                    for piece in shown {
                                        let mask = Some(ContentMask { bounds: mask });
                                        window.with_content_mask(mask, |window| {
                                            paint(piece, &piece.shades[shade - 1], window, cx);
                                        });
                                    }
                                }
                            },
                        )
                        .size_full(),
                    ),
            )
    }
}

/// A part of the word that is drawn on its own, always on a whole pixel.
struct Piece {
    /// Along the word, without its room.
    from: f32,
    to: f32,
    word: ShapedLine,
    /// What fills it.
    shades: [ShapedLine; SHADES],
}

/// Where `word` is cut in pieces. A number is cut in digits: letters this big take a while to draw,
/// and again at each fraction of a pixel, so each digit is drawn once as the numbers go by.
fn cuts(word: &str) -> Vec<usize> {
    if word.bytes().all(|byte| byte.is_ascii_digit()) {
        (0..=word.len()).collect()
    } else {
        vec![0, word.len()]
    }
}

/// Where a word in `bounds`, `size` big, shows filled up to `surface`: rectangles on the display's
/// pixels, each with its shade. A mask has hard edges: the pixels the surface crosses are shaded by
/// how much of them it covers.
fn filled(
    surface: Surface,
    size: f32,
    bounds: Bounds<Pixels>,
    scale_factor: f32,
) -> Vec<(usize, Bounds<Pixels>)> {
    let on_display = |at: Pixels| f32::from(at) * scale_factor;
    let foot = on_display(bounds.top()) + ASCENT * size * scale_factor;
    let (left, right) = (
        on_display(bounds.left()).round() as i32,
        on_display(bounds.right()).round() as i32,
    );
    // The highest pixel it reaches in each column, and how much of it is covered.
    let columns: Vec<(i32, usize)> = (left..right)
        .map(|x| {
            let up = surface.at((x as f32 + 0.5) / scale_factor) * CAPITALS * size;
            let top = foot - up * scale_factor;
            let covered = 1. - (top - top.floor());
            (
                top.floor() as i32,
                (covered * SHADES as f32).round() as usize,
            )
        })
        .collect();
    let mut masks = Vec::new();
    let mut mask = |shade: usize, [x, y]: [i32; 2], [to_x, to_y]: [i32; 2]| {
        if shade > 0 && to_x > x && to_y > y {
            let corner = |x: i32, y: i32| point(x as f32, y as f32).map(|v| px(v / scale_factor));
            masks.push((
                shade,
                Bounds::from_corners(corner(x, y), corner(to_x, to_y)),
            ));
        }
    };
    let lowest = columns.iter().map(|(row, _)| row + 1).max().unwrap_or(0);
    let bottom = on_display(bounds.bottom()).round() as i32;
    mask(SHADES, [left, lowest], [right, bottom]);
    let mut x = left;
    for run in columns.chunk_by(|a, b| a.0 == b.0) {
        let row = run[0].0;
        mask(SHADES, [x, row + 1], [x + run.len() as i32, lowest]);
        for run in run.chunk_by(|a, b| a.1 == b.1) {
            let to = x + run.len() as i32;
            mask(run[0].1, [x, row], [to, row + 1]);
            x = to;
        }
    }
    masks
}

/// Outfit joins two f into one: they can't come closer.
fn tightness(word: &str) -> f32 {
    if word.contains("ff") { 0. } else { TIGHT }
}

/// How big a word is, `width` pixels wide at `WORD_SIZE`.
fn word_size(width: f32) -> f32 {
    WORD_SIZE * (WORD_WIDTH / width.max(1.)).min(1.)
}

/// Where the line of a word that big starts.
fn word_top(size: f32) -> f32 {
    WORD_TOP.max(WORD_BASELINE - size * CAPITALS) - size * (ASCENT - CAPITALS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_covers_every_corner_before_it_stops() {
        let size = ui::Theme::dark().metrics.settings_window;
        for x in [0., f32::from(size.width)] {
            for y in [0., f32::from(size.height)] {
                assert!((FROM[0] - x).hypot(FROM[1] - y) < COVERED);
            }
        }
        let mut sheet = Sheet::over(Poster::Voice);
        for _ in 0..60 {
            sheet.step(1. / 60.);
        }
        assert!(sheet.covers());
    }

    #[test]
    fn a_word_stays_over_the_controls_and_under_the_title() {
        for width in [120., 400., 510., 900., 1800.] {
            let size = word_size(width);
            let capitals = word_top(size) + size * (ASCENT - CAPITALS);
            assert!(capitals >= WORD_TOP - 0.01);
            assert!(capitals + size * CAPITALS < FEET[1]);
            assert!(width * size / WORD_SIZE <= WORD_WIDTH + 0.01);
        }
    }

    #[test]
    fn it_fills_a_word_as_far_as_the_surface() {
        let mut voice = Voice::new();
        for _ in 0..120 {
            voice.step(0.6, false, 1. / 60.);
        }
        let surface = voice.surface().unwrap();
        let bounds = Bounds::new(point(px(200.), px(-60.)), gpui::size(px(500.), px(504.)));
        for scale_factor in [1., 1.5] {
            let masks = filled(surface, 400., bounds, scale_factor);
            let area: f32 = masks
                .iter()
                .map(|(shade, mask)| {
                    let area = f32::from(mask.size.width) * f32::from(mask.size.height);
                    area * *shade as f32 / SHADES as f32
                })
                .sum();
            let below = |x: i32| {
                let up = surface.at(200.5 + x as f32) * CAPITALS * 400.;
                up + (LINE - ASCENT) * 400.
            };
            let expected: f32 = (0..500).map(below).sum();
            assert!(
                (area / expected - 1.).abs() < 0.002,
                "{area} for {expected}"
            );
            assert!(masks.len() < 400, "{} masks", masks.len());
        }
    }
}
