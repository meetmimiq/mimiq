//! What each poster is about: its color, the settings on it, and the word each option is told by.

use gpui::{Context, Hsla};
use state::{Form, Presence, Settings, Style, Wear};

use crate::companion::mimic::{
    BLUE, CYAN, GREEN, LIGHT_BLUE, LIME, PINK, PURPLE, RED, YELLOW, color,
};

/// The value of an option, what it is called, and its word.
type Choice<T> = (T, &'static str, &'static str);

const STYLES: [Choice<Style>; 2] = [(Style::Flat, "2D", "2D"), (Style::Solid, "3D", "3D")];
/// In the order of `Form::ALL`.
const SHAPES: [Choice<Form>; 4] = [
    (Form::Block, "Block", "Block"),
    (Form::Jelly, "Jelly", "Jelly"),
    (Form::Onigiri, "Onigiri", "Onigiri"),
    (Form::Gem, "Gem", "Gem"),
];
pub const OUTFITS: [Choice<Wear>; 5] = [
    (Wear::Automatic, "Automatic", "Auto"),
    (Wear::Nothing, "None", "Bare"),
    (Wear::Pumpkin, "Pumpkin", "Boo!"),
    (Wear::Sunglasses, "Sunglasses", "Cool"),
    (Wear::Lights, "Lights", "Merry"),
];
const PRESENCES: [Choice<Presence>; 3] = [
    (Presence::Always, "Always", "Here"),
    (Presence::OnCopy, "On copy", "Peek"),
    (Presence::Never, "Never", "Gone"),
];
const SLEEP_DELAYS: [Choice<Option<u32>>; 5] = [
    (Some(10), "10 s", "10s"),
    (Some(20), "20 s", "20s"),
    (Some(60), "1 min", "1m"),
    (Some(300), "5 min", "5m"),
    (None, "Never", "No"),
];
const STARTUP: [Choice<bool>; 2] = [(false, "Off", "Off"), (true, "On", "On")];
const HISTORY_PERIODS: [Choice<Option<u32>>; 5] = [
    (Some(1), "1 day", "1d"),
    (Some(7), "1 week", "1w"),
    (Some(30), "1 month", "1m"),
    (Some(365), "1 year", "1y"),
    (None, "Forever", "Ever"),
];

/// The days clips are kept for with the option `i` of `Setting::Memory`.
pub fn history_period(i: usize) -> Option<u32> {
    HISTORY_PERIODS[i].0
}

/// The first poster's.
const HIGHEST_NOTE: i32 = 4;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Poster {
    Style,
    Look,
    Presence,
    Sleep,
    Voice,
    Shortcut,
    Startup,
    Memory,
    About,
}

impl Poster {
    pub const ALL: [Self; 9] = [
        Self::Style,
        Self::Look,
        Self::Presence,
        Self::Sleep,
        Self::Voice,
        Self::Shortcut,
        Self::Startup,
        Self::Memory,
        Self::About,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Style => "Style",
            Self::Look => "Look",
            Self::Presence => "Presence",
            Self::Sleep => "Sleep",
            Self::Voice => "Voice",
            Self::Shortcut => "Shortcut",
            Self::Startup => "Startup",
            Self::Memory => "Memory",
            Self::About => "About",
        }
    }

    pub fn color(self) -> Hsla {
        color(match self {
            Self::Style => PURPLE,
            Self::Look => CYAN,
            Self::Presence => LIME,
            Self::Sleep => BLUE,
            Self::Voice => PINK,
            Self::Shortcut => YELLOW,
            Self::Startup => GREEN,
            Self::Memory => RED,
            Self::About => LIGHT_BLUE,
        })
    }

    /// Its place in the list.
    pub fn index(self) -> usize {
        self as usize
    }

    /// Each has its note on the scale, lower down the list.
    pub fn note(self) -> i32 {
        HIGHEST_NOTE - self.index() as i32
    }

    /// Only where Mimiq goes through it.
    pub fn has_floor(self) -> bool {
        matches!(self, Self::Presence | Self::Startup)
    }

    /// The one it is about, for those with a single one that is picked among a few options.
    pub fn setting(self) -> Option<Setting> {
        match self {
            Self::Style => Some(Setting::Style),
            Self::Presence => Some(Setting::Presence),
            Self::Sleep => Some(Setting::Sleep),
            Self::Startup => Some(Setting::Startup),
            Self::Memory => Some(Setting::Memory),
            Self::Look | Self::Voice | Self::Shortcut | Self::About => None,
        }
    }
}

/// What is picked among a few options.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Setting {
    Style,
    Shape,
    Outfit,
    Presence,
    Sleep,
    Startup,
    Memory,
}

/// An option as it is shown.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Shown {
    pub label: &'static str,
    pub word: &'static str,
}

impl Setting {
    pub fn options(self) -> Vec<Shown> {
        match self {
            Self::Style => shown(&STYLES),
            Self::Shape => shown(&SHAPES),
            Self::Outfit => shown(&OUTFITS),
            Self::Presence => shown(&PRESENCES),
            Self::Sleep => shown(&SLEEP_DELAYS),
            Self::Startup => shown(&STARTUP),
            Self::Memory => shown(&HISTORY_PERIODS),
        }
    }

    pub fn chosen(self, settings: &Settings) -> Option<usize> {
        match self {
            Self::Style => place(&STYLES, settings.style()),
            Self::Shape => place(&SHAPES, settings.form()),
            Self::Outfit => place(&OUTFITS, settings.wear()),
            Self::Presence => place(&PRESENCES, settings.presence()),
            Self::Sleep => place(&SLEEP_DELAYS, settings.sleep_after()),
            Self::Startup => place(&STARTUP, settings.launch_at_startup()),
            Self::Memory => place(&HISTORY_PERIODS, settings.keep_history_days()),
        }
    }

    pub fn choose(self, i: usize, settings: &mut Settings, cx: &mut Context<Settings>) {
        match self {
            Self::Style => settings.set_style(STYLES[i].0, cx),
            Self::Shape => settings.set_form(SHAPES[i].0, cx),
            Self::Outfit => settings.set_wear(OUTFITS[i].0, cx),
            Self::Presence => settings.set_presence(PRESENCES[i].0, cx),
            Self::Sleep => settings.set_sleep_after(SLEEP_DELAYS[i].0, cx),
            Self::Startup => settings.set_launch_at_startup(STARTUP[i].0, cx),
            Self::Memory => settings.set_keep_history_days(HISTORY_PERIODS[i].0, cx),
        }
    }
}

fn shown<T>(choices: &[Choice<T>]) -> Vec<Shown> {
    choices
        .iter()
        .map(|&(_, label, word)| Shown { label, word })
        .collect()
}

fn place<T: PartialEq>(choices: &[Choice<T>], value: T) -> Option<usize> {
    choices.iter().position(|(choice, ..)| *choice == value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shapes_are_in_the_order_of_the_turntable() {
        assert_eq!(SHAPES.map(|(form, ..)| form), Form::ALL);
    }
}
