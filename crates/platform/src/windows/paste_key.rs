use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT, VK_V,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, HC_ACTION, KBDLLHOOKSTRUCT, LLKHF_INJECTED, WM_KEYDOWN, WM_SYSKEYDOWN,
};

use super::keyboard::{KeyboardHook, down, own_window_in_front};

static ARMED: AtomicBool = AtomicBool::new(false);
/// A V held back: its repeats and its release are held back too.
static HELD: AtomicBool = AtomicBool::new(false);
static EVENTS: OnceLock<UnboundedSender<()>> = OnceLock::new();

/// Ctrl+V pressed in another app, held back while armed: the app puts what it wants on the
/// clipboard, then pastes it with [`super::send_paste`]. One for the app's lifetime.
pub struct PasteKey {
    _hook: KeyboardHook,
}

impl PasteKey {
    pub fn new() -> Option<(Self, UnboundedReceiver<()>)> {
        let (events, receiver) = unbounded();
        EVENTS.set(events).ok()?;
        let hook = KeyboardHook::new("paste-key", Some(on_key))?;
        Some((Self { _hook: hook }, receiver))
    }

    /// Whether Ctrl+V is held back.
    pub fn arm(&self, armed: bool) {
        ARMED.store(armed, Ordering::Relaxed);
    }
}

impl Drop for PasteKey {
    fn drop(&mut self) {
        ARMED.store(false, Ordering::Relaxed);
    }
}

unsafe extern "system" fn on_key(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let key = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        let injected = (key.flags & LLKHF_INJECTED).0 != 0;
        if key.vkCode == u32::from(VK_V.0) && !injected {
            let message = wparam.0 as u32;
            if message == WM_KEYDOWN || message == WM_SYSKEYDOWN {
                if HELD.load(Ordering::Relaxed) {
                    return LRESULT(1);
                }
                if ARMED.load(Ordering::Relaxed) && only_control() && !own_window_in_front() {
                    HELD.store(true, Ordering::Relaxed);
                    if let Some(events) = EVENTS.get() {
                        let _ = events.unbounded_send(());
                    }
                    return LRESULT(1);
                }
            } else if HELD.swap(false, Ordering::Relaxed) {
                return LRESULT(1);
            }
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

/// Ctrl held, alone: Ctrl+Shift+V and the others are left to the app.
fn only_control() -> bool {
    down(VK_CONTROL) && ![VK_SHIFT, VK_MENU, VK_LWIN, VK_RWIN].into_iter().any(down)
}
