//! The installer's window, and the uninstaller's: Mimiq in front of a word, and a button that fills
//! up as it installs, or empties as it leaves.

use std::path::PathBuf;
use std::time::Instant;

use gpui::{
    App, AppContext, Bounds, Context, Div, Font, FontWeight, IntoElement, LetterSpacing,
    ParentElement, Render, SharedString, Size, SpringConfig, Styled, TextAlign, TextRenderingMode,
    TextRun, TitlebarOptions, Window, WindowBackgroundAppearance, WindowBounds, WindowControlArea,
    WindowKind, WindowOptions, canvas, div, font, point, prelude::*, px, size,
};
use sound::{Sound, play, play_note};
use state::{Form, Style, Wear};
use ui::{ActiveTheme, Spring, Theme, switch};

use crate::companion::motion;
use crate::companion::offer::filled_pill;
use crate::companion::stage::Stage;

const WINDOW: Size<f32> = Size {
    width: 470.,
    height: 388.,
};
const MAX_FRAME: f32 = 0.05;

const SIDE: f32 = 128.;
const FEET: [f32; 2] = [WINDOW.width / 2., 250.];

// Its name, behind it.
const WORD_TOP: f32 = 34.;
const WORD_SIZE: f32 = 142.;
const WORD_TIGHT: f32 = -0.045;
/// How much of the text's color it has.
const WORD_SHOWN: f32 = 0.085;
const WORD_RISING: SpringConfig = SpringConfig::new(300., 21., 1.);
const WORD_RISES_BY: f32 = 40.;

const PILL_TOP: f32 = 286.;
const PILL_HEIGHT: f32 = 42.;
const PILL_TEXT: f32 = 16.;
const SWITCH_TOP: f32 = 342.;
const FULL: f32 = 0.995;
/// As far as it gets before it is known to be done.
const WAITS_AT: f32 = 0.88;

// It follows how full the button is.
const LOOK_AT_ENDS: [f32; 2] = [-0.7, 0.7];
const LOOK_DOWN: f32 = 0.95;

const CLOSE: Size<f32> = Size {
    width: 46.,
    height: 36.,
};
const CLOSE_FONT: &str = "Segoe Fluent Icons";
const CLOSE_GLYPH: &str = "\u{E8BB}";
const CLOSE_GLYPH_SIZE: f32 = 10.;

/// What the window is for.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Job {
    /// Runs this installer.
    Install(PathBuf),
    /// Runs this uninstaller, for the app in this folder.
    Uninstall {
        folder: PathBuf,
        uninstaller: PathBuf,
    },
}

impl Job {
    fn title(&self) -> &'static str {
        match self {
            Self::Install(_) => "Mimiq Setup",
            Self::Uninstall { .. } => "Uninstall Mimiq",
        }
    }

    fn option(&self) -> &'static str {
        match self {
            Self::Install(_) => "Start with Windows",
            Self::Uninstall { .. } => "Delete my clips and settings too",
        }
    }

    fn word(&self, step: Step) -> &'static str {
        match (self, step) {
            (_, Step::Failed) => "oops",
            (_, Step::Sure) => "sure?",
            (Self::Install(_), Step::Asking | Step::Working) => "mimiq",
            (Self::Install(_), Step::Done) => "hello!",
            (Self::Uninstall { .. }, Step::Asking | Step::Working) => "bye?",
            (Self::Uninstall { .. }, Step::Done) => "bye!",
        }
    }

    fn button(&self, step: Step) -> &'static str {
        match (self, step) {
            (_, Step::Failed) => "Try again",
            (_, Step::Sure) => "Delete for good",
            (Self::Install(_), Step::Asking) => "Install",
            (Self::Install(_), Step::Working) => "Installing…",
            (Self::Install(_), Step::Done) => "Open Mimiq",
            (Self::Uninstall { .. }, Step::Asking) => "Uninstall",
            (Self::Uninstall { .. }, Step::Working) => "Uninstalling…",
            (Self::Uninstall { .. }, Step::Done) => "Close",
        }
    }

    /// How full the button is as it starts, and once it is done.
    fn filling(&self) -> [f32; 2] {
        match self {
            Self::Install(_) => [0., 1.],
            Self::Uninstall { .. } => [1., 0.],
        }
    }

    /// Whether it worked. `option` is on or off.
    fn run(&self, option: bool) -> bool {
        match self {
            Self::Install(installer) => platform::set_up(installer, option),
            Self::Uninstall {
                folder,
                uninstaller,
            } => platform::uninstall(uninstaller, folder, option),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Step {
    Asking,
    /// Asked again before the clips are deleted.
    Sure,
    Working,
    Failed,
    Done,
}

impl Step {
    fn button_width(self) -> f32 {
        match self {
            Self::Working => 210.,
            Self::Sure => 176.,
            _ => 150.,
        }
    }

    /// Too late to choose once it works.
    fn has_option(self) -> bool {
        matches!(self, Self::Asking | Self::Sure | Self::Failed)
    }
}

/// Opens the window: the app quits once it is closed, or fails if it can't be opened, for the
/// installer or the uninstaller to do without it.
pub fn open(job: Job, cx: &mut App) {
    cx.on_window_closed(|cx, _| cx.quit()).detach();
    let bounds = Bounds::centered(None, size(px(WINDOW.width), px(WINDOW.height)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some(job.title().into()),
            appears_transparent: true,
            ..Default::default()
        }),
        focus: true,
        show: true,
        kind: WindowKind::Normal,
        is_resizable: false,
        window_background: WindowBackgroundAppearance::Opaque,
        ..Default::default()
    };
    let window = cx.open_window(options, move |window, cx| {
        platform::set_window_icon(window);
        cx.new(|cx| Setup::new(job, cx.theme()))
    });
    cx.spawn(async move |_| {
        if let Err(error) = window.await {
            eprintln!("mimiq: the installer's window could not open ({error:#})");
            std::process::exit(1);
        }
    })
    .detach();
}

struct Setup {
    job: Job,
    step: Step,
    /// The job is done: the button goes to its end.
    worked: bool,
    option: bool,
    stage: Stage,
    /// From 0 to 1 as the word stands up.
    risen: Spring,
    width: Spring,
    fill: Spring,
    last_frame: Instant,
}

impl Setup {
    fn new(job: Job, theme: &Theme) -> Self {
        let option = match job {
            // Installed again, it is as it was.
            Job::Install(_) => {
                platform::installed_app().is_none_or(|app| platform::starts_at_sign_in(&app))
            }
            Job::Uninstall { .. } => false,
        };
        let mut stage = Stage::new(
            SIDE,
            FEET,
            &theme.metrics,
            Style::default(),
            Form::default(),
            Wear::default(),
            theme.colors.body_halo.opacity(1.),
        );
        stage.poke();
        play(Sound::Notice);
        Self {
            job,
            step: Step::Asking,
            worked: false,
            option,
            stage,
            risen: Spring::new(1., WORD_RISING),
            width: Spring::new(Step::Asking.button_width(), motion::STRETCH),
            fill: Spring::new(0., motion::FILL),
            last_frame: Instant::now(),
        }
    }

    fn go_to(&mut self, step: Step) {
        if self.job.word(step) != self.job.word(self.step) {
            self.risen.jump(0.);
            self.risen.to(1.);
        }
        self.width.to(step.button_width());
        self.step = step;
    }

    fn click(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.step {
            _ if self.asks_again() => {
                self.go_to(Step::Sure);
                self.stage.doubt();
                play(Sound::UhOh);
            }
            Step::Asking | Step::Sure | Step::Failed => self.work(cx),
            Step::Working => {}
            Step::Done => match self.job {
                Job::Install(_) if !platform::launch_installed() => self.fail(),
                _ => window.remove_window(),
            },
        }
        cx.notify();
    }

    fn deletes_clips(&self) -> bool {
        self.option && matches!(self.job, Job::Uninstall { .. })
    }

    fn asks_again(&self) -> bool {
        matches!(self.step, Step::Asking | Step::Failed) && self.deletes_clips()
    }

    fn work(&mut self, cx: &mut Context<Self>) {
        self.go_to(Step::Working);
        self.stage.listen(false);
        self.stage.squash();
        play_note(Sound::Choose, 0);
        let [from, to] = self.job.filling();
        self.fill.jump(from);
        self.fill.to(from + (to - from) * WAITS_AT);
        let (job, option) = (self.job.clone(), self.option);
        let work = cx
            .background_executor()
            .spawn(async move { job.run(option) });
        cx.spawn(async move |this, cx| {
            let worked = work.await;
            let _ = this.update(cx, |this, cx| {
                if worked {
                    this.worked = true;
                    this.fill.to(to);
                } else {
                    this.fail();
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn fail(&mut self) {
        self.worked = false;
        self.go_to(Step::Failed);
        self.stage.doubt();
        play(Sound::UhOh);
    }

    fn finish(&mut self) {
        self.go_to(Step::Done);
        match self.job {
            Job::Install(_) => {
                self.stage.rejoice();
                play(Sound::Hello);
            }
            // Its light goes out.
            Job::Uninstall { .. } => {
                self.stage.turn_off();
                play(Sound::Yawn);
            }
        }
    }

    fn choose(&mut self, on: bool) {
        self.option = on;
        if self.step == Step::Sure {
            self.go_to(Step::Asking);
        }
        if self.deletes_clips() {
            self.stage.doubt();
        } else {
            self.stage.listen(false);
            self.stage.squash();
        }
        play_note(Sound::Choose, i32::from(on));
    }

    fn step(&mut self, window: &Window) {
        let now = Instant::now();
        let dt = (now - self.last_frame).as_secs_f32().min(MAX_FRAME);
        self.last_frame = now;
        for spring in [&mut self.risen, &mut self.width, &mut self.fill] {
            spring.step(dt);
        }
        if self.step == Step::Working {
            let [left, right] = LOOK_AT_ENDS;
            let fill = self.fill.value().clamp(0., 1.);
            self.stage
                .look(Some([left + (right - left) * fill, LOOK_DOWN]));
            let [from, to] = self.job.filling();
            if self.worked && (fill - from) / (to - from) >= FULL {
                self.finish();
            }
        }
        self.stage.advance(window.mouse_position(), dt);
    }

    fn word(&self, window: &Window, cx: &App) -> Div {
        let theme = cx.theme();
        let word: SharedString = self.job.word(self.step).into();
        let run = TextRun {
            len: word.len(),
            font: Font {
                weight: FontWeight::BOLD,
                letter_spacing: LetterSpacing(WORD_TIGHT),
                ..font(theme.font_family)
            },
            color: theme
                .colors
                .body
                .blend(theme.colors.text.opacity(WORD_SHOWN)),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let line = window
            .text_system()
            .shape_line(word, px(WORD_SIZE), &[run], None);
        // The last letter is brought closer too, to nothing.
        let width = line.width() - px(WORD_TIGHT * WORD_SIZE);
        let risen = self.risen.value();
        div()
            .absolute()
            .top(px(WORD_TOP))
            .left((px(WINDOW.width) - width) / 2.)
            .w(width)
            .h(px(WORD_SIZE))
            .when(!self.risen.is_at_rest(), |word| {
                word.opacity(risen.clamp(0., 1.))
                    .layer_translate(point(px(0.), px((1. - risen) * WORD_RISES_BY)))
            })
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, cx| {
                        // Windows draws nothing of letters this big in ClearType.
                        let mode = cx.text_rendering_mode();
                        cx.set_text_rendering_mode(TextRenderingMode::Grayscale);
                        let _ = line.paint(
                            bounds.origin,
                            px(WORD_SIZE),
                            TextAlign::Left,
                            None,
                            window,
                            cx,
                        );
                        cx.set_text_rendering_mode(mode);
                    },
                )
                .size_full(),
            )
    }

    fn button(&self, cx: &Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors;
        let working = self.step == Step::Working;
        let width = self.width.value();
        let label: SharedString = self.job.button(self.step).into();
        div()
            .id("button")
            .absolute()
            .top(px(PILL_TOP))
            .left(px((WINDOW.width - width) / 2.))
            .w(px(width))
            .h(px(PILL_HEIGHT))
            .when(!self.width.is_at_rest(), |pill| pill.pixel_snap(false))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .text_size(px(PILL_TEXT))
            .font_weight(FontWeight::MEDIUM)
            .whitespace_nowrap()
            .map(|pill| {
                if working {
                    let filled = [0., self.fill.value()];
                    pill.bg(colors.control)
                        .child(label.clone())
                        .children(filled_pill([width, PILL_HEIGHT], filled, label, &colors))
                } else {
                    pill.bg(colors.control_on)
                        .text_color(colors.control_on_text)
                        .cursor_pointer()
                        .hover(|pill| pill.bg(colors.knob))
                        .on_click(cx.listener(|this, _, window, cx| this.click(window, cx)))
                        .child(label)
                }
            })
    }

    fn option(&self, cx: &Context<Self>) -> Div {
        let this = cx.entity().downgrade();
        let toggle = switch(
            "option",
            self.job.option(),
            self.option,
            cx,
            move |on, _, cx| {
                let _ = this.update(cx, |this, cx| {
                    this.choose(on);
                    cx.notify();
                });
            },
        );
        div()
            .absolute()
            .top(px(SWITCH_TOP))
            .left_0()
            .right_0()
            .flex()
            .justify_center()
            .child(toggle)
    }
}

impl Render for Setup {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.step(window);
        // Mimiq breathes, blinks and follows the cursor.
        window.request_animation_frame();
        let theme = *cx.theme();
        let colors = theme.colors;
        let mimiq = div()
            .id("mimiq")
            .absolute()
            .left(px(FEET[0] - SIDE / 2.))
            .top(px(FEET[1] - SIDE))
            .size(px(SIDE))
            .cursor_pointer()
            .on_click(cx.listener(|this, _, _, _| {
                this.stage.poke();
                play(Sound::Hop);
            }));
        let drag = div()
            .id("drag")
            .window_control_area(WindowControlArea::Drag)
            .absolute()
            .top_0()
            .left_0()
            .right(px(CLOSE.width))
            .h(px(CLOSE.height));
        let close = div()
            .id("close")
            .window_control_area(WindowControlArea::Close)
            .absolute()
            .top_0()
            .right_0()
            .w(px(CLOSE.width))
            .h(px(CLOSE.height))
            .flex()
            .items_center()
            .justify_center()
            .font_family(CLOSE_FONT)
            .text_size(px(CLOSE_GLYPH_SIZE))
            .text_color(colors.pill_text)
            .hover(|close| {
                close
                    .bg(colors.close_hover)
                    .text_color(colors.close_hover_text)
            })
            .child(CLOSE_GLYPH);
        div()
            .size_full()
            .relative()
            .overflow_hidden()
            .bg(colors.body)
            .font_family(theme.font_family)
            .text_color(colors.text)
            .child(self.word(window, cx))
            .child(self.stage.body(cx))
            .child(mimiq)
            .child(self.button(cx))
            .when(self.step.has_option(), |setup| setup.child(self.option(cx)))
            .child(drag)
            .child(close)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEPS: [Step; 5] = [
        Step::Asking,
        Step::Sure,
        Step::Working,
        Step::Failed,
        Step::Done,
    ];

    fn uninstall() -> Job {
        Job::Uninstall {
            folder: "app".into(),
            uninstaller: "no such uninstaller".into(),
        }
    }

    #[test]
    fn every_step_says_something_else() {
        for job in [Job::Install("setup".into()), uninstall()] {
            let mut said: Vec<_> = STEPS.map(|step| job.button(step)).into();
            said.sort_unstable();
            said.dedup();
            assert_eq!(said.len(), STEPS.len(), "{job:?}");
        }
    }

    #[test]
    fn the_clips_are_only_deleted_if_asked_twice() {
        let mut setup = Setup::new(uninstall(), &Theme::dark());
        assert!(!setup.option && !setup.asks_again());
        setup.choose(true);
        for step in [Step::Asking, Step::Failed] {
            setup.go_to(step);
            assert!(setup.asks_again());
        }
        setup.go_to(Step::Sure);
        assert!(!setup.asks_again());
        setup.choose(false);
        assert_eq!(setup.step, Step::Asking);
        assert!(!setup.deletes_clips());
    }

    #[test]
    fn installing_never_deletes_clips() {
        let mut setup = Setup::new(Job::Install("setup".into()), &Theme::dark());
        for on in [true, false] {
            setup.choose(on);
            assert!(!setup.deletes_clips() && !setup.asks_again());
        }
    }
}
