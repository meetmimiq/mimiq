//! The year in review as one picture to share, drawn as an SVG in the show's own look: the panel's
//! black, the color copied the most as its accent. It is meant to be shown around: nothing of
//! what was copied is on it, but the colors.

use std::fmt::Write;

use gpui::{Hsla, Rgba};
use state::Wrapped;

use super::eye_shapes::EyeShape;
use super::filter::kind_label;
use super::rig::{CORNER, DESIGN, EYE_RADIUS, EYE_X, EYE_Y};
use super::wrapped::{MONTHS, accent, grouped, hex_label, opaque, per_day_label};
use super::wrapped_scene::{app_groups, twelve_hours};

const WIDTH: f32 = 1080.;
const HEIGHT: f32 = 1350.;
const MARGIN: f32 = 80.;
const COMPANION: f32 = 100.;
const BRAND_SIZE: f32 = 40.;
const LABEL_SIZE: f32 = 40.;
const LABEL_Y: f32 = 290.;
const FIGURE_SIZE: f32 = 200.;
const FIGURE_Y: f32 = 470.;
/// About as wide as a figure's glyphs are, set tight, for its size.
const FIGURE_GLYPH: f32 = 0.56;
const NOTE_SIZE: f32 = 36.;
const NOTE_Y: f32 = 540.;
// A pile of dots for each month, the busiest one lit.
const PILE: usize = 10;
const DOT_RADIUS: f32 = 8.;
const DOT_PITCH: f32 = 21.;
const DOTS_BASE: f32 = 784.;
const MONTH_Y: f32 = 840.;
const MONTH_SIZE: f32 = 28.;
const DIM: [f32; 2] = [0.28, 0.45];
// Tiles, two by two.
const TILES_TOP: f32 = 894.;
const TILE_GAP: f32 = 24.;
const TILE_HEIGHT: f32 = 170.;
const TILE_RADIUS: f32 = 40.;
const TILE_PADDING: f32 = 36.;
const TILE_LABEL: f32 = 30.;
const TILE_VALUE: f32 = 56.;
const TILE_SUFFIX: f32 = 34.;
const SHARES_HEIGHT: f32 = 10.;
const SHARES_GAP: f32 = 4.;
const SHARES_FADE: f32 = 0.15;
const HOURS_HEIGHT: f32 = 22.;
/// The other colors, small on the label's line, right of it.
const SWATCH_RADIUS: f32 = 13.;
const SWATCH_GAP: f32 = 8.;
const SWATCHES_Y: f32 = 45.;
/// Longer, a value would run out of its tile.
const VALUE_CHARS: usize = 13;
/// What shows on the color copied the most: the panel's black or its text.
const INK_MUTED: f32 = 0.6;

pub fn svg(wrapped: &Wrapped, colors: &ui::Colors) -> String {
    let [text, muted, body] = [colors.text, colors.text_muted, colors.body].map(hex);
    let top = wrapped.colors.first().map(|color| opaque(*color));
    let lit = hex(top.map_or(colors.text, accent));
    let dim = colors.text.opacity(DIM[usize::from(top.is_some())]);
    let mut svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{WIDTH}" height="{HEIGHT}" font-family="Outfit" font-weight="500" fill="{text}">
<defs>
<linearGradient id="border" x2="1" y2="1"><stop stop-color="#fff" stop-opacity=".32"/><stop offset="1" stop-color="#fff" stop-opacity=".07"/></linearGradient>
</defs>
<rect width="{WIDTH}" height="{HEIGHT}" fill="{body}"/>
"##
    );

    svg.push_str(&companion([MARGIN, MARGIN], &body, &hex(colors.eye)));
    let beside = MARGIN + COMPANION + 28.;
    let _ = write!(
        svg,
        r##"<text x="{beside}" y="{}" font-size="{BRAND_SIZE}" font-weight="600">Mimiq Wrapped</text>
<text x="{beside}" y="{}" font-size="{BRAND_SIZE}" fill="{muted}">{}</text>
"##,
        MARGIN + 42.,
        MARGIN + 92.,
        wrapped.year,
    );

    let copies = grouped(wrapped.copies);
    let room = WIDTH - 2. * MARGIN;
    let figure = FIGURE_SIZE.min(room / (copies.chars().count() as f32 * FIGURE_GLYPH));
    let best = wrapped.busiest_month().unwrap_or_default();
    let _ = write!(
        svg,
        r##"<text x="{MARGIN}" y="{LABEL_Y}" font-size="{LABEL_SIZE}" fill="{muted}">This year I copied</text>
<text x="{}" y="{FIGURE_Y}" font-size="{figure}" font-weight="600" letter-spacing="{}">{copies}</text>
<text x="{MARGIN}" y="{NOTE_Y}" font-size="{NOTE_SIZE}" fill="{muted}">{}, most of all in <tspan fill="{lit}">{}</tspan></text>
"##,
        MARGIN - 0.04 * figure,
        -0.045 * figure,
        per_day_label(wrapped.per_day),
        MONTHS[best],
    );

    let most = wrapped
        .months
        .iter()
        .copied()
        .max()
        .unwrap_or_default()
        .max(1);
    let pitch = room / 12.;
    for (month, copies) in wrapped.months.iter().enumerate() {
        let x = MARGIN + (month as f32 + 0.5) * pitch;
        let pile = match *copies {
            0 => 0,
            copies => ((copies as f32 / most as f32 * PILE as f32).round() as usize).max(1),
        };
        let fill = if month == best { lit.clone() } else { hex(dim) };
        let opacity = if month == best { 1. } else { dim.a };
        for j in 0..pile {
            let _ = writeln!(
                svg,
                r##"<circle cx="{x}" cy="{}" r="{DOT_RADIUS}" fill="{fill}" fill-opacity="{opacity}"/>"##,
                DOTS_BASE - j as f32 * DOT_PITCH,
            );
        }
        let _ = writeln!(
            svg,
            r##"<text x="{x}" y="{MONTH_Y}" font-size="{MONTH_SIZE}" fill="{muted}" text-anchor="middle">{}</text>"##,
            &MONTHS[month][..1],
        );
    }

    let mut tiles: Vec<Tile> = Vec::new();
    if let Some(app) = wrapped.apps.first() {
        tiles.push(Tile::Shares(
            "Top app",
            app.name.clone(),
            app_groups(wrapped),
        ));
    }
    if let Some((kind, _)) = wrapped.kinds.first() {
        let kinds = wrapped.kinds.iter().map(|(_, copies)| *copies).collect();
        tiles.push(Tile::Shares("Mostly", kind_label(*kind).to_owned(), kinds));
    }
    if let Some(rush) = wrapped.rush_hour() {
        tiles.push(Tile::Rush(rush));
    }
    if let Some(top) = top {
        tiles.push(Tile::Color(top));
    }
    let width = (room - TILE_GAP) / 2.;
    let count = tiles.len();
    for (i, tile) in tiles.into_iter().enumerate() {
        let x = MARGIN + (i % 2) as f32 * (width + TILE_GAP);
        let y = TILES_TOP + (i / 2) as f32 * (TILE_HEIGHT + TILE_GAP);
        // Alone on its row, a tile takes it whole.
        let width = if i == count - 1 && i % 2 == 0 {
            room
        } else {
            width
        };
        let ink = Ink {
            text: &text,
            muted: &muted,
            lit: &lit,
            dim,
        };
        tile.draw(&mut svg, [x, y, width], wrapped, &ink, colors);
    }
    svg.push_str("</svg>");
    svg
}

struct Ink<'a> {
    text: &'a str,
    muted: &'a str,
    lit: &'a str,
    dim: Hsla,
}

enum Tile {
    /// A label, a value, and a bar split into shares, the first one lit.
    Shares(&'static str, String, Vec<usize>),
    Rush(usize),
    Color(Hsla),
}

impl Tile {
    fn draw(
        &self,
        svg: &mut String,
        [x, y, width]: [f32; 3],
        wrapped: &Wrapped,
        ink: &Ink,
        colors: &ui::Colors,
    ) {
        let left = x + TILE_PADDING;
        let room = width - 2. * TILE_PADDING;
        let (fill, text, muted) = match self {
            Self::Color(top) => {
                let on = if super::mimic::is_light(*top) {
                    colors.body
                } else {
                    colors.text
                };
                (hex(*top), hex(on), hex(on.opacity(INK_MUTED)))
            }
            _ => (
                "#ffffff".to_owned(),
                ink.text.to_owned(),
                ink.muted.to_owned(),
            ),
        };
        let (fill_opacity, stroke_opacity) = match self {
            Self::Color(_) => (1., 0.),
            _ => (0.07, 0.06),
        };
        let label = match self {
            Self::Shares(label, ..) => *label,
            Self::Rush(_) => "Rush hour",
            Self::Color(_) => "Your color",
        };
        let _ = write!(
            svg,
            r##"<rect x="{x}" y="{y}" width="{width}" height="{TILE_HEIGHT}" rx="{TILE_RADIUS}" fill="{fill}" fill-opacity="{fill_opacity}" stroke="#fff" stroke-opacity="{stroke_opacity}" stroke-width="2"/>
<text x="{left}" y="{}" font-size="{TILE_LABEL}" fill="{muted}">{label}</text>
"##,
            y + 56.,
        );
        let value_y = y + 122.;
        match self {
            Self::Shares(_, value, shares) => {
                let _ = writeln!(
                    svg,
                    r##"<text x="{left}" y="{value_y}" font-size="{TILE_VALUE}" font-weight="600" letter-spacing="-2">{}</text>"##,
                    escaped(&shortened(value)),
                );
                let total = shares.iter().sum::<usize>().max(1) as f32;
                let room = room - SHARES_GAP * shares.len().saturating_sub(1) as f32;
                let mut at = left;
                for (i, share) in shares.iter().enumerate() {
                    let length = *share as f32 / total * room;
                    let (color, opacity) = if i == 0 {
                        (ink.lit.to_owned(), 1.)
                    } else {
                        (
                            hex(colors.chip_active),
                            (1. - i as f32 * SHARES_FADE) * 0.14,
                        )
                    };
                    let _ = writeln!(
                        svg,
                        r##"<rect x="{at}" y="{}" width="{length}" height="{SHARES_HEIGHT}" rx="{}" fill="{color}" fill-opacity="{opacity}"/>"##,
                        y + TILE_HEIGHT - 34.,
                        SHARES_HEIGHT / 2.,
                    );
                    at += length + SHARES_GAP;
                }
            }
            Self::Rush(rush) => {
                let (hour, half) = twelve_hours(*rush);
                let _ = writeln!(
                    svg,
                    r##"<text x="{left}" y="{value_y}" font-size="{TILE_VALUE}" font-weight="600" letter-spacing="-2">{hour}<tspan dx="10" font-size="{TILE_SUFFIX}" font-weight="500" letter-spacing="0" fill="{muted}">{half}</tspan></text>"##,
                );
                let most = wrapped.hours[*rush].max(1) as f32;
                let pitch = room / 24.;
                for (i, copies) in wrapped.hours.iter().enumerate() {
                    let height = (*copies as f32 / most * HOURS_HEIGHT).max(3.);
                    let (color, opacity) = if i == *rush {
                        (ink.lit.to_owned(), 1.)
                    } else {
                        (hex(ink.dim), ink.dim.a)
                    };
                    let _ = writeln!(
                        svg,
                        r##"<rect x="{}" y="{}" width="{}" height="{height}" rx="2" fill="{color}" fill-opacity="{opacity}"/>"##,
                        left + i as f32 * pitch,
                        y + TILE_HEIGHT - 24. - height,
                        pitch - 3.,
                    );
                }
            }
            Self::Color(_) => {
                let _ = writeln!(
                    svg,
                    r##"<text x="{left}" y="{value_y}" font-size="{TILE_VALUE}" font-weight="600" letter-spacing="-2" fill="{text}">{}</text>"##,
                    hex_label(wrapped.colors[0]),
                );
                let others = &wrapped.colors[1..wrapped.colors.len().min(5)];
                for (i, color) in others.iter().enumerate() {
                    let cx = x + width
                        - TILE_PADDING
                        - SWATCH_RADIUS
                        - (others.len() - 1 - i) as f32 * (SWATCH_RADIUS * 2. + SWATCH_GAP);
                    let _ = writeln!(
                        svg,
                        r##"<circle cx="{cx}" cy="{}" r="{SWATCH_RADIUS}" fill="{}" stroke="{text}" stroke-opacity=".25" stroke-width="2"/>"##,
                        y + SWATCHES_Y,
                        hex(opaque(*color)),
                    );
                }
            }
        }
    }
}

/// The compact companion, smiling, its top left corner at `at`.
fn companion([left, top]: [f32; 2], body: &str, eye: &str) -> String {
    let unit = COMPANION / DESIGN;
    let mut svg = format!(
        r##"<rect x="{left}" y="{top}" width="{COMPANION}" height="{COMPANION}" rx="{}" fill="{body}" stroke="url(#border)" stroke-width="2"/>
"##,
        CORNER * unit,
    );
    for eye_x in EYE_X {
        let centre = [
            left + (DESIGN + eye_x) * unit,
            top + (DESIGN + EYE_Y) * unit,
        ];
        let points: Vec<_> = EyeShape::Arch
            .contour()
            .iter()
            .map(|[x, y]| {
                let radius = EYE_RADIUS * unit;
                format!(
                    "{:.2},{:.2}",
                    centre[0] + x * radius,
                    centre[1] + y * radius
                )
            })
            .collect();
        let _ = writeln!(
            svg,
            r##"<polygon points="{}" fill="{eye}"/>"##,
            points.join(" ")
        );
    }
    svg
}

fn hex(color: Hsla) -> String {
    let Rgba { r, g, b, .. } = color.into();
    let [r, g, b] = [r, g, b].map(|channel| (channel * 255.).round() as u8);
    format!("#{r:02x}{g:02x}{b:02x}")
}

fn shortened(value: &str) -> String {
    if value.chars().count() <= VALUE_CHARS {
        return value.to_owned();
    }
    let short: String = value.chars().take(VALUE_CHARS - 1).collect();
    format!("{}…", short.trim_end())
}

fn escaped(value: &str) -> String {
    value
        .chars()
        .filter(|c| !c.is_control())
        .fold(String::new(), |mut escaped, c| {
            match c {
                '&' => escaped.push_str("&amp;"),
                '<' => escaped.push_str("&lt;"),
                '>' => escaped.push_str("&gt;"),
                c => escaped.push(c),
            }
            escaped
        })
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;
    use state::{Kind, WrappedApp};

    use super::*;

    #[test]
    fn the_card_is_drawn_whatever_the_apps_are_called() {
        let mut hours = [3; 24];
        hours[15] = 90;
        hours[9] = 60;
        let months = [
            620, 780, 1120, 960, 1040, 1180, 840, 560, 1260, 1380, 1290, 1450,
        ];
        let wrapped = Wrapped {
            year: 2026,
            copies: 12_480,
            pastes: 312,
            first_day: Some(date(2026, 3, 4)),
            per_day: 41,
            busiest_day: Some((date(2026, 10, 14), 212)),
            hours,
            months,
            kinds: vec![(Kind::Link, 6000), (Kind::Text, 4000), (Kind::Code, 2480)],
            apps: vec![
                WrappedApp {
                    name: "R&D <Tools> Professional".into(),
                    icon: None,
                    copies: 5000,
                },
                WrappedApp {
                    name: "Edge".into(),
                    icon: None,
                    copies: 3000,
                },
            ],
            most_used: None,
            colors: vec![0x4dabf7ff, 0xff4d6dff, 0xffd43bff, 0x51cf66ff, 0xcc5de8ff],
        };
        let svg = svg(&wrapped, &ui::Theme::dark().colors);
        let png = state::draw_svg(&svg, &ui::OUTFIT).expect("a valid card");
        // To look at it: MIMIQ_CARD=card.png cargo test -p views card
        if let Ok(path) = std::env::var("MIMIQ_CARD") {
            std::fs::write(path, png).unwrap();
        }
    }
}
