//! The settings window: a regular window, opened from the panel's cog or the tray icon. Each
//! setting is a poster, a giant word that says what is chosen, lit by Mimiq, who acts it out.

mod about;
mod outfits;
mod poster;
mod sheet;
mod turntable;
mod voice;

use std::ffi::OsStr;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, AppContext, Bounds, Context, DispatchPhase, Div, Entity, FontWeight, Global,
    IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels,
    Point, Render, SharedString, Styled, Task, TitlebarOptions, Window, WindowBackgroundAppearance,
    WindowBounds, WindowControlArea, WindowHandle, WindowKind, WindowOptions, canvas, div,
    prelude::*, px,
};
use platform::{Overlay, Shortcut};
use sound::{Sound, play, play_note, play_run};
use state::{Clips, Form, Presence, Settings, Style, Updates, Version, Wear};
use ui::{ActiveTheme, Spring, button, segmented};

use crate::companion::motion;
use crate::companion::stage::{self, Stage};
use about::{Progress, SOURCE, Said};
use outfits::Outfits;
use poster::{Poster, Setting, history_period};
use sheet::Sheet;
use turntable::Turntable;
use voice::{Handle, Voice};

/// In the taskbar and Alt+Tab.
const WINDOW_TITLE: &str = "Mimiq settings";
/// In the window's own title bar.
const TITLE: &str = "Settings";
const TITLE_SIZE: f32 = 13.;
/// Windows' own caption buttons are this wide.
const CAPTION_BUTTON: f32 = 46.;
/// Windows 11's icon font, which its own caption buttons use.
const CAPTION_FONT: &str = "Segoe Fluent Icons";
const CAPTION_GLYPH_SIZE: f32 = 10.;
const MINIMIZE_GLYPH: &str = "\u{E921}";
const CLOSE_GLYPH: &str = "\u{E8BB}";
const PADDING: f32 = 26.;
/// A longer frame (the window was hidden) is cut, so nothing leaps.
const MAX_FRAME: f32 = 0.05;

/// Where Mimiq stands.
const FEET: [f32; 2] = [452., 412.];

// The list of the posters: two eyes slide next to the current one, which makes room for them.
const LIST_TOP: f32 = 96.;
const LIST_ITEM: f32 = 38.;
const LIST_TEXT: f32 = 19.;
const LIST_SHIFT: f32 = 24.;
const LIST_FAINT: f32 = 0.42;
const LIST_HOVER: f32 = 0.8;
const MARKER_EYE: f32 = 7.2;
const MARKER_GAP: f32 = 1.8;
/// After About, when there is a newer one.
const NEWS_DOT: f32 = 7.;
const NEWS_DOT_GAP: f32 = 8.;

// Under the list, on the note's line. It can be clicked a little around its words.
const QUIT: &str = "Quit Mimiq";
const QUIT_TOP: f32 = 504.;
const QUIT_HEIGHT: f32 = 30.;
const QUIT_REACH: f32 = 10.;
/// Its hum is under every poster's.
const QUIT_NOTE: i32 = -5;
/// Mimiq shuts its eyes, and is gone after this long.
const GOODBYE_FOR: Duration = Duration::from_millis(500);

// The controls, under it.
const DECK_LEFT: f32 = 164.;
const DECK_TOP: f32 = 452.;
const DECK_GAP: f32 = 8.;
const NOTE_TOP: f32 = 509.;
const NOTE_SIZE: f32 = 12.;
const NOTE_OPACITY: f32 = 0.5;

/// Between two posters, Mimiq's eyes are shut for this long, in seconds.
const DARK_FOR: f32 = 0.12;

/// Mimiq sings a note higher every 10%.
const VOLUME_NOTES: f32 = 10.;
const LOWEST_NOTE: i32 = -3;
/// The clear button asks again, then forgets it was clicked after this long.
const CONFIRM_FOR: Duration = Duration::from_secs(3);
/// A shorter memory leaves more time to read what it would delete.
const CONFIRM_PERIOD_FOR: Duration = Duration::from_secs(10);
/// Over the list, each poster hums its note.
const HUM: f32 = 0.6;
/// The longer it remembers, the more echoes: this far apart in ms, each this much quieter.
const ECHO_EVERY: f32 = 170.;
const ECHO_FADE: f32 = 0.72;

/// The settings window, while it is open.
#[derive(Clone, Copy)]
struct OpenSettings(WindowHandle<SettingsWindow>);

impl Global for OpenSettings {}

/// Opens the settings window, or brings it to the front.
pub fn open(cx: &mut App) {
    if let Some(OpenSettings(handle)) = cx.try_global::<OpenSettings>().copied()
        && handle
            .update(cx, |_, window, _| window.activate_window())
            .is_ok()
    {
        return;
    }
    let bounds = Bounds::centered(None, cx.theme().metrics.settings_window, cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        // The window draws its own title bar, the system's would clash with it.
        titlebar: Some(TitlebarOptions {
            title: Some(WINDOW_TITLE.into()),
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
        cx.new(|cx| SettingsWindow::new(window, cx))
    });
    cx.spawn(async move |cx| match window.await {
        Ok(handle) => cx.update(|cx| cx.set_global(OpenSettings(handle))),
        Err(error) => eprintln!("mimiq: the settings could not open ({error:#})"),
    })
    .detach();
}

pub struct SettingsWindow {
    settings: Entity<Settings>,
    clips: Entity<Clips>,
    updates: Entity<Updates>,
    progress: Progress,
    voice: Voice,
    /// Mimiq stands at the front of it, whatever the poster.
    table: Turntable,
    outfits: Outfits,
    poster: Poster,
    /// What was last picked on the look's poster: its word tells it.
    look: Setting,
    /// What the option hovered is called, when only a picture shows it.
    hovered: Option<&'static str>,
    /// Where the current poster's word is about to come from, below at 1 and above at -1, and in
    /// how long.
    arriving: Option<(f32, f32)>,
    sheet: Sheet,
    stage: Stage,
    /// Where the list's two eyes are, in items, and how much each item makes room for them.
    marker: Spring,
    shifts: [Spring; Poster::ALL.len()],
    /// The shortcut as last seen, and whether another one was awaited.
    shortcut: (Option<Shortcut>, bool),
    /// Clearing the history was asked once: the next click clears it.
    confirm_clear: Option<Task<()>>,
    /// The period that was chosen, and how many clips it deletes once confirmed.
    confirm_period: Option<(usize, usize, Task<()>)>,
    quitting: bool,
    last_frame: Instant,
}

impl SettingsWindow {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let settings = Settings::global(cx);
        let clips = Clips::global(cx);
        cx.observe(&settings, |this, _, cx| this.on_settings(cx))
            .detach();
        cx.observe(&clips, |_, _, cx| cx.notify()).detach();
        let updates = Updates::global(cx);
        cx.observe(&updates, |this, _, cx| this.on_updates(cx))
            .detach();
        cx.observe_window_activation(window, |this, window, cx| {
            if !window.is_window_active() {
                this.stop_recording(cx);
            }
        })
        .detach();
        cx.on_release(|this, cx| {
            this.stop_recording(cx);
            this.let_go(cx);
            if !this.quitting {
                play(Sound::Close);
            }
        })
        .detach();

        let poster = Poster::Style;
        let chosen = settings.read(cx);
        let metrics = cx.theme().metrics;
        let mut stage = Stage::new(
            stage::SIDE,
            FEET,
            &metrics,
            chosen.style(),
            chosen.form(),
            chosen.wear(),
            poster.color(),
        );
        stage.poke();
        play_note(Sound::Poster, poster.note());
        Self {
            shortcut: (chosen.shortcut(), chosen.is_recording_shortcut()),
            table: Turntable::new(chosen, &metrics, poster.color()),
            outfits: Outfits::new(chosen, &metrics),
            look: Setting::Shape,
            hovered: None,
            settings,
            clips,
            progress: Progress::new(updates.read(cx)),
            updates,
            voice: Voice::new(),
            poster,
            arriving: None,
            sheet: Sheet::new(poster),
            stage,
            marker: Spring::new(poster.index() as f32, motion::SLIDE),
            shifts: Poster::ALL.map(|other| Spring::new(f32::from(other == poster), motion::POP)),
            confirm_clear: None,
            confirm_period: None,
            quitting: false,
            last_frame: Instant::now(),
        }
    }

    fn show(&mut self, poster: Poster, cx: &mut Context<Self>) {
        if poster == self.poster || self.quitting {
            return;
        }
        self.stop_recording(cx);
        self.confirm_clear = None;
        self.confirm_period = None;
        self.hovered = None;
        self.table.close();
        for other in &mut self.table.others {
            other.shut();
        }
        let from = if poster.index() > self.poster.index() {
            1.
        } else {
            -1.
        };
        self.poster = poster;
        self.arriving = Some((from, DARK_FOR));
        self.sheet.leave(-from, poster);
        self.stage.shut();
        self.marker.to(poster.index() as f32);
        for (shift, other) in self.shifts.iter_mut().zip(Poster::ALL) {
            shift.to(f32::from(other == poster));
        }
        play_note(Sound::Poster, poster.note());
        cx.notify();
    }

    /// Mimiq opens its eyes: the light is back, and the poster's word comes in it.
    fn arrive(&mut self, from: f32, cx: &App) {
        match self.poster {
            Poster::Voice => self.voice.pour(),
            Poster::Look => {
                self.look = Setting::Shape;
                self.table.open();
                let wear = self.settings.read(cx).wear();
                for other in &mut self.table.others {
                    other.shine(self.poster.color());
                    other.wear(wear);
                }
            }
            _ => {}
        }
        self.sheet.enter(self.poster, self.word(cx), from);
        self.stage.shine(self.poster.color());
        self.act(cx);
        self.stage.watch(from);
    }

    /// Mimiq acts out what is chosen on the poster.
    fn act(&mut self, cx: &App) {
        let settings = self.settings.read(cx);
        match self.poster {
            Poster::Style => self.stage.style(settings.style()),
            Poster::Look => self.stage.wear(settings.wear()),
            Poster::Presence => self.stage.attend(settings.presence()),
            Poster::Sleep => self.stage.doze(settings.sleep_after().is_some()),
            Poster::Voice => self.stage.sing(settings.volume()),
            Poster::Shortcut => self.stage.listen(settings.is_recording_shortcut()),
            Poster::Startup => self.stage.hide(!settings.launch_at_startup()),
            Poster::Memory => self.stage.remember(settings.keep_history_days().is_none()),
            Poster::About => self.stage.listen(self.progress.said == Said::Checking),
        }
    }

    fn choose(&mut self, setting: Setting, i: usize, cx: &mut Context<Self>) {
        self.confirm_clear = None;
        self.confirm_period = None;
        if setting == Setting::Memory {
            let lost = self.clips.read(cx).lost_if_kept(history_period(i));
            if lost > 0 {
                self.ask_period(i, lost, cx);
                return;
            }
        }
        self.settings
            .update(cx, |settings, cx| setting.choose(i, settings, cx));
        if self.poster == Poster::Look {
            self.look = setting;
        }
        let settings = self.settings.read(cx);
        let mimiqs = std::iter::once(&mut self.stage).chain(&mut self.table.others);
        match setting {
            Setting::Style => mimiqs.for_each(|mimiq| mimiq.style(settings.style())),
            Setting::Outfit => {
                mimiqs.for_each(|mimiq| mimiq.wear(settings.wear()));
                self.outfits.picked(i);
            }
            Setting::Shape => {
                self.table.turn_to(Form::ALL[i]);
                self.table.bring_forward(&mut self.stage);
                self.hovered = None;
            }
            Setting::Presence | Setting::Sleep | Setting::Startup | Setting::Memory => {
                self.act(cx);
            }
        }
        self.stage.squash();
        play_note(Sound::Choose, i as i32);
        self.sound_out(setting, i, cx);
        cx.notify();
    }

    /// Nothing is deleted until `confirm_period`.
    fn ask_period(&mut self, i: usize, lost: usize, cx: &mut Context<Self>) {
        self.stage.doubt();
        play(Sound::UhOh);
        let forget_it = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(CONFIRM_PERIOD_FOR).await;
            let _ = this.update(cx, |this, cx| {
                this.confirm_period = None;
                this.act(cx);
                cx.notify();
            });
        });
        self.confirm_period = Some((i, lost, forget_it));
        cx.notify();
    }

    fn confirm_period(&mut self, cx: &mut Context<Self>) {
        let Some((i, ..)) = self.confirm_period.take() else {
            return;
        };
        self.settings
            .update(cx, |settings, cx| Setting::Memory.choose(i, settings, cx));
        self.stage.forget();
        play(Sound::Delete);
        cx.notify();
    }

    /// What was chosen has its own sound, over the knob's.
    fn sound_out(&self, setting: Setting, i: usize, cx: &App) {
        let settings = self.settings.read(cx);
        match setting {
            Setting::Style => play(match settings.style() {
                Style::Solid => Sound::Inflate,
                Style::Flat => Sound::Flatten,
            }),
            Setting::Shape => play(Sound::Pop),
            Setting::Outfit => play(match settings.wear() {
                Wear::Pumpkin => Sound::Boo,
                Wear::Sunglasses => Sound::Shades,
                Wear::Lights => Sound::Twinkle,
                Wear::Automatic | Wear::Nothing => Sound::Pop,
            }),
            Setting::Presence => play(match settings.presence() {
                Presence::Always => Sound::Sprout,
                Presence::OnCopy => Sound::Peek,
                Presence::Never => Sound::CardOut,
            }),
            // Else it yawns, then wakes.
            Setting::Sleep if settings.sleep_after().is_none() => play(Sound::Notice),
            Setting::Sleep => {}
            Setting::Startup => play(if settings.launch_at_startup() {
                Sound::Sprout
            } else {
                Sound::CardOut
            }),
            Setting::Memory => {
                let echoes = 0..=2 * i;
                play_run(
                    Sound::Remember,
                    echoes.map(|n| (n as f32 * ECHO_EVERY, 0, ECHO_FADE.powi(n as i32))),
                );
            }
        }
    }

    /// Clicked, Mimiq hops to the next option, or the next outfit.
    fn poke(&mut self, cx: &mut Context<Self>) {
        if self.table.was_turned() {
            return;
        }
        self.stage.poke();
        let setting = match self.poster {
            Poster::Look => Some(Setting::Outfit),
            // A stray click must not shorten its memory.
            Poster::Memory => None,
            poster => poster.setting(),
        };
        let Some(setting) = setting else {
            play(Sound::Hop);
            return;
        };
        let chosen = setting.chosen(self.settings.read(cx));
        let next = chosen.map_or(0, |chosen| (chosen + 1) % setting.options().len());
        self.choose(setting, next, cx);
    }

    fn grab(&mut self, handle: Handle, at: Point<Pixels>, cx: &mut Context<Self>) {
        self.voice.held = Some(handle);
        self.drag(at, cx);
    }

    fn drag(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        if self.table.drag(at.x.into()) {
            self.look = Setting::Shape;
            self.hovered = None;
            self.come_forward();
            cx.notify();
        }
        let Some(handle) = self.voice.held else {
            return;
        };
        let (before, volume) = (self.settings.read(cx).volume(), handle.volume_at(at));
        if volume == before {
            return;
        }
        self.settings
            .update(cx, |settings, cx| settings.set_volume(volume, cx));
        self.stage.sing(volume);
        let note = |volume: f32| (volume * VOLUME_NOTES).round() as i32;
        if note(volume) != note(before) {
            play_note(Sound::La, LOWEST_NOTE + note(volume));
        }
        cx.notify();
    }

    fn let_go(&mut self, cx: &mut App) {
        if self.voice.held.take().is_some() {
            self.settings
                .update(cx, |settings, cx| settings.save_volume(cx));
            // A sample at the new level.
            play(Sound::Copy);
        }
        if self.table.let_go() {
            self.come_forward();
            self.stage.squash();
            let form = self.table.form();
            self.settings.update(cx, |settings, cx| {
                if settings.form() != form {
                    settings.set_form(form, cx);
                }
            });
        }
    }

    /// The shape the turntable brought to its front, if it is another one, acts from now on.
    fn come_forward(&mut self) {
        if self.table.bring_forward(&mut self.stage) {
            play_note(Sound::Choose, self.table.chosen() as i32);
        }
    }

    /// Follows what is held, all over the window and out of it.
    fn follow_hand(&self, cx: &Context<Self>) -> impl IntoElement {
        let this = cx.entity();
        canvas(
            |_, _, _| (),
            move |_, _, window, _| {
                let moved = this.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase != DispatchPhase::Bubble {
                        return;
                    }
                    moved.update(cx, |this, cx| {
                        // Let go outside the window: no mouse up arrives.
                        if event.pressed_button == Some(MouseButton::Left) {
                            this.drag(event.position, cx);
                        } else {
                            this.let_go(cx);
                        }
                    });
                });
                window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                    if phase == DispatchPhase::Bubble {
                        this.update(cx, |this, cx| this.let_go(cx));
                    }
                });
            },
        )
        .absolute()
    }

    fn on_settings(&mut self, cx: &mut Context<Self>) {
        let settings = self.settings.read(cx);
        let now = (settings.shortcut(), settings.is_recording_shortcut());
        let (shortcut, recording) = std::mem::replace(&mut self.shortcut, now);
        if self.poster == Poster::Shortcut && now != (shortcut, recording) {
            self.stage.listen(now.1);
            if now.1 {
                play(Sound::Notice);
            } else if now.0 != shortcut {
                match now.0 {
                    Some(_) => {
                        self.stage.rejoice();
                        play(Sound::Keys);
                    }
                    None => play(Sound::Tick),
                }
            }
        }
        cx.notify();
    }

    /// Mimiq tells what became of the check, or of the update.
    fn on_updates(&mut self, cx: &mut Context<Self>) {
        let before = self.progress.follow(self.updates.read(cx));
        cx.notify();
        let Some(before) = before else {
            return;
        };
        // On its way in, it acts out what is new as it arrives.
        if self.poster != Poster::About || self.arriving.is_some() || self.quitting {
            return;
        }
        match self.progress.said {
            // The companion says it, out loud.
            Said::Ready if before == Said::Updating => self.stage.doubt(),
            Said::Ready => {
                self.stage.rejoice();
                play(Sound::Notice);
            }
            Said::UpToDate => {
                self.stage.rejoice();
                play(Sound::Pop);
            }
            Said::CheckFailed => {
                self.stage.doubt();
                play(Sound::UhOh);
            }
            Said::Checking => self.stage.listen(true),
            Said::Updating | Said::Unknown | Said::NotInstalled => self.stage.listen(false),
        }
    }

    /// Looks for a newer version, or installs the one that is there.
    fn update(&mut self, cx: &mut Context<Self>) {
        if !self.progress.said.can_act() {
            return;
        }
        self.stage.squash();
        if self.progress.said == Said::Ready {
            self.updates.update(cx, |updates, cx| updates.ask(cx));
        } else {
            play_note(Sound::Choose, 0);
            self.updates.update(cx, |updates, cx| updates.check(cx));
        }
    }

    fn open_link(&mut self, url: &str) {
        if platform::open(OsStr::new(url)) && self.progress.said != Said::Updating {
            self.stage.rejoice();
            play(Sound::Marvel);
        }
    }

    fn stop_recording(&self, cx: &mut App) {
        self.settings.update(cx, |settings, cx| {
            if settings.is_recording_shortcut() {
                settings.record_shortcut(false, cx);
            }
        });
    }

    fn clear_history(&mut self, cx: &mut Context<Self>) {
        if self.clips.read(cx).in_history() == 0 {
            return;
        }
        if self.confirm_clear.take().is_some() {
            self.clips.update(cx, |clips, cx| clips.clear_history(cx));
            self.stage.forget();
            play(Sound::Delete);
        } else {
            self.stage.doubt();
            play(Sound::UhOh);
            self.confirm_clear = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(CONFIRM_FOR).await;
                let _ = this.update(cx, |this, cx| {
                    this.confirm_clear = None;
                    this.act(cx);
                    cx.notify();
                });
            }));
        }
        cx.notify();
    }

    /// Mimiq shuts its eyes, the light goes out, and the app quits.
    fn quit(&mut self, cx: &mut Context<Self>) {
        if self.quitting {
            return;
        }
        self.quitting = true;
        self.stop_recording(cx);
        self.confirm_clear = None;
        self.confirm_period = None;
        self.arriving = None;
        self.stage.turn_off();
        for other in &mut self.table.others {
            other.turn_off();
        }
        play(Sound::Hush);
        // Closing the window meanwhile doesn't call it off.
        cx.spawn(async move |_, cx| {
            cx.background_executor().timer(GOODBYE_FOR).await;
            cx.update(|cx| cx.quit());
        })
        .detach();
        cx.notify();
    }

    /// The giant word: what is chosen, in short.
    fn word(&self, cx: &App) -> SharedString {
        let settings = self.settings.read(cx);
        match self.poster {
            Poster::Voice if settings.volume() > 0. => {
                format!("{}", (settings.volume() * 100.).round()).into()
            }
            Poster::Voice => "Shh".into(),
            Poster::Shortcut if settings.is_recording_shortcut() => "…".into(),
            Poster::Shortcut => match settings.shortcut() {
                Some(shortcut) => shortcut.to_string().replace(" + ", " ").into(),
                None => "None".into(),
            },
            Poster::About => {
                let newer = self.updates.read(cx).version();
                newer.unwrap_or_else(Version::of_app).to_string().into()
            }
            // It isn't saved before the hand lets go.
            Poster::Look if self.look == Setting::Shape => {
                self.look.options()[self.table.chosen()].word.into()
            }
            Poster::Style
            | Poster::Look
            | Poster::Presence
            | Poster::Sleep
            | Poster::Startup
            | Poster::Memory => {
                let setting = self.poster.setting().unwrap_or(self.look);
                match setting.chosen(settings) {
                    Some(chosen) => setting.options()[chosen].word.into(),
                    None => "?".into(),
                }
            }
        }
    }

    /// What the word leaves out.
    fn note(&self, cx: &App) -> &'static str {
        if let Some(name) = self.hovered {
            return name;
        }
        let settings = self.settings.read(cx);
        match self.poster {
            Poster::Style => "In 3D it turns its head, in 2D only its eyes move.",
            Poster::Look => match (self.look, settings.wear()) {
                (Setting::Outfit, Wear::Automatic) => {
                    "Dresses up for Halloween, Christmas and summer naps."
                }
                (Setting::Outfit, _) => "Until you choose another.",
                _ => "What it looks like when it is closed. Drag to turn it.",
            },
            Poster::Presence => match (settings.presence(), settings.shortcut()) {
                (Presence::Always, _) => "Stays above the taskbar while it is closed.",
                (Presence::OnCopy, Some(_)) => {
                    "Comes out when you copy. Open it with the shortcut, or its icon by the clock."
                }
                (Presence::OnCopy, None) => {
                    "Comes out when you copy. Open it with its icon by the clock."
                }
                (Presence::Never, Some(_)) => {
                    "Open it with the shortcut, or its icon by the clock."
                }
                (Presence::Never, None) => "Open it with its icon by the clock.",
            },
            Poster::Sleep => "How long before it falls asleep, left alone.",
            Poster::Voice => "How loud it is. Drag its voice, or the number.",
            Poster::Shortcut if settings.is_recording_shortcut() => {
                "With Win, Alt or Ctrl + Shift."
            }
            Poster::Shortcut => match settings.shortcut() {
                Some(Shortcut::WIN_V) => "Opens Mimiq in place of Windows' clipboard.",
                Some(_) => "Opens Mimiq from any app.",
                None => "Opens Mimiq from any app, once you choose one.",
            },
            Poster::Startup => "Start Mimiq when you sign in to Windows.",
            Poster::Memory if self.confirm_period.is_some() => {
                "Older clips would be deleted for good. Collections stay."
            }
            Poster::Memory => "How long clips are kept, since their last copy. Collections stay.",
            Poster::About => self.progress.note(),
        }
    }

    fn hover(&mut self, name: &'static str, hovered: bool, cx: &mut Context<Self>) {
        if hovered {
            self.hovered = Some(name);
        } else if self.hovered == Some(name) {
            self.hovered = None;
        }
        cx.notify();
    }

    /// Where the turntable is taken hold of, and the shapes that wait on it.
    fn turntable(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let title_bar = cx.theme().metrics.title_bar;
        let ground = div()
            .absolute()
            .left(px(DECK_LEFT))
            .right_0()
            .top(title_bar)
            .h(px(DECK_TOP) - title_bar)
            .cursor_ew_resize()
            .on_mouse_down(MouseButton::Left, take_hold(cx))
            .into_any_element();
        let waiting = self.table.waiting().map(|(i, bounds)| {
            let name = Setting::Shape.options()[i].label;
            div()
                .id(("shape", i))
                .absolute()
                .left(bounds.left())
                .top(bounds.top())
                .w(bounds.size.width)
                .h(bounds.size.height)
                .cursor_pointer()
                .occlude()
                .on_mouse_down(MouseButton::Left, take_hold(cx))
                .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                    let hovered = this.table.hover(Form::ALL[i], *hovered);
                    this.hover(name, hovered, cx);
                }))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if !this.table.was_turned() {
                        this.choose(Setting::Shape, i, cx);
                    }
                }))
                .into_any_element()
        });
        std::iter::once(ground).chain(waiting).collect()
    }

    fn deck(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let deck = div()
            .absolute()
            .left(px(DECK_LEFT))
            .right_0()
            .top(px(DECK_TOP))
            .flex()
            .justify_center()
            .gap(px(DECK_GAP));
        let settings = self.settings.read(cx);
        let (shortcut, recording) = (settings.shortcut(), settings.is_recording_shortcut());
        match self.poster {
            Poster::Voice => deck.child(self.voice.wave(cx).cursor_ew_resize().on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, _, cx| {
                    this.grab(Handle::Wave, event.position, cx);
                }),
            )),
            Poster::Shortcut => deck
                .when(recording && shortcut.is_some(), |deck| {
                    let turn_off = act_on(cx, |this, cx| {
                        this.settings
                            .update(cx, |settings, cx| settings.set_shortcut(None, cx));
                    });
                    deck.child(button("no-shortcut", "Turn off", cx, turn_off))
                })
                .child(button(
                    "shortcut",
                    match shortcut {
                        _ if recording => "Press the keys you want…",
                        Some(_) => "Change the shortcut",
                        None => "Choose a shortcut",
                    },
                    cx,
                    act_on(cx, move |this, cx| {
                        this.settings
                            .update(cx, |settings, cx| settings.record_shortcut(!recording, cx));
                    }),
                )),
            Poster::About => {
                let link = |id: &'static str, label: &'static str, url: String| {
                    let open = act_on(cx, move |this, _| this.open_link(&url));
                    button(id, label, cx, open)
                };
                deck.children(
                    self.progress
                        .button(self.updates.read(cx), Self::update, cx),
                )
                .child(link("news", "What's new", Version::of_app().notes()))
                .child(link("source", "GitHub", SOURCE.to_owned()))
            }
            Poster::Look => {
                let names = Setting::Outfit.options();
                deck.child(self.outfits.row(self.stage.halo(), cx, |i| {
                    let name = names[i].label;
                    div()
                        .id(("outfit", i))
                        .cursor_pointer()
                        .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                            this.hover(name, *hovered, cx);
                        }))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.choose(Setting::Outfit, i, cx);
                        }))
                }))
            }
            poster => {
                let Some(setting) = poster.setting() else {
                    return deck;
                };
                let chosen = setting.chosen(settings);
                let options: Vec<(Option<usize>, SharedString)> = setting
                    .options()
                    .into_iter()
                    .enumerate()
                    .map(|(i, option)| (Some(i), option.label.into()))
                    .collect();
                let this = cx.entity().downgrade();
                let choice = segmented(poster.name(), &options, chosen, window, cx, {
                    move |i, _, cx| {
                        let _ = this.update(cx, |this, cx| {
                            this.choose(setting, i.unwrap_or_default(), cx);
                        });
                    }
                });
                let deck = deck.child(choice);
                if let Some((_, lost, _)) = &self.confirm_period {
                    let label = format!("Delete {lost}?");
                    let confirm = act_on(cx, Self::confirm_period);
                    return deck.child(button("confirm-period", label, cx, confirm));
                }
                deck.when(poster == Poster::Memory, |deck| {
                    let label = match self.clips.read(cx).in_history() {
                        0 => "All clear".into(),
                        _ if self.confirm_clear.is_some() => "Sure?".into(),
                        count => format!("Clear {count}"),
                    };
                    let clear = act_on(cx, Self::clear_history);
                    deck.child(button("clear-history", label, cx, clear))
                })
            }
        }
    }

    fn list(&self, cx: &mut Context<Self>) -> Div {
        let text = cx.theme().colors.text;
        let eyes = [0., MARKER_EYE + MARKER_GAP].map(|x| {
            div()
                .absolute()
                .left(px(x))
                .size(px(MARKER_EYE))
                .rounded_full()
                .bg(text)
        });
        let marker = div()
            .absolute()
            .left_0()
            .top(px(
                self.marker.value() * LIST_ITEM + (LIST_ITEM - MARKER_EYE) / 2.
            ))
            .when(!self.marker.is_at_rest(), |marker| marker.pixel_snap(false))
            .children(eyes);
        let items = Poster::ALL
            .into_iter()
            .zip(&self.shifts)
            .map(|(poster, shift)| {
                let current = poster == self.poster;
                div()
                    .id(("poster", poster.index()))
                    .flex()
                    .items_center()
                    .h(px(LIST_ITEM))
                    .pl(px(LIST_SHIFT * shift.value()))
                    .when(!shift.is_at_rest(), |item| item.pixel_snap(false))
                    .text_color(text.opacity(if current { 1. } else { LIST_FAINT }))
                    .when(!current, |item| {
                        item.cursor_pointer()
                            .hover(|item| item.text_color(text.opacity(LIST_HOVER)))
                    })
                    .on_hover(cx.listener(move |this, hovered: &bool, _, _| {
                        if *hovered && poster != this.poster {
                            play_run(Sound::Hover, [(0., poster.note(), HUM)]);
                        }
                    }))
                    .on_click(cx.listener(move |this, _, _, cx| this.show(poster, cx)))
                    .child(poster.name())
                    .when(
                        poster == Poster::About && self.progress.said == Said::Ready,
                        |item| {
                            item.child(
                                div()
                                    .ml(px(NEWS_DOT_GAP))
                                    .size(px(NEWS_DOT))
                                    .rounded_full()
                                    .bg(text),
                            )
                        },
                    )
            });
        div()
            .absolute()
            .left(px(PADDING))
            .top(px(LIST_TOP))
            .flex()
            .flex_col()
            .items_start()
            .text_size(px(LIST_TEXT))
            .font_weight(FontWeight::SEMIBOLD)
            .child(marker)
            .children(items)
    }

    fn quit_button(&self, cx: &Context<Self>) -> impl IntoElement {
        let text = cx.theme().colors.text;
        div()
            .id("quit")
            .absolute()
            .left(px(PADDING - QUIT_REACH))
            .top(px(QUIT_TOP))
            .flex()
            .items_center()
            .h(px(QUIT_HEIGHT))
            .px(px(QUIT_REACH))
            .cursor_pointer()
            .text_size(px(TITLE_SIZE))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(text.opacity(LIST_FAINT))
            .hover(|button| button.text_color(text.opacity(LIST_HOVER)))
            .on_hover(cx.listener(|this, hovered: &bool, _, _| {
                if *hovered && !this.quitting {
                    play_run(Sound::Hover, [(0., QUIT_NOTE, HUM)]);
                }
            }))
            .on_click(cx.listener(|this, _, _, cx| this.quit(cx)))
            .child(QUIT)
    }

    fn step(&mut self, window: &Window, cx: &App) {
        let now = Instant::now();
        let dt = (now - self.last_frame).as_secs_f32().min(MAX_FRAME);
        self.last_frame = now;
        match self.arriving.take() {
            Some((from, dark_for)) if dark_for > dt => {
                self.arriving = Some((from, dark_for - dt));
            }
            Some((from, _)) => self.arrive(from, cx),
            // The numbers go by under the finger, they don't stand up one after the other.
            None => self.sheet.say(self.word(cx), self.poster == Poster::Voice),
        }
        self.sheet.step(dt);
        self.marker.step(dt);
        for shift in &mut self.shifts {
            shift.step(dt);
        }
        self.progress.step(dt);
        if self.poster == Poster::About
            && self.arriving.is_none()
            && self.progress.said == Said::Updating
        {
            self.stage.look_at_fill(self.progress.fill());
        }
        let cursor = window.mouse_position();
        self.stage.advance(cursor, dt);
        self.table.step(&mut self.stage, cursor, dt);
        let settings = self.settings.read(cx);
        self.voice.step(settings.volume(), self.stage.on_beat(), dt);
        self.outfits.step(settings, self.table.form(), cursor, dt);
    }
}

impl Render for SettingsWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.step(window, cx);
        // Mimiq breathes, blinks and follows the cursor.
        window.request_animation_frame();
        Overlay::draw_next();
        let theme = *cx.theme();
        let deck = self.deck(window, cx);
        let list = self.list(cx);
        let mimiq = div()
            .id("mimiq")
            .absolute()
            .left(px(FEET[0] - stage::SIDE / 2.))
            .top(px(FEET[1] - stage::SIDE))
            .size(px(stage::SIDE))
            .cursor_pointer()
            .occlude()
            .when(self.poster == Poster::Look, |mimiq| {
                mimiq.on_mouse_down(MouseButton::Left, take_hold(cx))
            })
            .on_click(cx.listener(|this, _, _, cx| this.poke(cx)));
        let number = div()
            .absolute()
            .left(px(DECK_LEFT))
            .right_0()
            .top(theme.metrics.title_bar)
            .h(px(FEET[1]) - theme.metrics.title_bar)
            .cursor_ns_resize()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, _, cx| {
                    this.grab(Handle::Number, event.position, cx);
                }),
            );
        let note = div()
            .absolute()
            .left(px(DECK_LEFT))
            .right_0()
            .top(px(NOTE_TOP))
            .flex()
            .justify_center()
            .text_size(px(NOTE_SIZE))
            .font_weight(FontWeight::MEDIUM)
            .text_color(theme.colors.text.opacity(NOTE_OPACITY))
            .child(self.note(cx));

        div()
            .size_full()
            .overflow_hidden()
            .bg(theme.colors.body)
            .font_family(theme.font_family)
            .text_color(theme.colors.text)
            .child(self.sheet.draw(self.stage.light(), &self.voice, window, cx))
            .when(self.poster == Poster::Voice, |poster| {
                poster.child(number).child(self.follow_hand(cx))
            })
            .when(self.table.is_shown(), |poster| {
                poster.child(self.table.marks(self.stage.light()))
            })
            .children(self.table.bodies(&self.stage, cx))
            .when(self.poster == Poster::Look, |poster| {
                poster
                    .children(self.turntable(cx))
                    .child(self.follow_hand(cx))
            })
            .child(mimiq)
            .child(list)
            .child(self.quit_button(cx))
            .child(deck)
            .child(note)
            .child(title_bar(cx))
    }
}

/// Pressed, the turntable follows the hand.
fn take_hold(
    cx: &Context<SettingsWindow>,
) -> impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static {
    cx.listener(|this, event: &MouseDownEvent, _, _| this.table.grab(event.position.x.into()))
}

/// A click that changes the window.
fn act_on(
    cx: &Context<SettingsWindow>,
    act: impl Fn(&mut SettingsWindow, &mut Context<SettingsWindow>) + 'static,
) -> impl Fn(&mut Window, &mut App) + 'static {
    let this = cx.entity().downgrade();
    move |_, cx| {
        let _ = this.update(cx, |this, cx| act(this, cx));
    }
}

/// The title, where the window is dragged from, and Windows' minimize and close buttons,
/// drawn as Windows draws them.
fn title_bar(cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let colors = theme.colors;
    let caption = |id: &'static str, area, glyph: &'static str, hover, hover_text| {
        div()
            .id(id)
            .window_control_area(area)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w(px(CAPTION_BUTTON))
            .h_full()
            .font_family(CAPTION_FONT)
            .text_size(px(CAPTION_GLYPH_SIZE))
            .hover(move |button| button.bg(hover).text_color(hover_text))
            .child(glyph)
    };
    div()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .flex()
        .h(theme.metrics.title_bar)
        .child(
            div()
                .id("title")
                .window_control_area(WindowControlArea::Drag)
                .flex()
                .flex_1()
                .items_center()
                .pl(px(PADDING))
                .text_size(px(TITLE_SIZE))
                .font_weight(FontWeight::SEMIBOLD)
                .child(TITLE),
        )
        .child(caption(
            "minimize",
            WindowControlArea::Min,
            MINIMIZE_GLYPH,
            colors.caption_hover,
            colors.text,
        ))
        .child(caption(
            "close",
            WindowControlArea::Close,
            CLOSE_GLYPH,
            colors.close_hover,
            colors.close_hover_text,
        ))
}
