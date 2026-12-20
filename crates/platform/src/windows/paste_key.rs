use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{GetCurrentProcessId, GetCurrentThreadId};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VIRTUAL_KEY, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT, VK_V,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetForegroundWindow, GetMessageW, GetWindowThreadProcessId, HC_ACTION,
    KBDLLHOOKSTRUCT, LLKHF_INJECTED, MSG, PostThreadMessageW, SetWindowsHookExW,
    UnhookWindowsHookEx, WH_KEYBOARD_LL, WM_KEYDOWN, WM_QUIT, WM_SYSKEYDOWN,
};

static ARMED: AtomicBool = AtomicBool::new(false);
/// A V held back: its repeats and its release are held back too.
static HELD: AtomicBool = AtomicBool::new(false);
static EVENTS: OnceLock<UnboundedSender<()>> = OnceLock::new();

/// Ctrl+V pressed in another app, held back while armed: the app puts what it wants on the
/// clipboard, then pastes it with [`super::send_paste`]. One for the app's lifetime.
pub struct PasteKey {
    thread: u32,
}

impl PasteKey {
    pub fn new() -> Option<(Self, UnboundedReceiver<()>)> {
        let (events, receiver) = unbounded();
        EVENTS.set(events).ok()?;
        let (ready, started) = std::sync::mpsc::channel();
        // A low-level hook runs on the thread that set it, between every key and its window:
        // on a thread of its own, typing never waits for a frame to be drawn.
        std::thread::Builder::new()
            .name("paste-key".into())
            .spawn(move || {
                let module = unsafe { GetModuleHandleW(None) }.ok();
                let hook = unsafe {
                    SetWindowsHookExW(WH_KEYBOARD_LL, Some(on_key), module.map(Into::into), 0)
                };
                let Ok(hook) = hook else {
                    let _ = ready.send(None);
                    return;
                };
                let _ = ready.send(Some(unsafe { GetCurrentThreadId() }));
                let mut message = MSG::default();
                while unsafe { GetMessageW(&mut message, None, 0, 0) }.as_bool() {}
                unsafe {
                    let _ = UnhookWindowsHookEx(hook);
                }
            })
            .ok()?;
        let thread = started.recv().ok().flatten()?;
        Some((Self { thread }, receiver))
    }

    /// Whether Ctrl+V is held back.
    pub fn arm(&self, armed: bool) {
        ARMED.store(armed, Ordering::Relaxed);
    }
}

impl Drop for PasteKey {
    fn drop(&mut self) {
        ARMED.store(false, Ordering::Relaxed);
        unsafe {
            let _ = PostThreadMessageW(self.thread, WM_QUIT, WPARAM(0), LPARAM(0));
        }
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

fn down(key: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(i32::from(key.0)) as u16 & 0x8000 != 0 }
}

/// Ctrl held, alone: Ctrl+Shift+V and the others are left to the app.
fn only_control() -> bool {
    down(VK_CONTROL) && ![VK_SHIFT, VK_MENU, VK_LWIN, VK_RWIN].into_iter().any(down)
}

fn own_window_in_front() -> bool {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid)) };
    pid == unsafe { GetCurrentProcessId() }
}
