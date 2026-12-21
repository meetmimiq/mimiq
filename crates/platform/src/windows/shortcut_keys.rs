use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyNameTextW, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT,
    KEYEVENTF_KEYUP, MAPVK_VK_TO_VSC_EX, MapVirtualKeyW, SendInput, VIRTUAL_KEY, VK_CONTROL,
    VK_LWIN, VK_MENU, VK_RMENU, VK_RWIN, VK_SHIFT, VK_SPACE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, HC_ACTION, KBDLLHOOKSTRUCT, WM_KEYDOWN, WM_SYSKEYDOWN,
};

use super::keyboard::{KeyboardHook, down, own_window_in_front};
use crate::shortcut::{Answer, Keys};
use crate::{Shortcut, ShortcutEvent};

/// Assigned to no key, it does nothing where it is sent.
const NO_KEY: VIRTUAL_KEY = VIRTUAL_KEY(0xE8);

static KEYS: Mutex<Keys> = Mutex::new(Keys::new());
static EVENTS: OnceLock<UnboundedSender<ShortcutEvent>> = OnceLock::new();

/// The shortcut pressed in any app, held back from it. A hook, as Windows keeps Win+V and most
/// shortcuts with Win for itself: `RegisterHotKey` can't have them. One for the app's lifetime.
pub struct ShortcutKeys {
    _hook: KeyboardHook,
}

impl ShortcutKeys {
    pub fn new() -> Option<(Self, UnboundedReceiver<ShortcutEvent>)> {
        let (events, receiver) = unbounded();
        EVENTS.set(events).ok()?;
        let hook = KeyboardHook::new("shortcut", Some(on_key))?;
        Some((Self { _hook: hook }, receiver))
    }

    pub fn set(&self, shortcut: Option<Shortcut>) {
        keys().shortcut = shortcut;
    }

    /// Whether the next shortcut pressed in the app's own window is recorded.
    pub fn record(&self, recording: bool) {
        keys().recording = recording;
    }
}

fn keys() -> MutexGuard<'static, Keys> {
    KEYS.lock().unwrap_or_else(PoisonError::into_inner)
}

unsafe extern "system" fn on_key(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let key = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) }.vkCode as u16;
        let pressed = [WM_KEYDOWN, WM_SYSKEYDOWN].contains(&(wparam.0 as u32));
        // `KEYS` is unlocked before a key is sent: it comes back here first.
        let answer = if key == NO_KEY.0 {
            Answer::Pass
        } else if !pressed {
            keys().release(key)
        } else if types_a_character() {
            Answer::Pass
        } else {
            keys().press(with_modifiers(key), own_window_in_front)
        };
        match answer {
            Answer::Pass => {}
            Answer::Drop => return LRESULT(1),
            Answer::Take(event) => {
                send_no_key();
                if let (Some(event), Some(events)) = (event, EVENTS.get()) {
                    let _ = events.unbounded_send(event);
                }
                return LRESULT(1);
            }
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

/// AltGr is Ctrl+Alt on Windows.
fn types_a_character() -> bool {
    down(VK_RMENU) && down(VK_CONTROL)
}

fn with_modifiers(key: u16) -> Shortcut {
    Shortcut {
        win: down(VK_LWIN) || down(VK_RWIN),
        control: down(VK_CONTROL),
        alt: down(VK_MENU),
        shift: down(VK_SHIFT),
        key,
    }
}

/// Without a key between their press and their release, Win opens the Start menu and Alt goes to
/// the window's menu. Windows also only lets an app come to the front if it sent the last input.
fn send_no_key() {
    let inputs = [KEYBD_EVENT_FLAGS(0), KEYEVENTF_KEYUP].map(|flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: NO_KEY,
                dwFlags: flags,
                ..Default::default()
            },
        },
    });
    unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
}

/// What is written on a key, on the keyboard in use.
pub fn key_name(key: u16) -> String {
    if key == VK_SPACE.0 {
        return "Space".into();
    }
    let scan = unsafe { MapVirtualKeyW(u32::from(key), MAPVK_VK_TO_VSC_EX) };
    // The arrows and their neighbors share their codes with the numeric keypad, but for a prefix.
    let extended = scan & 0xFF00 != 0;
    let place = ((scan & 0xFF) << 16) | (u32::from(extended) << 24);
    let mut name = [0; 32];
    let length = unsafe { GetKeyNameTextW(place as i32, &mut name) }.max(0) as usize;
    if length == 0 {
        format!("Key {key}")
    } else {
        String::from_utf16_lossy(&name[..length])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_have_a_name() {
        assert_eq!(key_name(0x56), "V");
        assert_eq!(key_name(0x78), "F9");
        assert_eq!(key_name(0x20), "Space");
        assert_eq!(Shortcut::WIN_V.to_string(), "Win + V");
    }
}
