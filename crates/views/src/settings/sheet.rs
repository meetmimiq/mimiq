//! What is behind Mimiq, in the light of its halo: the giant word of a poster, which leaves in the
//! dark for the next one to come, and the floor.

use gpui::{
    App, Bounds, BoxShadow, ContentMask, Div, Font, FontWeight, Hsla, LetterSpacing, Pixels,
    ShapedLine, SharedString, SpringConfig, TextAlign, TextRenderingMode, TextRun, Window, canvas,
    div, font, linear_color_stop, linear_gradient, point, prelude::*, px, white,
};
use ui::{ActiveTheme, Spring};

use super::FEET;
use super::poster::Poster;
use super::voice::{Surface, Voice};
use crate::companion::stage::Light;

// The floor is as dark as the rest: only the light tells where it is. Its edge shines this far on
// both sides of Mimiq, and some light spills over it.
const EDGE: f32 = 1.;
const EDGE_REACH: f32 = 270.;
const EDGE_LIGHTER: f32 = 0.3;
const EDGE_SHINE: f32 = 0.8;
const SPILL: f32 = 0.42;
const SPILL_REACH: f32 = 130.;
const SPILL_DEPTH: f32 = 80.;
const SPILL_BLUR: f32 = 90.;
const FLOOR_FADES: SpringConfig = SpringConfig::new(200., 30., 1.);

// The light around Mimiq: past `LIT`, it is lost over `GLOW_BLUR`. `REACH` is past
// the window's corners, wherever Mimiq is.
const REACH: f32 = 640.;
const GLOW: f32 = 0.72;
const LIT: f32 = 110.;
const GLOW_BLUR: f32 = 100.;
// The word is in its color up to about `CLEAR`, then goes into the shade.
const SHADE: f32 = 0.86;
const CLEAR: f32 = 190.;
const SHADE_BLUR: f32 = 60.;
/// How wide the light is as it goes out, and how much sooner than it the words are back.
const NARROWED: f32 = 0.35;
const SHOWN_SOONER: f32 = 1.6;

// The word: as big as it fits in its width, its capitals down to a line unless they are too tall.
const WORD_LEFT: f32 = 164.;
pub const WORD_SIZE: f32 = 400.;
const WORD_WIDTH: f32 = 510.;
pub const WORD_TOP: f32 = 50.;
const WORD_BASELINE: f32 = 250.;
const WORD_LIGHTER: f32 = 0.12;
/// In the display's pixels. Windows draws nothing at all of a letter that is too big.
const WORD_LARGEST: f32 = 900.;
/// How much of its color a number has where the volume doesn't fill it.
const EMPTY: f32 = 0.3;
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
// Another option's stands up from behind.
const RISING: SpringConfig = SpringConfig::new(300., 21., 1.);
const RISES_BY: f32 = 70.;
const RISES_FROM: f32 = 0.86;
// Another poster's comes in as the last one goes out, the way the list goes.
const ARRIVING: SpringConfig = SpringConfig::new(170., 21., 1.);
const ARRIVES_FROM: f32 = 130.;
const LEAVES_BY: f32 = 170.;
const LEAVES_IN: f32 = 0.15;

pub struct Sheet {
    /// The current one last, over those that leave.
    words: Vec<Word>,
    floor: Spring,
}

impl Sheet {
    pub fn new(poster: Poster) -> Self {
        Self {
            words: vec![Word::new(poster, SharedString::default(), 0.)],
            floor: Spring::new(floor(poster), FLOOR_FADES),
        }
    }

    /// Its words go up if `toward` is -1, down if it is 1, to leave room for `next`.
    pub fn leave(&mut self, toward: f32, next: Poster) {
        for word in &mut self.words {
            word.leaving.get_or_insert((toward, 0.));
        }
        self.floor.to(floor(next));
    }

    /// The word of `poster` comes from below if `from` is 1, from above if it is -1.
    pub fn enter(&mut self, poster: Poster, word: SharedString, from: f32) {
        self.words
            .push(Word::new(poster, word, from * ARRIVES_FROM));
    }

    /// `text` stands up, or takes the place of the last one if it is `at_once`.
    pub fn say(&mut self, text: SharedString, at_once: bool) {
        let Some(word) = self.words.last_mut().filter(|word| word.text != text) else {
            return;
        };
        let in_place = at_once && !word.text.is_empty();
        word.text = text;
        word.risen.jump(f32::from(in_place));
        word.risen.to(1.);
    }

    pub fn step(&mut self, dt: f32) {
        self.floor.step(dt);
        for word in &mut self.words {
            word.step(dt);
        }
        self.words.retain(|word| !word.is_gone());
    }

    pub fn draw(&self, light: Light, voice: &Voice, window: &Window, cx: &App) -> Div {
        let theme = cx.theme();
        let size = theme.metrics.settings_window;
        let body = theme.colors.body;
        let Light {
            center,
            color,
            power,
        } = light;
        let wide = NARROWED + (1. - NARROWED) * power;
        // The words are back before the glow is.
        let shown = (power * SHOWN_SOONER).min(1.);
        let glow = around(center, LIT * wide, GLOW_BLUR * wide, body);
        let shade = around(center, CLEAR * wide, SHADE_BLUR, body.opacity(SHADE));
        let floor = self.floor.value().clamp(0., 1.);
        div()
            .absolute()
            .left_0()
            .top_0()
            .w(size.width)
            .h(size.height)
            .bg(body)
            .child(glow.bg(color.opacity((GLOW * power).min(1.))))
            .children(self.words.iter().map(|word| word.draw(voice, window, cx)))
            .child(shade.bg(body.opacity(1. - shown)))
            .when(floor > 0., |sheet| {
                sheet.child(ground(light, wide, floor, body))
            })
    }
}

/// The floor, which hides what is under it. `light` skims its edge, `wide` as it is, and fades down
/// its front.
fn ground(light: Light, wide: f32, shown: f32, body: Hsla) -> Div {
    let x = light.center[0];
    let lit = shown * light.power.min(1.);
    let reach = EDGE_REACH * wide;
    let shine = light
        .color
        .blend(white().opacity(EDGE_LIGHTER))
        .opacity(EDGE_SHINE * lit);
    let edge = [(x - reach, 90.), (x, 270.)].map(|(left, angle)| {
        div()
            .absolute()
            .top_0()
            .left(px(left))
            .w(px(reach))
            .h(px(EDGE))
            .bg(linear_gradient(
                angle,
                linear_color_stop(shine.opacity(0.), 0.),
                linear_color_stop(shine, 1.),
            ))
    });
    // The shadow of a box right over the edge: only its lower half shows.
    let spill_reach = SPILL_REACH * wide;
    let spill = div()
        .absolute()
        .left(px(x - spill_reach))
        .top(px(-SPILL_DEPTH))
        .w(px(2. * spill_reach))
        .h(px(SPILL_DEPTH))
        .shadow(vec![
            BoxShadow::new(px(0.), px(0.), light.color.opacity(SPILL * lit))
                .blur_radius(px(SPILL_BLUR)),
        ]);
    div()
        .absolute()
        .left_0()
        .right_0()
        .top(px(FEET[1]))
        .bottom_0()
        .overflow_hidden()
        .bg(body.opacity(shown))
        .child(spill)
        .children(edge)
}

fn floor(poster: Poster) -> f32 {
    f32::from(poster.has_floor())
}

struct Word {
    poster: Poster,
    text: SharedString,
    risen: Spring,
    /// How far from its place it still is.
    away: Spring,
    /// Which way it goes, and for how long it has.
    leaving: Option<(f32, f32)>,
}

impl Word {
    fn new(poster: Poster, text: SharedString, away: f32) -> Self {
        let mut away = Spring::new(away, ARRIVING);
        away.to(0.);
        Self {
            poster,
            text,
            risen: Spring::new(1., RISING),
            away,
            leaving: None,
        }
    }

    fn step(&mut self, dt: f32) {
        self.risen.step(dt);
        self.away.step(dt);
        if let Some((_, since)) = &mut self.leaving {
            *since += dt;
        }
    }

    fn is_gone(&self) -> bool {
        self.leaving.is_some_and(|(_, since)| since >= LEAVES_IN)
    }

    /// How much it shows and how far from its place it is, while it moves.
    fn moving(&self) -> Option<(f32, f32)> {
        if self.risen.is_at_rest() && self.away.is_at_rest() && self.leaving.is_none() {
            return None;
        }
        let risen = self.risen.value();
        let (toward, since) = self.leaving.unwrap_or_default();
        // It speeds up on its way out.
        let gone = (since / LEAVES_IN).min(1.).powi(2);
        let y = (1. - risen) * RISES_BY + self.away.value() + toward * gone * LEAVES_BY;
        Some((risen.clamp(0., 1.) * (1. - gone), y))
    }

    fn draw(&self, voice: &Voice, window: &Window, cx: &App) -> Div {
        let tight = tightness(&self.text);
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
        let full = self.poster.color().blend(white().opacity(WORD_LIGHTER));
        let color = match self.poster == Poster::Voice && is_number(&self.text) {
            true => cx.theme().colors.body.blend(full.opacity(EMPTY)),
            false => full,
        };
        // Numbers are as wide as their digits are many, for them not to change size as they go by.
        let sample = self.text.replace(|c: char| c.is_ascii_digit(), "0");
        let size = word_size(
            width(&shape(&sample, WORD_SIZE, color), WORD_SIZE),
            window.scale_factor(),
        );
        let word = shape(&self.text, size, color);
        let surface = (self.poster == Poster::Voice)
            .then(|| voice.surface())
            .flatten();
        let pieces: Vec<Piece> = cuts(&self.text)
            .windows(2)
            .map(|cut| {
                let text = &self.text[cut[0]..cut[1]];
                let [from, to] = [cut[0], cut[1]].map(|at| f32::from(word.x_for_index(at)));
                Piece {
                    from,
                    to,
                    word: shape(text, size, color),
                    shades: std::array::from_fn(|i| {
                        let opacity = (i + 1) as f32 / SHADES as f32;
                        shape(text, size, full.opacity(opacity))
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
                    .when_some(self.moving(), |word, (opacity, y)| {
                        word.opacity(opacity)
                            .layer_translate(point(px(0.), px(y)))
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
                                        // In ClearType, letters are too big for Windows much sooner.
                                        let mode = cx.text_rendering_mode();
                                        cx.set_text_rendering_mode(TextRenderingMode::Grayscale);
                                        let _ = line.paint(
                                            origin,
                                            height,
                                            TextAlign::Left,
                                            None,
                                            window,
                                            cx,
                                        );
                                        cx.set_text_rendering_mode(mode);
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

/// A disc as far as `REACH` around `center`, covered with `color` but for a hole, `clear` wide and
/// blurred.
fn around([x, y]: [f32; 2], clear: f32, blur: f32, color: Hsla) -> Div {
    let cover = BoxShadow::new(px(0.), px(0.), color)
        .spread_radius(px(REACH - clear))
        .blur_radius(px(blur))
        .inset();
    div()
        .absolute()
        .left(px(x - REACH))
        .top(px(y - REACH))
        .size(px(2. * REACH))
        .rounded(px(REACH))
        .shadow(vec![cover])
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
    if is_number(word) {
        (0..=word.len()).collect()
    } else {
        vec![0, word.len()]
    }
}

fn is_number(word: &str) -> bool {
    word.bytes().all(|byte| byte.is_ascii_digit())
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
fn word_size(width: f32, scale_factor: f32) -> f32 {
    (WORD_SIZE * (WORD_WIDTH / width.max(1.)).min(1.)).min(WORD_LARGEST / scale_factor)
}

/// Where the line of a word that big starts.
fn word_top(size: f32) -> f32 {
    WORD_TOP.max(WORD_BASELINE - size * CAPITALS) - size * (ASCENT - CAPITALS)
}

#[cfg(test)]
mod tests {
    use state::{Form, Style, Wear};

    use super::*;
    use crate::companion::stage::Stage;

    #[test]
    fn a_word_leaves_the_way_the_next_one_comes() {
        for from in [1., -1.] {
            let mut sheet = Sheet::new(Poster::Voice);
            sheet.say("70".into(), true);
            for _ in 0..60 {
                sheet.step(1. / 60.);
            }
            assert!(sheet.words[0].moving().is_none());
            sheet.leave(-from, Poster::Startup);
            sheet.step(0.1);
            let (shown, y) = sheet.words[0].moving().unwrap();
            assert!(shown < 0.7 && y * from < -50.);
            sheet.enter(Poster::Startup, "On".into(), from);
            assert_eq!(sheet.words[1].moving(), Some((1., from * ARRIVES_FROM)));
            for _ in 0..120 {
                sheet.step(1. / 60.);
            }
            assert_eq!(sheet.words.len(), 1);
            assert_eq!(&*sheet.words[0].text, "On");
            assert!(sheet.words[0].moving().is_none() && sheet.floor.value() > 0.99);
        }
    }

    #[test]
    fn the_light_goes_down_with_mimiq_and_shades_every_corner() {
        let metrics = ui::Theme::dark().metrics;
        let [width, height] = [
            metrics.settings_window.width,
            metrics.settings_window.height,
        ];
        let color = Poster::Startup.color();
        let mut stage = Stage::new(
            crate::companion::stage::SIDE,
            FEET,
            &metrics,
            Style::Solid,
            Form::Block,
            Wear::Nothing,
            color,
        );
        let standing = stage.light().center;
        for hidden in [true, false] {
            stage.hide(hidden);
            for _ in 0..180 {
                stage.advance(Default::default(), 1. / 60.);
                let [x, y] = stage.light().center;
                for corner in [[0., 0.], [width.into(), 0.], [0., height.into()]] {
                    let [corner_x, corner_y]: [f32; 2] = corner;
                    assert!((x - corner_x).hypot(y - corner_y) < REACH);
                }
            }
            assert_eq!(stage.light().center[1] > standing[1] + 50., hidden);
        }
    }

    #[test]
    fn a_word_stays_over_the_controls_and_under_the_title() {
        for scale_factor in [1., 2., 3.] {
            for width in [120., 400., 510., 900., 1800.] {
                let size = word_size(width, scale_factor);
                let capitals = word_top(size) + size * (ASCENT - CAPITALS);
                assert!(capitals >= WORD_TOP - 0.01);
                assert!(capitals + size * CAPITALS < FEET[1]);
                assert!(width * size / WORD_SIZE <= WORD_WIDTH + 0.01);
                assert!(size * scale_factor <= WORD_LARGEST + 0.01);
            }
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
