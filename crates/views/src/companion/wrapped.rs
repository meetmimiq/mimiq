//! Mimiq Wrapped, the year in review: the companion tells it moment by moment, its eyes going
//! from one to the next across the whole panel. A click goes on, or back on the left side.

use std::cmp::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, Bounds, ClickEvent, Context, Div, Font, FontWeight, Hsla, Image, ImageFormat,
    InteractiveElement, IntoElement, KeyDownEvent, MouseButton, ObjectFit, ParentElement, Rgba,
    SharedString, StatefulInteractiveElement, Styled, StyledImage, TextRun, Window, canvas, div,
    fill, font, hsla, img, point, prelude::FluentBuilder, px, relative, rgba, size,
};
use jiff::Zoned;
use jiff::civil::Date;
use sound::{Sound, play};
use state::{Clip, Clips, Kind, Wrapped};
use ui::{ActiveTheme, IconName, Spring, icon};

use super::mimic::is_light;
use super::rig::Rig;
use super::wrapped_scene::{
    APP_FIGURE_GAP, APP_FIGURE_ICON, Actor, BAR_HEIGHT, CARD_HEIGHT, CHIP_DOT, CHIP_HEIGHT,
    CHIP_ICON, CHIP_MARK_GAP, CHIP_PADDING, CHIP_TEXT, HourBar, INSET, Look, Measure, Moment, NOTE,
    SMALL, SWATCH, Scene, TIGHT, Tile, Tone, app_groups, twelve_hours,
};
use super::{Companion, Mode, motion, panel, wrapped_card};

/// How far the eyes look around on stage, in pixels.
pub const STAGE_LOOK: f32 = 2.;
/// From the tray, the panel grows first.
const AFTER_OPENING: f32 = 320.;

const PROGRESS_HEIGHT: f32 = 3.;
const PROGRESS_GAP: f32 = 4.;
/// Clicked on this share of the panel, on the left, it goes back.
const BACK_SIDE: f32 = 0.3;
/// An actor's room above and below its middle: as much as the tallest one needs.
const BAND: f32 = 120.;
const LINE_HEIGHT: f32 = 1.25;

// On the color filling the panel, everything takes the ink that shows best on it.
const INK_MUTED: f32 = 0.6;
const INK_CHIP: f32 = 0.1;
const INK_CHIP_NEW: f32 = 0.2;
const INK_TRACK: f32 = 0.16;
const TRACK: f32 = 0.1;
/// The dots, faint, a little less so with a color to light them.
const DIM: [f32; 2] = [0.28, 0.45];
/// The accent is the color copied the most, lifted when too dark to read on the panel.
const ACCENT_LIGHTNESS: [f32; 2] = [0.6, 0.64];
const ACCENT_SATURATION: f32 = 0.8;

const BAR_RADIUS: f32 = 12.;
const BAR_TEXT: f32 = 13.;
const BAR_LABEL_INSET: f32 = 12.;
/// A bar's label goes outside it when it would not fit with this much room.
const BAR_LABEL_ROOM: f32 = 24.;
const BAR_LABEL_FADE: f32 = 30.;
const LEGEND_DOT: f32 = 9.;
const LEGEND_GAP: f32 = 6.;
const ICON_CORNER: f32 = 0.24;
const ICON_LETTER: f32 = 0.55;
const ICON_DOT: f32 = 0.13;
const ICON_DOTS_GAP: f32 = 0.1;
/// The chip a tile was fades out this many times faster than its content comes in.
const WAS_FADES: f32 = 3.;
const CONTENT_RISE: f32 = 6.;
const CARD_PADDING: [f32; 2] = [18., 16.];
const CARD_GAP: f32 = 12.;
const CARD_ICON: f32 = 16.;
const CARD_TEXT: f32 = 20.;
const CARD_LINES: usize = 3;

// The summary's tiles.
const TILE_PADDING: f32 = 14.;
const TILE_LABEL_TOP: f32 = 13.;
const TILE_VALUE_TOP: f32 = 36.;
const TILE_BOTTOM: f32 = 12.;
const TILE_VALUE: f32 = 26.;
const TILE_COPIES: f32 = 44.;
const TILE_CLIP_TEXT: f32 = 13.;
const TILE_TIMES: f32 = 22.;
const TILE_ICON: f32 = 18.;
/// The words after a tile's value, as `pm` after the rush hour.
const TILE_SUFFIX: f32 = 14.;
const TILE_HEX: f32 = 15.;
const TILE_SUFFIX_GAP: f32 = 4.;
/// The most used clip's picture, in its tile: as far from the tile's edges, and as wide as a
/// share of it.
const TILE_PICTURE_INSET: f32 = 8.;
const TILE_PICTURE_WIDTH: f32 = 0.5;
const SHARES_TOP: f32 = 84.;
const SHARES_HEIGHT: f32 = 6.;
const SHARES_GAP: f32 = 2.;
const SHARES_FADE: f32 = 0.15;
const MINI_DOT: f32 = 6.;
const MINI_DOT_PITCH: [f32; 2] = [11., 7.5];
const MINI_PILE: f32 = 10.;
const MINI_BASE: f32 = 96.;
const MINI_HOURS_HEIGHT: f32 = 22.;
const MINI_HOUR_MIN: f32 = 2.;

const BUTTON_HEIGHT: f32 = 32.;
const BUTTON_PADDING: f32 = 14.;
const BUTTON_ICON: f32 = 13.;
const BUTTONS_GAP: f32 = 8.;
const COPIED_FOR: Duration = Duration::from_millis(1600);

/// The hours it sleeps through, when yours are its rush hour.
const NIGHT: [std::ops::Range<usize>; 2] = [0..6, 23..24];
pub const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

pub struct Show {
    wrapped: Wrapped,
    pictures: Pictures,
    moments: Vec<Moment>,
    at: usize,
    scene: Scene,
    /// The stage turned away from, fading out.
    leaving: Option<(Scene, Spring)>,
    /// The moment to turn to, on the next frame, where text can be measured.
    turn: Option<usize>,
    /// When the summary was copied as an image.
    copied: Option<Instant>,
    /// On its way out.
    pub closing: bool,
}

impl Show {
    fn turn_to(&mut self, to: usize, rig: &mut Rig, measure: &dyn Measure) {
        let to = to.min(self.moments.len() - 1);
        if to == self.at {
            return;
        }
        let moment = self.moments[to];
        if to == self.at + 1 {
            let from = self.moments[self.at];
            self.scene.follow(from, moment, rig, &self.wrapped, measure);
        } else {
            let again = self
                .scene
                .again(rig, &self.wrapped, &self.moments[..to], measure);
            let mut fade = Spring::new(1., motion::FAST);
            fade.to(0.);
            self.leaving = Some((std::mem::replace(&mut self.scene, again), fade));
            rig.tint.fade(motion::FAST);
            self.scene.begin(moment, 0., rig);
        }
        self.at = to;
    }
}

/// The pictures the show draws, decoded once rather than on every frame.
struct Pictures {
    /// The apps' icons, as `Wrapped::apps` lists them.
    apps: Vec<Option<Arc<Image>>>,
    /// The clip used the most, its preview drawn.
    clip: Option<Clip>,
    /// The icon of the app it was copied from.
    source: Option<Arc<Image>>,
    /// Its whole image, or its thumbnail when that cannot be read.
    image: Option<Arc<Image>>,
}

impl Pictures {
    fn new(wrapped: &Wrapped, clips: &Clips) -> Self {
        let png = |png: &[u8]| Arc::new(Image::from_bytes(ImageFormat::Png, png.to_vec()));
        let clip = wrapped
            .most_used
            .as_ref()
            .map(|(clip, _)| clips.with_preview(clip));
        let image = clip.as_ref().and_then(|clip| {
            let thumbnail = &clip.image.as_ref()?.thumbnail;
            Some(match clips.image(clip.id) {
                Some(whole) => Arc::new(Image::from_bytes(ImageFormat::Png, whole)),
                None => png(thumbnail),
            })
        });
        Self {
            apps: wrapped
                .apps
                .iter()
                .map(|app| app.icon.as_deref().map(png))
                .collect(),
            source: clip
                .as_ref()
                .and_then(|clip| clip.app_icon.as_deref().map(png)),
            image,
            clip,
        }
    }
}

/// December and January: the panel then offers it.
pub fn in_season() -> bool {
    matches!(Zoned::now().month(), 12 | 1)
}

/// The list's opacity as the show comes over it.
pub fn list_opacity(rig: &Rig) -> f32 {
    (1. - rig.wrapped.value()).clamp(0., 1.)
}

/// Text measured as the window shapes it.
struct Shaper<'a> {
    window: &'a Window,
    family: &'static str,
}

impl Measure for Shaper<'_> {
    fn width(&self, text: &str, size: f32, weight: FontWeight) -> f32 {
        if text.is_empty() {
            return 0.;
        }
        let run = TextRun {
            len: text.len(),
            font: Font {
                weight,
                ..font(self.family)
            },
            color: Hsla::default(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let line =
            self.window
                .text_system()
                .shape_line(text.to_owned().into(), px(size), &[run], None);
        f32::from(line.width())
    }
}

impl Companion {
    /// Opens the panel if it is closed, and starts the show.
    pub fn open_wrapped(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.wrapped_open() {
            return;
        }
        let opening = self.mode != Mode::Open;
        if opening {
            self.open(window, cx);
            // The list waits under the show: it is there at once, rather than step by step.
            self.timeline.interrupt();
            let rig = &mut self.rig;
            for reveal in [&mut rig.header, &mut rig.search, &mut rig.footer]
                .into_iter()
                .chain(&mut rig.rows)
            {
                reveal.show();
            }
        }
        self.close_menu();
        self.details = None;
        self.rig.page.jump(0.);
        let wrapped = self.clips.update(cx, |clips, cx| clips.wrapped(cx));
        let pictures = Pictures::new(&wrapped, self.clips.read(cx));
        let mut scene = Scene::new(&self.rig, &wrapped, cx.theme().colors.body);
        self.timeline.interrupt();
        self.rig.tint.fade(motion::FAST);
        let delay = if opening { AFTER_OPENING } else { 0. };
        scene.begin(Moment::Year, delay, &mut self.rig);
        self.wrapped = Some(Show {
            moments: Moment::of(&wrapped),
            wrapped,
            pictures,
            at: 0,
            scene,
            leaving: None,
            turn: None,
            copied: None,
            closing: false,
        });
        self.rig.wrapped.to(1.);
    }

    pub(super) fn wrapped_open(&self) -> bool {
        self.wrapped.as_ref().is_some_and(|show| !show.closing)
    }

    /// Plays the show on by `dt` seconds, before the rig steps.
    pub(super) fn advance_wrapped(&mut self, dt: f32, window: &Window, family: &'static str) {
        let Some(show) = &mut self.wrapped else {
            return;
        };
        // Leaving, it keeps its hands off the eyes, now going back to the list or the companion.
        if !show.closing {
            let measure = Shaper { window, family };
            if let Some(to) = show.turn.take() {
                show.turn_to(to, &mut self.rig, &measure);
            }
            show.scene
                .advance(dt, &mut self.rig, &show.wrapped, &measure);
        }
        if let Some((_, fade)) = &mut show.leaving {
            fade.step(dt);
        }
        if show
            .leaving
            .as_ref()
            .is_some_and(|(_, fade)| fade.value() <= 0.)
        {
            show.leaving = None;
        }
    }

    /// Back to the list.
    fn close_wrapped(&mut self) {
        if !self.wrapped_open() {
            return;
        }
        self.leave_wrapped();
        self.timeline.interrupt();
        self.neutral();
        play(Sound::Collapse);
    }

    /// Lets the show fade out, over the list or the closing panel.
    pub(super) fn leave_wrapped(&mut self) {
        if let Some(show) = &mut self.wrapped {
            show.closing = true;
            self.rig.wrapped.to(0.);
            self.rig.tint.fade(motion::FAST);
        }
    }

    /// Where the eyes rest in the panel, and their radius: in its header, or where the show
    /// has sent them.
    pub(super) fn panel_eyes(&self) -> ([[f32; 2]; 2], f32) {
        let geometry = &self.rig.geometry;
        match &self.wrapped {
            Some(show) if !show.closing => {
                let eyes = show.scene.eyes;
                (eyes.at.map(|at| show.scene.to_rig(at)), eyes.radius)
            }
            _ => (geometry.panel_eyes, geometry.panel_eye_radius),
        }
    }

    /// Turns to the next moment or the one before, and past the last one, back to the list.
    fn turn_moment(&mut self, forward: bool) {
        let Some(show) = self.wrapped.as_mut().filter(|show| !show.closing) else {
            return;
        };
        let from = show.turn.unwrap_or(show.at);
        let last = show.moments.len() - 1;
        if forward && from == last {
            self.close_wrapped();
            return;
        }
        let to = if forward {
            from + 1
        } else {
            from.saturating_sub(1)
        };
        if to != show.at {
            show.turn = Some(to);
        }
    }

    /// Copies the summary as an image to share.
    fn copy_card(&mut self, cx: &mut Context<Self>) {
        let Some(show) = &self.wrapped else {
            return;
        };
        let svg = wrapped_card::svg(&show.wrapped, &cx.theme().colors);
        cx.spawn(async move |this, cx| {
            let png = cx
                .background_executor()
                .spawn(async move { state::draw_svg(&svg, &ui::OUTFIT) })
                .await;
            let Some(png) = png else {
                eprintln!("mimiq: the year could not be drawn as an image");
                return;
            };
            let _ = this.update(cx, |this, cx| {
                this.clips.update(cx, |clips, cx| clips.copy_image(png, cx));
                if let Some(show) = &mut this.wrapped {
                    show.copied = Some(Instant::now());
                }
            });
        })
        .detach();
    }

    /// The keys while the show is on: none reaches the list nor the search field under it.
    pub(super) fn wrapped_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        match event.keystroke.key.as_str() {
            "escape" => self.close_wrapped(),
            "right" | "enter" | "space" => self.turn_moment(true),
            "left" | "backspace" => self.turn_moment(false),
            _ => {}
        }
        cx.stop_propagation();
    }
}

/// The colors of the show, on the panel or on the color filling it.
struct Palette {
    text: Hsla,
    muted: Hsla,
    accent: Hsla,
    dim: Hsla,
    chip: Hsla,
    chip_new: Hsla,
    track: Hsla,
    /// The color copied the most, as it is.
    top: Option<Hsla>,
    /// What shows on it.
    on_top: Hsla,
    on_top_muted: Hsla,
    colors: ui::Colors,
}

impl Palette {
    fn new(wrapped: &Wrapped, scene: &Scene, colors: &ui::Colors) -> Self {
        let top = wrapped.colors.first().map(|hex| opaque(*hex));
        let ink = match top {
            Some(top) if is_light(top) => colors.body,
            _ => colors.text,
        };
        let flooded = scene.flooded.value().clamp(0., 1.);
        let on = |from: Hsla, to: Hsla| mix(from, to, flooded);
        Self {
            text: on(colors.text, ink),
            muted: on(colors.text_muted, ink.opacity(INK_MUTED)),
            accent: top.map_or(colors.text, accent),
            dim: colors.text.opacity(DIM[usize::from(top.is_some())]),
            chip: on(colors.chip, ink.opacity(INK_CHIP)),
            chip_new: on(colors.chip_active, ink.opacity(INK_CHIP_NEW)),
            track: on(colors.text.opacity(TRACK), ink.opacity(INK_TRACK)),
            top,
            on_top: ink,
            on_top_muted: ink.opacity(INK_MUTED),
            colors: *colors,
        }
    }

    fn tone(&self, tone: Tone) -> Hsla {
        match tone {
            Tone::Text => self.text,
            Tone::Muted => self.muted,
            Tone::Accent => self.accent,
        }
    }
}

pub(super) fn opaque(hex: u32) -> Hsla {
    let mut color: Hsla = rgba(hex).into();
    color.a = 1.;
    color
}

/// The color copied the most, lifted when too dark to read on the panel.
pub(super) fn accent(top: Hsla) -> Hsla {
    if top.l >= ACCENT_LIGHTNESS[0] {
        return top;
    }
    hsla(top.h, top.s.min(ACCENT_SATURATION), ACCENT_LIGHTNESS[1], 1.)
}

/// From `from` at 0 to `to` at 1, alpha too.
fn mix(from: Hsla, to: Hsla, t: f32) -> Hsla {
    let (from, to) = (from.to_rgb(), to.to_rgb());
    let lerp = |a: f32, b: f32| a + (b - a) * t;
    Rgba {
        r: lerp(from.r, to.r),
        g: lerp(from.g, to.g),
        b: lerp(from.b, to.b),
        a: lerp(from.a, to.a),
    }
    .into()
}

/// The show over the list, in the panel's content.
pub fn render(show: &Show, rig: &Rig, cx: &Context<Companion>) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let colors = theme.colors;
    let palette = Palette::new(&show.wrapped, &show.scene, &colors);
    let outer = f32::from(theme.metrics.panel_radius);
    let radius = outer - panel::BORDER;
    let [width, _] = rig.geometry.panel;
    let left = rig.geometry.anchor[0] + rig.shift[0].value() - width;
    let [stage_width, stage_height] = show.scene.size;

    let leaving = show
        .leaving
        .as_ref()
        .map(|(scene, fade)| (scene, fade.value().clamp(0., 1.)));
    // The color filling the panel covers its border too.
    let floods: Vec<Div> = leaving
        .into_iter()
        .chain([(&show.scene, 1.)])
        .filter_map(|(scene, fade)| flood(scene).map(|flood| flood.opacity(fade)))
        .collect();
    let floods = (!floods.is_empty()).then(|| {
        div()
            .absolute()
            .inset_0()
            .rounded(px(outer))
            .overflow_hidden()
            .clip_corners()
            .children(floods)
    });
    let stages = div()
        .absolute()
        .right_0()
        .bottom_0()
        .w(px(stage_width))
        .h(px(stage_height))
        .children(leaving.map(|(scene, fade)| {
            let palette = Palette::new(&show.wrapped, scene, &colors);
            stage(scene, show, &palette, cx).opacity(fade)
        }))
        .child(stage(&show.scene, show, &palette, cx));

    let progress = div()
        .absolute()
        .top(px(INSET))
        .left(px(INSET))
        .right(px(INSET))
        .flex()
        .gap(px(PROGRESS_GAP))
        .children((0..show.moments.len()).map(|i| {
            let filled = match i.cmp(&show.at) {
                Ordering::Less => 1.,
                Ordering::Equal => show.scene.progress(),
                Ordering::Greater => 0.,
            };
            div()
                .flex_1()
                .h(px(PROGRESS_HEIGHT))
                .rounded_full()
                .bg(palette.track)
                .child(
                    div()
                        .h_full()
                        .w(relative(filled))
                        .rounded_full()
                        .bg(palette.text),
                )
        }));
    let inside = || {
        div()
            .absolute()
            .top(px(panel::BORDER))
            .left(px(panel::BORDER))
            .right(px(panel::BORDER))
            .bottom(px(panel::BORDER))
            .rounded(px(radius))
    };
    // Over the panel's border, which the color filling it covers.
    div()
        .id("wrapped")
        .absolute()
        .top(px(-panel::BORDER))
        .left(px(-panel::BORDER))
        .right(px(-panel::BORDER))
        .bottom(px(-panel::BORDER))
        .opacity(rig.wrapped.value().clamp(0., 1.))
        .text_color(palette.text)
        .when(!show.closing, |page| {
            page.occlude()
                .cursor_pointer()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |this, event: &ClickEvent, _, _| {
                    let across = (f32::from(event.position().x) - left) / width;
                    this.turn_moment(across > BACK_SIDE);
                }))
        })
        .child(inside().bg(colors.body))
        .children(floods)
        .child(inside().overflow_hidden().child(stages).child(progress))
}

/// The color filling the panel from the eyes out, placed in the panel's outer bounds.
fn flood(scene: &Scene) -> Option<Div> {
    let flood = scene.flood.as_ref()?;
    let reach = flood.radius.value().max(0.);
    Some(
        div()
            .absolute()
            .left(px(flood.x.value() + panel::BORDER - reach))
            .top(px(flood.y.value() + panel::BORDER - reach))
            .size(px(2. * reach))
            .rounded_full()
            .bg(flood.color),
    )
}

/// Everything on a stage, from the color filling it up to what is said.
fn stage(scene: &Scene, show: &Show, palette: &Palette, cx: &Context<Companion>) -> Div {
    let dots = scene.dots.iter().filter(|dot| dot.shown()).map(|dot| Quad {
        bounds: [
            dot.x - dot.size / 2.,
            dot.y - dot.size / 2.,
            dot.size,
            dot.size,
        ],
        radius: dot.size / 2.,
        color: mix(palette.dim, palette.accent, dot.lit),
    });
    let hours = scene.hours.iter().filter_map(|hour| {
        let height = hour.height * hour.grown.value().max(0.);
        (height > 0.5).then(|| Quad {
            bounds: [
                hour.x,
                HourBar::base() - height + hour.fall,
                hour.width,
                height,
            ],
            radius: hour.width / 2.,
            color: mix(palette.colors.chip_active, palette.accent, hour.lit),
        })
    });
    let bars = scene.bars.iter().map(|bar| {
        let width = bar.width.value().max(0.);
        let inside = width > bar.label_width + BAR_LABEL_ROOM;
        let label = if inside {
            if bar.lit {
                palette.colors.body
            } else {
                palette.text
            }
        } else {
            palette.muted
        };
        div()
            .absolute()
            .left(px(INSET))
            .top(px(bar.y - BAR_HEIGHT / 2.))
            .w(px(width))
            .when(!bar.width.is_at_rest(), |bar| bar.pixel_snap(false))
            .h(px(BAR_HEIGHT))
            .rounded(px(BAR_RADIUS))
            .bg(if bar.lit {
                palette.accent
            } else {
                palette.colors.control
            })
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(px(if inside {
                        BAR_LABEL_INSET
                    } else {
                        width + BAR_LABEL_INSET
                    }))
                    .flex()
                    .items_center()
                    .whitespace_nowrap()
                    .text_size(px(BAR_TEXT))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(label)
                    .opacity(((width - 4.) / BAR_LABEL_FADE).clamp(0., 1.))
                    .child(bar.label.clone()),
            )
    });
    div()
        .absolute()
        .inset_0()
        .child(quads(dots.chain(hours).collect()))
        .children(bars)
        .children(
            scene
                .tiles
                .iter()
                .map(|tile| place_tile(tile, show, palette, cx)),
        )
        .children(
            scene
                .actors
                .iter()
                .filter_map(|actor| place(actor, scene.size[0], show, palette, cx)),
        )
}

struct Quad {
    bounds: [f32; 4],
    radius: f32,
    color: Hsla,
}

/// Rounded boxes, painted at once over their parent.
fn quads(quads: Vec<Quad>) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            for Quad {
                bounds: [x, y, width, height],
                radius,
                color,
            } in &quads
            {
                let origin = point(bounds.origin.x + px(*x), bounds.origin.y + px(*y));
                window.paint_quad(
                    fill(Bounds::new(origin, size(px(*width), px(*height))), *color)
                        .corner_radii(px(*radius)),
                );
            }
        },
    )
    .absolute()
    .size_full()
}

/// An actor at its place, as big, sharp and visible as it is.
fn place(
    actor: &Actor,
    stage_width: f32,
    show: &Show,
    palette: &Palette,
    cx: &Context<Companion>,
) -> Option<AnyElement> {
    let mut opacity = actor.opacity.value().clamp(0., 1.);
    if matches!(actor.look, Look::Chip { .. }) {
        // Pushed out on the left, a chip fades away.
        opacity *= ((actor.x.value() + 5. * INSET) / (6. * INSET)).clamp(0., 1.);
    }
    if opacity <= 0.002 {
        return None;
    }
    let [x, y] = [actor.x.value(), actor.y.value()];
    let band = div()
        .absolute()
        .top(px(y - BAND))
        .h(px(2. * BAND))
        .flex()
        .items_center();
    let placed = if actor.anchor <= 0. {
        band.left(px(x))
    } else if actor.anchor >= 1. {
        band.right(px(stage_width - x))
    } else {
        band.left(px(x - stage_width / 2.))
            .w(px(stage_width))
            .justify_center()
    };
    let scale = actor.scale.value().max(0.01);
    let blur = actor.blur.value();
    let moving = !(actor.x.is_at_rest() && actor.y.is_at_rest() && actor.scale.is_at_rest());
    Some(
        placed
            // Off the pixel grid while it moves, it glides to rest instead of stepping to it.
            .when(moving, |placed| placed.pixel_snap(false))
            .opacity(opacity)
            .when(blur > 0.2, |placed| placed.blur(px(blur)))
            .when((scale - 1.).abs() > 0.001, |placed| {
                placed
                    .layer_scale(scale)
                    .layer_scale_origin(point(actor.anchor, 0.5))
            })
            .child(look(actor, stage_width, show, palette, cx))
            .into_any_element(),
    )
}

fn look(
    actor: &Actor,
    stage_width: f32,
    show: &Show,
    palette: &Palette,
    cx: &Context<Companion>,
) -> AnyElement {
    let wrapped = &show.wrapped;
    match &actor.look {
        Look::Words {
            text,
            size,
            tone,
            wrap,
        } => div()
            .text_size(px(*size))
            .font_weight(FontWeight::MEDIUM)
            .line_height(relative(LINE_HEIGHT))
            .text_color(palette.tone(*tone))
            .map(|words| {
                if *wrap {
                    words.max_w(px(stage_width - 2. * INSET)).text_center()
                } else {
                    words.whitespace_nowrap()
                }
            })
            .child(text.clone())
            .into_any_element(),
        Look::Lit { start, end } => div()
            .flex()
            .whitespace_nowrap()
            .text_size(px(NOTE))
            .font_weight(FontWeight::MEDIUM)
            .line_height(relative(LINE_HEIGHT))
            .text_color(palette.muted)
            .child(start.clone())
            .child(
                div()
                    .text_color(mix(palette.muted, palette.accent, actor.lit.value()))
                    .child(end.clone()),
            )
            .into_any_element(),
        Look::Figure { text, size, tone } => figure(text.clone(), *size)
            .text_color(palette.tone(*tone))
            .into_any_element(),
        Look::App { size } => div()
            .flex()
            .items_center()
            .gap(px(size * APP_FIGURE_GAP))
            .children(
                (!wrapped.apps.is_empty())
                    .then(|| app_icon(show, 0, size * APP_FIGURE_ICON, &palette.colors)),
            )
            .child(
                figure(
                    wrapped
                        .apps
                        .first()
                        .map(|app| app.name.clone())
                        .unwrap_or_default()
                        .into(),
                    *size,
                )
                .text_color(palette.text),
            )
            .into_any_element(),
        Look::Icon { app, size } if *app < wrapped.apps.len() => {
            app_icon(show, *app, *size, &palette.colors)
        }
        Look::Icon { size, .. } => others_icon(*size, &palette.colors),
        Look::Legend { text } => div()
            .flex()
            .items_center()
            .gap(px(LEGEND_GAP))
            .whitespace_nowrap()
            .text_size(px(SMALL))
            .font_weight(FontWeight::MEDIUM)
            .text_color(palette.muted)
            .child(div().size(px(LEGEND_DOT)).rounded_full().bg(palette.dim))
            .child(text.clone())
            .into_any_element(),
        Look::Swatch(hex) => {
            let swatch = div()
                .size(px(SWATCH))
                .rounded_full()
                .border_1()
                .border_color(palette.colors.tile_border);
            panel::swatch(swatch, rgba(*hex).into(), SWATCH / 2., &palette.colors)
                .into_any_element()
        }
        Look::Card => card(stage_width - 2. * INSET, show, palette, cx),
        Look::Chip { moment, text } => div()
            .px(px(CHIP_PADDING[0]))
            .py(px(CHIP_PADDING[1]))
            .rounded_full()
            .bg(mix(palette.chip, palette.chip_new, actor.lit.value()))
            .child(chip(*moment, text.clone(), show, palette))
            .into_any_element(),
        Look::Buttons => buttons(show, cx),
    }
}

fn figure(text: SharedString, size: f32) -> Div {
    div()
        .whitespace_nowrap()
        .text_size(px(size))
        .font_weight(FontWeight::SEMIBOLD)
        .letter_spacing(TIGHT)
        .line_height(relative(1.))
        .child(text)
}

/// A chip's words, after an app's icon or a color's dot.
fn chip(moment: Moment, text: SharedString, show: &Show, palette: &Palette) -> Div {
    let mark = match moment {
        Moment::Apps => show
            .pictures
            .apps
            .first()
            .is_some_and(Option::is_some)
            .then(|| app_icon(show, 0, CHIP_ICON, &palette.colors)),
        Moment::Colors => palette.top.map(|top| {
            div()
                .size(px(CHIP_DOT))
                .rounded_full()
                .bg(top)
                .border_1()
                .border_color(palette.colors.tile_border)
                .into_any_element()
        }),
        _ => None,
    };
    div()
        .h(px(CHIP_HEIGHT - 2. * CHIP_PADDING[1]))
        .flex()
        .items_center()
        .gap(px(CHIP_MARK_GAP))
        .whitespace_nowrap()
        .text_size(px(CHIP_TEXT))
        .font_weight(FontWeight::MEDIUM)
        .text_color(palette.text)
        .children(mark)
        .child(text)
}

/// App `app`'s icon, or the first letter of its name.
fn app_icon(show: &Show, app: usize, size: f32, colors: &ui::Colors) -> AnyElement {
    match show.pictures.apps.get(app).cloned().flatten() {
        Some(icon) => img(icon)
            .flex_none()
            .size(px(size))
            .object_fit(ObjectFit::Contain)
            .into_any_element(),
        None => icon_tile(size, colors)
            .text_size(px(size * ICON_LETTER))
            .font_weight(FontWeight::BOLD)
            .text_color(colors.text)
            .child(
                show.wrapped
                    .apps
                    .get(app)
                    .and_then(|app| app.name.chars().next())
                    .map(|letter| letter.to_uppercase().to_string())
                    .unwrap_or_default(),
            )
            .into_any_element(),
    }
}

/// The apps past the top ones: a tile of three dots.
fn others_icon(size: f32, colors: &ui::Colors) -> AnyElement {
    icon_tile(size, colors)
        .gap(px(size * ICON_DOTS_GAP))
        .children((0..3).map(|_| {
            div()
                .size(px(size * ICON_DOT))
                .rounded_full()
                .bg(colors.text)
        }))
        .into_any_element()
}

fn icon_tile(size: f32, colors: &ui::Colors) -> Div {
    div()
        .flex_none()
        .size(px(size))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(size * ICON_CORNER))
        .bg(colors.chip_active)
}

/// The clip used the most, on a card: where it was copied from, and what it is.
fn card(width: f32, show: &Show, palette: &Palette, cx: &Context<Companion>) -> AnyElement {
    let colors = &palette.colors;
    let shell = div()
        .w(px(width))
        .h(px(CARD_HEIGHT))
        .px(px(CARD_PADDING[0]))
        .py(px(CARD_PADDING[1]))
        .flex()
        .flex_col()
        .gap(px(CARD_GAP))
        .overflow_hidden()
        .rounded(cx.theme().metrics.card_radius)
        .bg(colors.tile)
        .border_1()
        .border_color(colors.tile_border);
    let Some(clip) = &show.pictures.clip else {
        return shell.into_any_element();
    };
    let from = clip
        .source_app
        .clone()
        .unwrap_or_else(|| kind_label(clip.kind).to_owned());
    let source = div()
        .flex()
        .items_center()
        .gap_2()
        .text_size(px(SMALL))
        .font_weight(FontWeight::MEDIUM)
        .text_color(palette.muted)
        .children(show.pictures.source.clone().map(|source| {
            img(source)
                .flex_none()
                .size(px(CARD_ICON))
                .object_fit(ObjectFit::Contain)
        }))
        .child(div().min_w_0().truncate().child(from));
    let body = match show.pictures.image.clone() {
        Some(image) => div()
            .flex_1()
            .min_h_0()
            .child(
                img(image)
                    .size_full()
                    .object_fit(ObjectFit::Cover)
                    .rounded(px(panel::TILE_RADIUS)),
            )
            .into_any_element(),
        None => div()
            .text_size(px(CARD_TEXT))
            .font_weight(FontWeight::MEDIUM)
            .line_height(relative(LINE_HEIGHT))
            .text_color(palette.text)
            .line_clamp(CARD_LINES)
            .child(panel::name(clip))
            .into_any_element(),
    };
    shell.child(source).child(body).into_any_element()
}

fn buttons(show: &Show, cx: &Context<Companion>) -> AnyElement {
    let colors = cx.theme().colors;
    let copied = show.copied.is_some_and(|at| at.elapsed() < COPIED_FOR);
    let button = |id: &'static str, text: Hsla, background: Hsla, hover: Hsla| {
        div()
            .id(id)
            .h(px(BUTTON_HEIGHT))
            .px(px(BUTTON_PADDING))
            .flex()
            .items_center()
            .gap_1()
            .rounded_full()
            .cursor_pointer()
            .text_size(px(NOTE))
            .font_weight(FontWeight::MEDIUM)
            .text_color(text)
            .bg(background)
            .hover(move |button| button.bg(hover))
    };
    let (glyph, label) = if copied {
        (IconName::Check, "Copied")
    } else {
        (IconName::Copy, "Copy as image")
    };
    div()
        .flex()
        .gap(px(BUTTONS_GAP))
        .child(
            button(
                "wrapped-copy",
                colors.control_on_text,
                colors.control_on,
                colors.control_on.opacity(0.9),
            )
            .child(icon(glyph, colors.control_on_text).size(px(BUTTON_ICON)))
            .child(label)
            .on_click(cx.listener(|this, _, _, cx| {
                cx.stop_propagation();
                this.copy_card(cx);
            })),
        )
        .child(
            button(
                "wrapped-again",
                colors.text,
                colors.control,
                colors.control_hover,
            )
            .child("Watch again")
            .on_click(cx.listener(|this, _, _, cx| {
                cx.stop_propagation();
                if let Some(show) = &mut this.wrapped {
                    show.turn = Some(0);
                }
            })),
        )
        .into_any_element()
}

/// A summary's tile, growing out of its chip.
fn place_tile(tile: &Tile, show: &Show, palette: &Palette, cx: &Context<Companion>) -> AnyElement {
    let colors = &palette.colors;
    let [width, height] = [tile.width.value().max(0.), tile.height.value().max(0.)];
    let grown = ((height - CHIP_HEIGHT) / (tile.size[1] - CHIP_HEIGHT)).clamp(0., 1.);
    let card_radius = f32::from(cx.theme().metrics.card_radius);
    let radius = CHIP_HEIGHT / 2. + (card_radius - CHIP_HEIGHT / 2.) * grown;
    let filled = tile.moment == Moment::Colors;
    let background = match palette.top {
        Some(top) if filled => mix(palette.chip, top, grown),
        _ => mix(palette.chip, colors.tile, grown),
    };
    let content = tile.content.value().clamp(0., 1.);
    let was = match &tile.was {
        Look::Chip { moment, text } => Some(chip(*moment, text.clone(), show, palette)),
        _ => None,
    };
    let moving = !(tile.height.is_at_rest() && tile.content.is_at_rest());
    div()
        .absolute()
        .left(px(tile.x.value()))
        .top(px(tile.y.value()))
        .w(px(width))
        .h(px(height))
        .when(moving, |tile| tile.pixel_snap(false))
        .overflow_hidden()
        .rounded(px(radius))
        .bg(background)
        .border_1()
        .border_color(if filled {
            colors.tile_border.opacity(0.)
        } else {
            colors.tile_border.opacity(grown)
        })
        .children(was.map(|was| {
            div()
                .absolute()
                .left(px(CHIP_PADDING[0]))
                .top(px(CHIP_PADDING[1]))
                .opacity((1. - content * WAS_FADES).max(0.))
                .child(was)
        }))
        .child(
            div()
                .absolute()
                .left_0()
                .top(px((1. - content) * CONTENT_RISE))
                .w(px(tile.size[0]))
                .h(px(tile.size[1]))
                .opacity(content)
                .child(tile_content(tile, show, palette, cx)),
        )
        .into_any_element()
}

fn tile_content(tile: &Tile, show: &Show, palette: &Palette, cx: &Context<Companion>) -> Div {
    let wrapped = &show.wrapped;
    let [width, height] = tile.size;
    let filled = tile.moment == Moment::Colors;
    let (text, muted) = if filled {
        (palette.on_top, palette.on_top_muted)
    } else {
        (palette.text, palette.muted)
    };
    let label = |words: &'static str| {
        div()
            .absolute()
            .left(px(TILE_PADDING))
            .top(px(TILE_LABEL_TOP))
            .text_size(px(SMALL))
            .font_weight(FontWeight::MEDIUM)
            .text_color(muted)
            .child(words)
    };
    let value = |words: SharedString, size: f32| {
        figure(words, size)
            .absolute()
            .left(px(TILE_PADDING - 1.))
            .top(px(TILE_VALUE_TOP))
            .max_w(px(width - 2. * TILE_PADDING))
            .truncate()
            .text_color(text)
    };
    let bottom = |content: Div| {
        content
            .absolute()
            .left(px(TILE_PADDING))
            .bottom(px(TILE_BOTTOM))
    };
    let content = div().size_full().relative();
    match tile.moment {
        Moment::Copies => {
            let most = wrapped
                .months
                .iter()
                .copied()
                .max()
                .unwrap_or_default()
                .max(1);
            let best = wrapped.busiest_month();
            let dots = wrapped
                .months
                .iter()
                .enumerate()
                .flat_map(|(month, copies)| {
                    let pile = (*copies as f32 / most as f32 * MINI_PILE).round() as usize;
                    let x =
                        width - TILE_PADDING - MINI_DOT - (11 - month) as f32 * MINI_DOT_PITCH[0];
                    let color = if best == Some(month) {
                        palette.accent
                    } else {
                        palette.dim
                    };
                    (0..pile).map(move |j| Quad {
                        bounds: [
                            x,
                            MINI_BASE - MINI_DOT - j as f32 * MINI_DOT_PITCH[1],
                            MINI_DOT,
                            MINI_DOT,
                        ],
                        radius: MINI_DOT / 2.,
                        color,
                    })
                })
                .collect();
            content
                .child(label("Copies"))
                .child(
                    value(grouped(wrapped.copies).into(), TILE_COPIES).top(px(TILE_VALUE_TOP - 2.)),
                )
                .child(
                    bottom(div())
                        .text_size(px(SMALL))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(muted)
                        .child(per_day_label(wrapped.per_day)),
                )
                .child(quads(dots))
        }
        Moment::Apps => {
            let name = wrapped
                .apps
                .first()
                .map(|app| app.name.clone())
                .unwrap_or_default();
            content
                .child(label("Top app"))
                .children((!wrapped.apps.is_empty()).then(|| {
                    div()
                        .absolute()
                        .top(px(TILE_LABEL_TOP - 3.))
                        .right(px(TILE_PADDING - 2.))
                        .child(app_icon(show, 0, TILE_ICON, &palette.colors))
                }))
                .child(value(name.into(), TILE_VALUE))
                .child(shares(&app_groups(wrapped), width, palette))
        }
        Moment::Kinds => {
            let kinds: Vec<usize> = wrapped.kinds.iter().map(|(_, copies)| *copies).collect();
            let kind = wrapped
                .kinds
                .first()
                .map(|(kind, _)| kind_label(*kind))
                .unwrap_or_default();
            content
                .child(label("Mostly"))
                .child(value(kind.into(), TILE_VALUE))
                .child(shares(&kinds, width, palette))
        }
        Moment::Hours => {
            let rush = wrapped.rush_hour().unwrap_or_default();
            let (hour, half) = twelve_hours(rush);
            let most = wrapped.hours[rush].max(1) as f32;
            let pitch = (width - 2. * TILE_PADDING) / 24.;
            let bars = wrapped
                .hours
                .iter()
                .enumerate()
                .map(|(i, copies)| {
                    let bar = (*copies as f32 / most * MINI_HOURS_HEIGHT).max(MINI_HOUR_MIN);
                    Quad {
                        bounds: [
                            TILE_PADDING + i as f32 * pitch,
                            MINI_BASE - bar,
                            pitch - 1.,
                            bar,
                        ],
                        radius: 1.,
                        color: if i == rush {
                            palette.accent
                        } else {
                            palette.colors.chip_active
                        },
                    }
                })
                .collect();
            content
                .child(label("Rush hour"))
                .child(
                    value(hour.to_string().into(), TILE_VALUE)
                        .flex()
                        .items_end()
                        .gap(px(TILE_SUFFIX_GAP))
                        .child(
                            div()
                                .text_size(px(TILE_SUFFIX))
                                .font_weight(FontWeight::MEDIUM)
                                .letter_spacing(0.)
                                .text_color(muted)
                                .child(half),
                        ),
                )
                .child(quads(bars))
        }
        Moment::MostUsed => {
            let uses = wrapped.most_used.as_ref().map_or(0, |(_, uses)| *uses);
            // An image shows itself, beside how often it was used.
            let picture = show.pictures.image.clone().map(|image| {
                let inner = f32::from(cx.theme().metrics.card_radius) - TILE_PICTURE_INSET;
                div()
                    .absolute()
                    .top(px(TILE_PICTURE_INSET))
                    .right(px(TILE_PICTURE_INSET))
                    .w(px(width * TILE_PICTURE_WIDTH - TILE_PICTURE_INSET))
                    .h(px(height - 2. * TILE_PICTURE_INSET))
                    .child(
                        img(image)
                            .size_full()
                            .object_fit(ObjectFit::Cover)
                            .rounded(px(inner)),
                    )
            });
            let name = match (&picture, &show.pictures.clip) {
                (None, Some(clip)) => Some(
                    div()
                        .absolute()
                        .left(px(TILE_PADDING))
                        .top(px(TILE_VALUE_TOP - 3.))
                        .w(px(width - 2. * TILE_PADDING))
                        .text_size(px(TILE_CLIP_TEXT))
                        .font_weight(FontWeight::MEDIUM)
                        .line_height(relative(LINE_HEIGHT))
                        .text_color(text)
                        .line_clamp(2)
                        .child(panel::name(clip)),
                ),
                _ => None,
            };
            content
                .child(label("Most used"))
                .children(name)
                .children(picture)
                .child(
                    bottom(div())
                        .flex()
                        .items_end()
                        .gap(px(TILE_SUFFIX_GAP))
                        .child(figure(grouped(uses).into(), TILE_TIMES).text_color(palette.accent))
                        .child(
                            div()
                                .text_size(px(NOTE))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(muted)
                                .child(if uses == 1 { "time" } else { "times" }),
                        ),
                )
        }
        Moment::Colors => content.child(label("Your color")).child(
            bottom(div())
                .text_size(px(TILE_HEX))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(text)
                .child(
                    wrapped
                        .colors
                        .first()
                        .map(|color| hex_label(*color))
                        .unwrap_or_default(),
                ),
        ),
        Moment::Year | Moment::Summary => content.h(px(height)),
    }
}

/// A bar split into shares, the first one in the accent.
fn shares(list: &[usize], width: f32, palette: &Palette) -> Div {
    let total = list.iter().sum::<usize>().max(1) as f32;
    let room = width - 2. * TILE_PADDING - SHARES_GAP * list.len().saturating_sub(1) as f32;
    div()
        .absolute()
        .left(px(TILE_PADDING))
        .top(px(SHARES_TOP))
        .h(px(SHARES_HEIGHT))
        .flex()
        .gap(px(SHARES_GAP))
        .children(list.iter().enumerate().map(|(i, copies)| {
            div()
                .h_full()
                .w(px(*copies as f32 / total * room))
                .rounded_full()
                .bg(if i == 0 {
                    palette.accent
                } else {
                    palette.colors.chip_active
                })
                .opacity(1. - i as f32 * SHARES_FADE)
        }))
}

pub fn at_night(wrapped: &Wrapped) -> bool {
    wrapped
        .rush_hour()
        .is_some_and(|hour| NIGHT.iter().any(|night| night.contains(&hour)))
}

pub fn intro(wrapped: &Wrapped) -> String {
    if wrapped.copies == 0 {
        return "Nothing to look back on yet. Copy a few things, then come back.".to_owned();
    }
    let over = Zoned::now().year() > wrapped.year || Zoned::now().month() == 12;
    let what = if over {
        "A look back at everything you copied."
    } else {
        "A look back at everything you copied, so far."
    };
    // Installed along the way, or an older history was cleared.
    let since = wrapped
        .first_day
        .filter(|day| day.day_of_year() > 7)
        .map(|day| format!(" I have been counting since {}.", day_label(day)))
        .unwrap_or_default();
    format!("{what}{since} Click to go on.")
}

pub fn per_day_label(per_day: usize) -> String {
    match per_day {
        0 | 1 => "About one a day".to_owned(),
        per_day => format!("About {} a day", grouped(per_day)),
    }
}

pub fn times_label(uses: usize) -> String {
    match uses {
        1 => "1 time".to_owned(),
        uses => format!("{} times", grouped(uses)),
    }
}

pub fn kind_label(kind: Kind) -> &'static str {
    match kind {
        Kind::Text => "Text",
        Kind::Link => "Links",
        Kind::Color => "Colors",
        Kind::Code => "Code",
        Kind::Image => "Images",
        Kind::Files => "Files",
    }
}

/// `3 pm`.
pub fn hour_label(hour: usize) -> String {
    let (hour, half) = twelve_hours(hour);
    format!("{hour} {half}")
}

/// `between 3 and 4 pm`, the hour starting at `hour`.
pub fn between_label(hour: usize) -> String {
    let (from, from_half) = twelve_hours(hour);
    let (to, to_half) = twelve_hours((hour + 1) % 24);
    if from_half == to_half {
        format!("between {from} and {to} {to_half}")
    } else {
        format!("between {from} {from_half} and {to} {to_half}")
    }
}

fn day_label(day: Date) -> String {
    day.strftime("%b %-d").to_string()
}

/// As it is usually written, without its alpha when it is opaque.
pub fn hex_label(color: u32) -> String {
    if color & 0xff == 0xff {
        format!("#{:06X}", color >> 8)
    } else {
        format!("#{color:08X}")
    }
}

/// `12480` as `12,480`.
pub fn grouped(number: usize) -> String {
    let digits = number.to_string();
    let mut grouped = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    grouped
}

#[cfg(test)]
mod tests {
    use gpui::black;
    use state::WrappedApp;

    use super::super::rig::Geometry;
    use super::*;

    fn year() -> Wrapped {
        Wrapped {
            year: 2026,
            copies: 0,
            pastes: 0,
            first_day: None,
            per_day: 0,
            busiest_day: None,
            hours: [0; 24],
            months: [0; 12],
            kinds: Vec::new(),
            apps: Vec::new(),
            most_used: None,
            colors: Vec::new(),
        }
    }

    fn busy_year() -> Wrapped {
        let mut hours = [0; 24];
        hours[15] = 600;
        hours[9] = 300;
        let mut months = [400; 12];
        months[11] = 1450;
        let app = |name: &str, copies| WrappedApp {
            name: name.to_owned(),
            icon: None,
            copies,
        };
        Wrapped {
            copies: 5850,
            per_day: 16,
            hours,
            months,
            kinds: vec![(Kind::Link, 3000), (Kind::Text, 2000), (Kind::Code, 850)],
            apps: vec![app("Slack", 2500), app("Edge", 1500), app("Code", 900)],
            colors: vec![0x4dabf7ff, 0xffd43bff, 0x1e3a8aff],
            ..year()
        }
    }

    /// Text about as wide as Outfit sets it.
    struct Rough;

    impl Measure for Rough {
        fn width(&self, text: &str, size: f32, _: FontWeight) -> f32 {
            text.chars().count() as f32 * size * 0.55
        }
    }

    fn play_for(scene: &mut Scene, rig: &mut Rig, wrapped: &Wrapped, seconds: f32) {
        let frame = 1. / 60.;
        for _ in 0..(seconds / frame) as usize {
            scene.advance(frame, rig, wrapped, &Rough);
            rig.step(frame);
        }
    }

    #[test]
    fn moments_without_anything_to_say_are_left_out() {
        assert_eq!(Moment::of(&year()), [Moment::Year]);
        let mut hours = [0; 24];
        hours[9] = 2;
        let some = Wrapped {
            copies: 2,
            hours,
            kinds: vec![(Kind::Text, 2)],
            ..year()
        };
        assert_eq!(
            Moment::of(&some),
            [
                Moment::Year,
                Moment::Copies,
                Moment::Kinds,
                Moment::Hours,
                Moment::Summary
            ]
        );
    }

    #[test]
    fn the_whole_show_plays_on_and_back() {
        let rig = &mut Rig::compact(Geometry::new(&ui::Theme::dark().metrics), 6);
        let wrapped = busy_year();
        let moments = Moment::of(&wrapped);
        assert_eq!(moments.len(), 7);
        let mut scene = Scene::new(rig, &wrapped, black());
        scene.begin(Moment::Year, 0., rig);
        for pair in moments.windows(2) {
            play_for(&mut scene, rig, &wrapped, 4.);
            scene.follow(pair[0], pair[1], rig, &wrapped, &Rough);
        }
        play_for(&mut scene, rig, &wrapped, 6.);
        assert_eq!(scene.tiles.len(), 5);
        assert!(scene.flood.is_none());
        assert!(
            scene
                .actors
                .iter()
                .any(|actor| matches!(actor.look, Look::Buttons))
        );

        // Turned on at once, every moment still plays out.
        let mut scene = Scene::new(rig, &wrapped, black());
        scene.begin(Moment::Year, 0., rig);
        for pair in moments.windows(2) {
            play_for(&mut scene, rig, &wrapped, 0.05);
            scene.follow(pair[0], pair[1], rig, &wrapped, &Rough);
        }
        play_for(&mut scene, rig, &wrapped, 6.);
        assert_eq!(scene.tiles.len(), 5);

        // Back to a moment, its chips wait below it.
        let mut again = scene.again(rig, &wrapped, &moments[..3], &Rough);
        again.begin(moments[3], 0., rig);
        play_for(&mut again, rig, &wrapped, 3.);
        let chips = again
            .actors
            .iter()
            .filter(|actor| matches!(actor.look, Look::Chip { .. }))
            .count();
        assert_eq!(chips, 2);
    }

    #[test]
    fn the_accent_is_the_top_color_made_readable() {
        let light = opaque(0xffd43bff);
        assert_eq!(accent(light), light);
        let dark = accent(opaque(0x1e3a8aff));
        assert!((dark.l - ACCENT_LIGHTNESS[1]).abs() < 1e-4);
        assert!(dark.s <= ACCENT_SATURATION + 1e-4);
    }

    #[test]
    fn rush_hours_read_as_spoken() {
        assert_eq!(hour_label(15), "3 pm");
        assert_eq!(hour_label(0), "12 am");
        assert_eq!(between_label(15), "between 3 and 4 pm");
        assert_eq!(between_label(11), "between 11 am and 12 pm");
        assert_eq!(between_label(23), "between 11 pm and 12 am");
    }

    #[test]
    fn thousands_are_grouped() {
        for (number, text) in [
            (0, "0"),
            (999, "999"),
            (1000, "1,000"),
            (1234567, "1,234,567"),
        ] {
            assert_eq!(grouped(number), text);
        }
    }

    #[test]
    fn an_opaque_color_is_written_without_its_alpha() {
        assert_eq!(hex_label(0xff00aaff), "#FF00AA");
        assert_eq!(hex_label(0xff00aa80), "#FF00AA80");
    }
}
