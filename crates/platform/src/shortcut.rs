//! The shortcut that opens the panel from any app, and what each key does to it.

use std::fmt;

const V: u16 = 0x56;
const ESCAPE: u16 = 0x1B;
const TAB: u16 = 0x09;
const SPACE: u16 = 0x20;
const F4: u16 = 0x73;
/// Shift, Ctrl and Alt, either side or left and right, Caps Lock and the two Win.
const MODIFIERS: [std::ops::RangeInclusive<u16>; 4] =
    [0x10..=0x12, 0x14..=0x14, 0x5B..=0x5C, 0xA0..=0xA5];

/// A key pressed with modifiers held.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Shortcut {
    pub win: bool,
    pub control: bool,
    pub alt: bool,
    pub shift: bool,
    /// Its Windows virtual key.
    pub key: u16,
}

impl Shortcut {
    pub const WIN_V: Self = Self {
        win: true,
        control: false,
        alt: false,
        shift: false,
        key: V,
    };

    /// Whether it can be taken from every app: not a key that types, one of an app's own Ctrl
    /// shortcuts, nor those Windows switches and closes windows with.
    fn is_free(self) -> bool {
        let windows_own =
            self.alt && !self.win && !self.control && [TAB, ESCAPE, SPACE, F4].contains(&self.key);
        (self.win || self.alt || (self.control && self.shift)) && !windows_own
    }

    fn is_modifier(self) -> bool {
        MODIFIERS.iter().any(|keys| keys.contains(&self.key))
    }

    /// As the settings keep it: `win+86`.
    pub fn saved(self) -> String {
        self.modifiers()
            .map(|name| format!("{}+", name.to_lowercase()))
            .chain([self.key.to_string()])
            .collect()
    }

    pub fn read(saved: &str) -> Option<Self> {
        let (modifiers, key) = saved.rsplit_once('+')?;
        let mut shortcut = Self {
            key: key.parse().ok()?,
            ..Default::default()
        };
        for modifier in modifiers.split('+') {
            match modifier {
                "win" => shortcut.win = true,
                "ctrl" => shortcut.control = true,
                "alt" => shortcut.alt = true,
                "shift" => shortcut.shift = true,
                _ => return None,
            }
        }
        shortcut.is_free().then_some(shortcut)
    }

    fn modifiers(self) -> impl Iterator<Item = &'static str> {
        [
            (self.win, "Win"),
            (self.control, "Ctrl"),
            (self.alt, "Alt"),
            (self.shift, "Shift"),
        ]
        .into_iter()
        .filter_map(|(held, name)| held.then_some(name))
    }
}

/// `Win + V`.
impl fmt::Display for Shortcut {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        for name in self.modifiers() {
            write!(f, "{name} + ")?;
        }
        f.write_str(&crate::key_name(self.key))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ShortcutEvent {
    Pressed,
    /// The shortcut to use from now on, or `None` when Esc was pressed instead.
    Recorded(Option<Shortcut>),
}

/// What becomes of a key.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Answer {
    /// It goes on to its window.
    Pass,
    /// It stops there, as does all that follows until it is released.
    Take(Option<ShortcutEvent>),
    /// The rest of a key taken: its repeats, and its release.
    Drop,
}

#[derive(Default)]
pub(crate) struct Keys {
    pub shortcut: Option<Shortcut>,
    /// The next shortcut pressed in the app's own window becomes the one to use.
    pub recording: bool,
    taken: Option<u16>,
}

impl Keys {
    pub const fn new() -> Self {
        Self {
            shortcut: None,
            recording: false,
            taken: None,
        }
    }

    /// `pressed`: the key, with the modifiers held.
    pub fn press(&mut self, pressed: Shortcut, in_own_window: impl FnOnce() -> bool) -> Answer {
        if pressed.is_modifier() {
            return Answer::Pass;
        }
        if self.taken == Some(pressed.key) {
            return Answer::Drop;
        }
        let event = if self.recording && in_own_window() {
            let escape = Shortcut {
                key: ESCAPE,
                ..Default::default()
            };
            let recorded = if pressed == escape {
                Some(None)
            } else {
                pressed.is_free().then_some(Some(pressed))
            };
            self.recording = recorded.is_none();
            recorded.map(ShortcutEvent::Recorded)
        } else if self.shortcut == Some(pressed) {
            Some(ShortcutEvent::Pressed)
        } else {
            return Answer::Pass;
        };
        self.taken = Some(pressed.key);
        Answer::Take(event)
    }

    pub fn release(&mut self, key: u16) -> Answer {
        if self.taken == Some(key) {
            self.taken = None;
            Answer::Drop
        } else {
            Answer::Pass
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONTROL_V: Shortcut = Shortcut {
        win: false,
        control: true,
        ..Shortcut::WIN_V
    };
    const PLAIN_V: Shortcut = Shortcut {
        win: false,
        ..Shortcut::WIN_V
    };

    fn keys(recording: bool) -> Keys {
        Keys {
            shortcut: Some(Shortcut::WIN_V),
            recording,
            taken: None,
        }
    }

    #[test]
    fn the_shortcut_is_taken_once_until_its_key_is_released() {
        let mut keys = keys(false);
        let pressed = Answer::Take(Some(ShortcutEvent::Pressed));
        assert_eq!(keys.press(Shortcut::WIN_V, || false), pressed);
        // It repeats, then Win is released first.
        assert_eq!(keys.press(Shortcut::WIN_V, || false), Answer::Drop);
        assert_eq!(keys.press(PLAIN_V, || false), Answer::Drop);
        assert_eq!(keys.release(V), Answer::Drop);
        assert_eq!(keys.press(PLAIN_V, || false), Answer::Pass);
        assert_eq!(keys.release(V), Answer::Pass);
        assert_eq!(keys.press(Shortcut::WIN_V, || false), pressed);
    }

    #[test]
    fn other_shortcuts_with_the_same_key_pass() {
        let mut keys = keys(false);
        let with_shift = Shortcut {
            shift: true,
            ..Shortcut::WIN_V
        };
        for other in [PLAIN_V, CONTROL_V, with_shift] {
            assert_eq!(keys.press(other, || false), Answer::Pass);
        }
        keys.shortcut = None;
        assert_eq!(keys.press(Shortcut::WIN_V, || false), Answer::Pass);
    }

    #[test]
    fn recording_waits_for_a_free_shortcut() {
        let mut keys = keys(true);
        assert_eq!(keys.press(CONTROL_V, || true), Answer::Take(None));
        keys.release(V);
        let win = Shortcut {
            key: 0x5B,
            ..Shortcut::WIN_V
        };
        assert_eq!(keys.press(win, || true), Answer::Pass);
        let chosen = Shortcut {
            alt: true,
            ..PLAIN_V
        };
        assert_eq!(
            keys.press(chosen, || true),
            Answer::Take(Some(ShortcutEvent::Recorded(Some(chosen))))
        );
        assert!(!keys.recording);
    }

    #[test]
    fn recording_leaves_the_other_apps_alone() {
        let mut keys = keys(true);
        assert_eq!(keys.press(PLAIN_V, || false), Answer::Pass);
        let escape = Shortcut {
            key: ESCAPE,
            ..Default::default()
        };
        assert_eq!(
            keys.press(escape, || true),
            Answer::Take(Some(ShortcutEvent::Recorded(None)))
        );
        assert!(!keys.recording);
    }

    #[test]
    fn a_shortcut_is_read_as_it_was_saved() {
        let all = Shortcut {
            win: true,
            control: true,
            alt: true,
            shift: true,
            key: 0x70,
        };
        assert_eq!(Shortcut::WIN_V.saved(), "win+86");
        assert_eq!(all.saved(), "win+ctrl+alt+shift+112");
        for shortcut in [Shortcut::WIN_V, all] {
            assert_eq!(Shortcut::read(&shortcut.saved()), Some(shortcut));
        }
        for wrong in ["", "86", "win+", "win+v", "ctrl+86", "alt+115", "hyper+86"] {
            assert_eq!(Shortcut::read(wrong), None, "{wrong}");
        }
    }
}
