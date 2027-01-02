//! The user's settings: saved in the database, and applied by whoever observes them.

use futures::StreamExt;
use gpui::{App, AppContext, Context, Entity, EventEmitter, Global};
use platform::{Shortcut, ShortcutEvent, ShortcutKeys};
use storage::Store;

const VOLUME: &str = "volume";
const SLEEP_AFTER: &str = "sleep_after";
const KEEP_HISTORY_DAYS: &str = "keep_history_days";
const CLIPS_VIEW: &str = "clips_view";
const GRID: &str = "grid";
const LIST: &str = "list";
const STYLE: &str = "style";
const SOLID: &str = "3d";
const FLAT: &str = "2d";
const FORM: &str = "shape";
const OUTFIT: &str = "outfit";
const PRESENCE: &str = "presence";
const PLACE: &str = "place";
const SHORTCUT: &str = "shortcut";
const NO_SHORTCUT: &str = "none";
const FOREVER: &str = "forever";
const NEVER: &str = "never";

/// How the panel lays its clips out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ClipsView {
    /// One under the other.
    #[default]
    List,
    /// Cards side by side, their content shown larger.
    Grid,
}

/// How the companion is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Style {
    /// A block that turns its head to look around.
    #[default]
    Solid,
    /// A plain rounded square, only its eyes moving.
    Flat,
}

/// The companion's shape, while it is closed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Form {
    #[default]
    Block,
    Jelly,
    Onigiri,
    Gem,
}

impl Form {
    pub const ALL: [Self; 4] = [Self::Block, Self::Jelly, Self::Onigiri, Self::Gem];

    fn read(saved: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|form| form.saved() == saved)
    }

    fn saved(self) -> &'static str {
        match self {
            Self::Block => "block",
            Self::Jelly => "jelly",
            Self::Onigiri => "onigiri",
            Self::Gem => "gem",
        }
    }
}

/// What the companion wears.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Wear {
    /// What the day calls for, if anything.
    #[default]
    Automatic,
    Nothing,
    Pumpkin,
    Sunglasses,
    Lights,
}

impl Wear {
    const SAVED: [(Self, &str); 5] = [
        (Self::Automatic, "automatic"),
        (Self::Nothing, "nothing"),
        (Self::Pumpkin, "pumpkin"),
        (Self::Sunglasses, "sunglasses"),
        (Self::Lights, "lights"),
    ];

    fn read(saved: &str) -> Option<Self> {
        let (wear, _) = Self::SAVED.into_iter().find(|(_, name)| *name == saved)?;
        Some(wear)
    }

    fn saved(self) -> &'static str {
        Self::SAVED
            .into_iter()
            .find(|(wear, _)| *wear == self)
            .map_or("", |(_, name)| name)
    }
}

/// When the companion shows while it is closed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Presence {
    #[default]
    Always,
    /// It comes out to react to a copy, then goes back in.
    OnCopy,
    Never,
}

impl Presence {
    const SAVED: [(Self, &str); 3] = [
        (Self::Always, "always"),
        (Self::OnCopy, "on_copy"),
        (Self::Never, "never"),
    ];

    fn read(saved: &str) -> Option<Self> {
        let (presence, _) = Self::SAVED.into_iter().find(|(_, name)| *name == saved)?;
        Some(presence)
    }

    fn saved(self) -> &'static str {
        Self::SAVED
            .into_iter()
            .find(|(presence, _)| *presence == self)
            .map_or("", |(_, name)| name)
    }
}

/// Where the companion was last left.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    /// The display's UUID.
    pub display: String,
    /// From the left and the top of where it can be on that display, at 0, to the right and the
    /// bottom, at 1: it is still on it, and as near its sides, when its size changes.
    pub at: [f32; 2],
}

impl Place {
    fn read(saved: &str) -> Option<Self> {
        let mut parts = saved.split(' ');
        let display = parts.next()?.to_owned();
        let mut share = || {
            let share: f32 = parts.next()?.parse().ok()?;
            (0. ..=1.).contains(&share).then_some(share)
        };
        Some(Self {
            display,
            at: [share()?, share()?],
        })
    }

    fn saved(&self) -> String {
        let [x, y] = self.at;
        format!("{} {x} {y}", self.display)
    }
}

pub struct Settings {
    store: Store,
    volume: f32,
    sleep_after: Option<u32>,
    keep_history_days: Option<u32>,
    launch_at_startup: bool,
    clips_view: ClipsView,
    style: Style,
    form: Form,
    wear: Wear,
    presence: Presence,
    place: Option<Place>,
    shortcut: Option<Shortcut>,
    recording_shortcut: bool,
    /// `None` when Windows did not let the app hear the keyboard.
    shortcut_keys: Option<ShortcutKeys>,
}

/// The shortcut was pressed, in any app.
pub struct ShortcutPressed;

impl EventEmitter<ShortcutPressed> for Settings {}

struct GlobalSettings(Entity<Settings>);

impl Global for GlobalSettings {}

pub(crate) fn init(cx: &mut App) -> Entity<Settings> {
    let settings = cx.new(|cx| {
        let mut settings = Settings::load(crate::open_store());
        settings.listen_to_shortcut(cx);
        settings
    });
    cx.set_global(GlobalSettings(settings.clone()));
    settings
}

impl Settings {
    pub fn global(cx: &App) -> Entity<Self> {
        cx.global::<GlobalSettings>().0.clone()
    }

    fn load(store: Store) -> Self {
        let read = |key| store.setting(key).ok().flatten();
        let number = |key, default: f32| -> f32 {
            read(key)
                .and_then(|value| value.parse().ok())
                .unwrap_or(default)
        };
        let keep_history_days = match read(KEEP_HISTORY_DAYS) {
            Some(value) if value != FOREVER => value.parse().ok(),
            _ => None,
        };
        Self {
            volume: number(VOLUME, 1.).clamp(0., 1.),
            sleep_after: match read(SLEEP_AFTER) {
                Some(value) if value == NEVER => None,
                value => Some(value.and_then(|value| value.parse().ok()).unwrap_or(20)),
            },
            keep_history_days,
            launch_at_startup: platform::launches_at_startup(),
            clips_view: match read(CLIPS_VIEW) {
                Some(value) if value == GRID => ClipsView::Grid,
                _ => ClipsView::List,
            },
            style: match read(STYLE) {
                Some(value) if value == FLAT => Style::Flat,
                _ => Style::Solid,
            },
            form: read(FORM)
                .and_then(|value| Form::read(&value))
                .unwrap_or_default(),
            wear: read(OUTFIT)
                .and_then(|value| Wear::read(&value))
                .unwrap_or_default(),
            presence: read(PRESENCE)
                .and_then(|value| Presence::read(&value))
                .unwrap_or_default(),
            place: read(PLACE).and_then(|value| Place::read(&value)),
            shortcut: match read(SHORTCUT) {
                Some(value) if value == NO_SHORTCUT => None,
                value => Some(
                    value
                        .and_then(|value| Shortcut::read(&value))
                        .unwrap_or(Shortcut::WIN_V),
                ),
            },
            recording_shortcut: false,
            shortcut_keys: None,
            store,
        }
    }

    fn listen_to_shortcut(&mut self, cx: &mut Context<Self>) {
        let Some((keys, mut events)) = ShortcutKeys::new() else {
            eprintln!("mimiq: the shortcut could not be listened to");
            return;
        };
        keys.set(self.shortcut);
        self.shortcut_keys = Some(keys);
        cx.spawn(async move |this, cx| {
            while let Some(event) = events.next().await {
                let heard = this.update(cx, |this, cx| match event {
                    ShortcutEvent::Pressed => cx.emit(ShortcutPressed),
                    ShortcutEvent::Recorded(None) => this.record_shortcut(false, cx),
                    ShortcutEvent::Recorded(shortcut) => this.set_shortcut(shortcut, cx),
                });
                if heard.is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    /// From 0 (muted) to 1.
    pub fn volume(&self) -> f32 {
        self.volume
    }

    /// Seconds without activity before the companion dozes off: never when `None`.
    pub fn sleep_after(&self) -> Option<u32> {
        self.sleep_after
    }

    /// How many days the history keeps a clip after its last copy, favorites aside: forever
    /// when `None`.
    pub fn keep_history_days(&self) -> Option<u32> {
        self.keep_history_days
    }

    /// Read from Windows, which keeps it.
    pub fn launch_at_startup(&self) -> bool {
        self.launch_at_startup
    }

    pub fn clips_view(&self) -> ClipsView {
        self.clips_view
    }

    pub fn style(&self) -> Style {
        self.style
    }

    pub fn form(&self) -> Form {
        self.form
    }

    pub fn wear(&self) -> Wear {
        self.wear
    }

    pub fn presence(&self) -> Presence {
        self.presence
    }

    /// `None` until it is moved.
    pub fn place(&self) -> Option<&Place> {
        self.place.as_ref()
    }

    /// What opens the panel from any app, if anything does.
    pub fn shortcut(&self) -> Option<Shortcut> {
        self.shortcut
    }

    /// The next shortcut pressed in the app's own window becomes the one to use.
    pub fn is_recording_shortcut(&self) -> bool {
        self.recording_shortcut
    }

    pub fn record_shortcut(&mut self, recording: bool, cx: &mut Context<Self>) {
        self.recording_shortcut = recording;
        if let Some(keys) = &self.shortcut_keys {
            keys.record(recording);
        }
        cx.notify();
    }

    pub fn set_shortcut(&mut self, shortcut: Option<Shortcut>, cx: &mut Context<Self>) {
        self.shortcut = shortcut;
        if let Some(keys) = &self.shortcut_keys {
            keys.set(shortcut);
        }
        self.record_shortcut(false, cx);
        let value = shortcut.map_or_else(|| NO_SHORTCUT.to_owned(), Shortcut::saved);
        self.save(SHORTCUT, &value, cx);
    }

    /// Heard at once. It changes many times as it is dragged: `save_volume` once it is chosen.
    pub fn set_volume(&mut self, volume: f32, cx: &mut Context<Self>) {
        self.volume = volume.clamp(0., 1.);
        cx.notify();
    }

    pub fn save_volume(&mut self, cx: &mut Context<Self>) {
        self.save(VOLUME, &self.volume.to_string(), cx);
    }

    pub fn set_sleep_after(&mut self, seconds: Option<u32>, cx: &mut Context<Self>) {
        self.sleep_after = seconds;
        let value = seconds.map_or_else(|| NEVER.to_owned(), |seconds| seconds.to_string());
        self.save(SLEEP_AFTER, &value, cx);
    }

    pub fn set_keep_history_days(&mut self, days: Option<u32>, cx: &mut Context<Self>) {
        self.keep_history_days = days;
        let value = days.map_or_else(|| FOREVER.to_owned(), |days| days.to_string());
        self.save(KEEP_HISTORY_DAYS, &value, cx);
    }

    pub fn set_launch_at_startup(&mut self, launch: bool, cx: &mut Context<Self>) {
        if !platform::set_launch_at_startup(launch) {
            eprintln!("mimiq: the launch at startup could not be changed");
        }
        self.launch_at_startup = platform::launches_at_startup();
        cx.notify();
    }

    pub fn set_clips_view(&mut self, view: ClipsView, cx: &mut Context<Self>) {
        self.clips_view = view;
        let value = match view {
            ClipsView::List => LIST,
            ClipsView::Grid => GRID,
        };
        self.save(CLIPS_VIEW, value, cx);
    }

    pub fn set_style(&mut self, style: Style, cx: &mut Context<Self>) {
        self.style = style;
        let value = match style {
            Style::Solid => SOLID,
            Style::Flat => FLAT,
        };
        self.save(STYLE, value, cx);
    }

    pub fn set_form(&mut self, form: Form, cx: &mut Context<Self>) {
        self.form = form;
        self.save(FORM, form.saved(), cx);
    }

    pub fn set_wear(&mut self, wear: Wear, cx: &mut Context<Self>) {
        self.wear = wear;
        self.save(OUTFIT, wear.saved(), cx);
    }

    pub fn set_presence(&mut self, presence: Presence, cx: &mut Context<Self>) {
        self.presence = presence;
        self.save(PRESENCE, presence.saved(), cx);
    }

    pub fn set_place(&mut self, place: Place, cx: &mut Context<Self>) {
        self.save(PLACE, &place.saved(), cx);
        self.place = Some(place);
    }

    fn save(&self, key: &str, value: &str, cx: &mut Context<Self>) {
        if let Err(error) = self.store.set_setting(key, value) {
            eprintln!("mimiq: the {key} setting was not saved ({error})");
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_back_every_outfit() {
        for (wear, _) in Wear::SAVED {
            assert_eq!(Wear::read(wear.saved()), Some(wear));
        }
        assert_eq!(Wear::read("party-hat"), None);
    }

    #[test]
    fn reads_back_every_shape() {
        for form in Form::ALL {
            assert_eq!(Form::read(form.saved()), Some(form));
        }
        assert_eq!(Form::read("star"), None);
    }

    #[test]
    fn reads_back_every_presence() {
        for (presence, _) in Presence::SAVED {
            assert_eq!(Presence::read(presence.saved()), Some(presence));
        }
        assert_eq!(Presence::read("sometimes"), None);
    }

    #[test]
    fn reads_back_a_place_exactly() {
        for at in [[0., 1.], [0.123_456_79, 0.987_654_3], [1. / 3., 0.5]] {
            let place = Place {
                display: "0c5a1f6e-90f4-5b0e-8f8e-3a4c3b1d2e7f".into(),
                at,
            };
            assert_eq!(Place::read(&place.saved()), Some(place));
        }
        for wrong in [
            "",
            "display",
            "display 0.5",
            "display 0.5 NaN",
            "display 2 0",
        ] {
            assert_eq!(Place::read(wrong), None, "{wrong}");
        }
    }
}
