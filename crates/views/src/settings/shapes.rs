//! The shapes to pick from, side by side: Mimiq in small, in each of them.

use gpui::{App, Div, Hsla, Pixels, Point, canvas, div, prelude::*, px};
use state::{Form, Settings, Style};
use ui::{ActiveTheme, Metrics, Spring};

use crate::companion::mini::Mini;
use crate::companion::motion;

const COUNT: usize = Form::ALL.len();
const CELL: f32 = 48.;
const INSET: f32 = 5.;
const MINI: f32 = 29.;

pub struct Shapes {
    minis: [Mini; COUNT],
    /// Where the knob is, in cells.
    knob: Spring,
}

impl Shapes {
    /// Their middle is at `middle`.
    pub fn new([x, y]: [f32; 2], settings: &Settings, metrics: &Metrics) -> Self {
        let flat = settings.style() == Style::Flat;
        let mini = |i: usize| {
            let x = x + (i as f32 - (COUNT - 1) as f32 / 2.) * CELL;
            Mini::new(Form::ALL[i], flat, [x, y], px(MINI), metrics)
        };
        Self {
            minis: std::array::from_fn(mini),
            knob: Spring::new(place(settings), motion::SLIDE),
        }
    }

    /// The one at `i` was picked.
    pub fn picked(&mut self, i: usize) {
        self.minis[i].hop();
    }

    pub fn step(&mut self, settings: &Settings, cursor: Point<Pixels>, dt: f32) {
        self.knob.to(place(settings));
        self.knob.step(dt);
        for mini in &mut self.minis {
            mini.flatten(settings.style() == Style::Flat);
            mini.advance(cursor, dt);
        }
    }

    /// What they stand on, `cell` being what catches the clicks on each.
    pub fn row<E: IntoElement>(&self, cx: &App, cell: impl Fn(usize) -> E) -> Div {
        let theme = cx.theme();
        let knob = div()
            .absolute()
            .top_0()
            .bottom_0()
            .left(px(self.knob.value() * CELL))
            .when(!self.knob.is_at_rest(), |knob| knob.pixel_snap(false))
            .w(px(CELL))
            .rounded_full()
            .bg(theme.colors.knob);
        let cells = (0..COUNT).map(|i| div().w(px(CELL)).h_full().child(cell(i)));
        div()
            .flex_none()
            .h(theme.metrics.control)
            .p(px(INSET))
            .rounded_full()
            .bg(theme.colors.control)
            .child(div().relative().flex().h_full().child(knob).children(cells))
    }

    /// Them, lit by `halo`.
    pub fn draw(&self, halo: Hsla, cx: &App) -> impl IntoElement {
        let colors = cx.theme().colors;
        let figures = self.minis.each_ref().map(|mini| mini.figure(halo, &colors));
        canvas(
            |_, _, _| (),
            move |_, _, window, _| {
                for figure in &figures {
                    figure.paint_body(window);
                    figure.paint_eyes(window);
                }
            },
        )
        .absolute()
        .size_full()
    }
}

fn place(settings: &Settings) -> f32 {
    let place = Form::ALL.iter().position(|form| *form == settings.form());
    place.unwrap_or_default() as f32
}
