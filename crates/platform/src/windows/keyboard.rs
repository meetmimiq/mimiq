use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{GetCurrentProcessId, GetCurrentThreadId};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VIRTUAL_KEY};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetMessageW, GetWindowThreadProcessId, HOOKPROC, MSG, PostThreadMessageW,
    SetWindowsHookExW, UnhookWindowsHookEx, WH_KEYBOARD_LL, WM_QUIT,
};

/// Hears every key before the window it is for, until dropped.
pub struct KeyboardHook {
    thread: u32,
}

impl KeyboardHook {
    pub fn new(name: &str, on_key: HOOKPROC) -> Option<Self> {
        let (ready, started) = std::sync::mpsc::channel();
        // A low-level hook runs on the thread that set it, between every key and its window:
        // on a thread of its own, typing never waits for a frame to be drawn.
        std::thread::Builder::new()
            .name(name.into())
            .spawn(move || {
                let module = unsafe { GetModuleHandleW(None) }.ok();
                let hook =
                    unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, on_key, module.map(Into::into), 0) };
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
        Some(Self { thread })
    }
}

impl Drop for KeyboardHook {
    fn drop(&mut self) {
        unsafe {
            let _ = PostThreadMessageW(self.thread, WM_QUIT, WPARAM(0), LPARAM(0));
        }
    }
}

pub fn down(key: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(i32::from(key.0)) as u16 & 0x8000 != 0 }
}

pub fn own_window_in_front() -> bool {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid)) };
    pid == unsafe { GetCurrentProcessId() }
}
