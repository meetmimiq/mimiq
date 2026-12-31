//! The outfits to pick from, side by side: Mimiq in small, in each of them.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{App, Div, FontWeight, Hsla, Pixels, Point, Stateful, canvas, div, prelude::*, px};
use state::{Form, Settings, Style};
use ui::{ActiveTheme, Metrics, Spring};

use super::poster::{OUTFITS, Setting};
use crate::companion::mini::Mini;
use crate::companion::motion;

const COUNT: usize = OUTFITS.len();
/// Automatic is a word: most days, it looks like nothing at all.
const WORD_CELL: f32 = 62.;
const WORD: f32 = 15.;
const CELL: f32 = 48.;
const INSET: f32 = 5.;
const MINI: f32 = 29.;

pub struct Outfits {
    /// In each outfit but the automatic one, their places counted from the row's corner.
    minis: [Mini; COUNT - 1],
    /// Where the row was last drawn.
    corner: Rc<Cell<Point<Pixels>>>,
    /// Where the knob is, in cells.
    knob: Spring,
}

impl Outfits {
    pub fn new(settings: &Settings, metrics: &Metrics) -> Self {
        let flat = settings.style() == Style::Flat;
        let mini = |i: usize| {
            let (wear, ..) = OUTFITS[i + 1];
            let middle = [
                INSET + left(i as f32 + 1.) + CELL / 2.,
                f32::from(metrics.control) / 2.,
            ];
            Mini::new(settings.form(), flat, wear, middle, px(MINI), metrics)
        };
        Self {
            minis: std::array::from_fn(mini),
            corner: Rc::default(),
            knob: Spring::new(place(settings), motion::SLIDE),
        }
    }

    /// The one at `i` was picked.
    pub fn picked(&mut self, i: usize) {
        if let Some(mini) = i.checked_sub(1).and_then(|i| self.minis.get_mut(i)) {
            mini.hop();
        }
    }

    /// They are on `form`.
    pub fn step(&mut self, settings: &Settings, form: Form, cursor: Point<Pixels>, dt: f32) {
        self.knob.to(place(settings));
        self.knob.step(dt);
        let cursor = cursor - self.corner.get();
        for mini in &mut self.minis {
            mini.flatten(settings.style() == Style::Flat);
            mini.form(form);
            mini.advance(cursor, dt);
        }
    }

    /// Them, lit by `halo`, `cell` being what catches the clicks on each.
    pub fn row(&self, halo: Hsla, cx: &App, cell: impl Fn(usize) -> Stateful<Div>) -> Div {
        let theme = cx.theme();
        let colors = theme.colors;
        let at = self.knob.value();
        let knob = div()
            .absolute()
            .top_0()
            .bottom_0()
            .left(px(left(at)))
            .when(!self.knob.is_at_rest(), |knob| knob.pixel_snap(false))
            .w(px(width(at)))
            .rounded_full()
            .bg(colors.knob);
        // How much of the knob is behind the word.
        let covered = (1. - at).clamp(0., 1.);
        let word = colors
            .control_text
            .blend(colors.control_on_text.opacity(covered));
        let cells = OUTFITS.iter().enumerate().map(|(i, (_, _, text))| {
            cell(i)
                .flex()
                .items_center()
                .justify_center()
                .w(px(width(i as f32)))
                .h_full()
                .rounded_full()
                .when(i == 0, |cell| {
                    cell.text_size(px(WORD))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(word)
                        .when(self.knob.target() > 0., |cell| {
                            cell.hover(|cell| cell.text_color(colors.knob))
                        })
                        .child(*text)
                })
        });
        let figures = self.minis.each_ref().map(|mini| mini.figure(halo, &colors));
        let corner = self.corner.clone();
        let minis = canvas(
            move |bounds, _, _| corner.set(bounds.origin),
            move |bounds, (), window, _| {
                let corner = [bounds.origin.x, bounds.origin.y].map(f32::from);
                for figure in figures {
                    let figure = figure.moved(corner);
                    figure.paint_body(window);
                    figure.paint_eyes(window);
                }
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();
        div()
            .relative()
            .flex_none()
            .h(theme.metrics.control)
            .p(px(INSET))
            .rounded_full()
            .bg(colors.control)
            .child(div().relative().flex().h_full().child(knob).children(cells))
            .child(minis)
    }
}

/// Where a cell starts, even between two of them, and how wide it is.
fn left(at: f32) -> f32 {
    if at < 1. {
        at * WORD_CELL
    } else {
        WORD_CELL + (at - 1.) * CELL
    }
}

fn width(at: f32) -> f32 {
    WORD_CELL + (CELL - WORD_CELL) * at.clamp(0., 1.)
}

fn place(settings: &Settings) -> f32 {
    Setting::Outfit.chosen(settings).unwrap_or_default() as f32
}
