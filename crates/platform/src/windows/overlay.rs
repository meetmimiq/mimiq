use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};

use gpui::{Bounds, DisplayId, Pixels, Point, Window, point, px};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMNCRP_DISABLED, DWMWA_NCRENDERING_POLICY, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND,
    DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    ClientToScreen, GetMonitorInfoW, GetUpdateRect, HMONITOR, MONITOR_DEFAULTTONEAREST,
    MONITORINFO, MonitorFromPoint, MonitorFromWindow, ScreenToClient,
};
use windows::Win32::UI::Shell::{
    QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, GWL_EXSTYLE, GWLP_WNDPROC, GetCursorPos, GetWindowLongPtrW, GetWindowRect,
    IsIconic, IsZoomed, LWA_ALPHA, MA_NOACTIVATE, PostMessageW, SW_HIDE, SW_SHOWNOACTIVATE,
    SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SetForegroundWindow, SetLayeredWindowAttributes,
    SetWindowLongPtrW, SetWindowPos, ShowWindow, WM_APP, WM_MOUSEACTIVATE, WM_PAINT, WNDPROC,
    WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TRANSPARENT,
};

use super::AppWindow;

/// Draws the overlay's next frame, if it waits for one.
const DRAW: u32 = WM_APP + 1;

// One overlay per process: the window procedure it installs reads these.
static OVERLAY: AtomicIsize = AtomicIsize::new(0);
static GPUI_PROC: AtomicIsize = AtomicIsize::new(0);
static NO_ACTIVATE: AtomicBool = AtomicBool::new(true);

// GPUI answers WM_MOUSEACTIVATE with MA_ACTIVATE, so any press would take the focus.
unsafe extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_MOUSEACTIVATE && NO_ACTIVATE.load(Ordering::Relaxed) {
        return LRESULT(MA_NOACTIVATE as isize);
    }
    if msg == DRAW && !unsafe { GetUpdateRect(hwnd, None, false) }.as_bool() {
        return LRESULT(0);
    }
    let msg = if msg == DRAW { WM_PAINT } else { msg };
    let gpui: WNDPROC = unsafe { std::mem::transmute(GPUI_PROC.load(Ordering::Relaxed)) };
    unsafe { CallWindowProcW(gpui, hwnd, msg, wparam, lparam) }
}

/// The always-on-top window of the companion: never activated while compact, and transparent
/// to clicks outside the companion's shape.
pub struct Overlay {
    hwnd: HWND,
}

impl Overlay {
    pub fn attach(window: &Window) -> Self {
        let hwnd = float(window);
        let gpui =
            unsafe { SetWindowLongPtrW(hwnd, GWLP_WNDPROC, window_proc as *const () as isize) };
        GPUI_PROC.store(gpui, Ordering::Relaxed);
        OVERLAY.store(hwnd.0 as isize, Ordering::Relaxed);
        Self { hwnd }
    }

    /// Gives the overlay its turn after the frame another of the app's windows is drawing. Windows
    /// only paints a window that lets clicks through when no other has anything left to paint: next
    /// to one that takes longer to draw than the screen to refresh, that is never.
    pub fn draw_next() {
        let hwnd = HWND(OVERLAY.load(Ordering::Relaxed) as *mut c_void);
        if !hwnd.is_invalid() {
            let _ = unsafe { PostMessageW(Some(hwnd), DRAW, WPARAM(0), LPARAM(0)) };
        }
    }

    /// The cursor relative to the window's client area, where GPUI draws, in logical pixels.
    pub fn cursor(&self, scale: f32) -> Option<Point<Pixels>> {
        let mut cursor = POINT::default();
        unsafe {
            GetCursorPos(&mut cursor).ok()?;
            ScreenToClient(self.hwnd, &mut cursor).ok().ok()?;
        }
        Some(point(
            px(cursor.x as f32 / scale),
            px(cursor.y as f32 / scale),
        ))
    }

    /// The work area (the display minus the taskbar) of the display nearest `at`, both relative
    /// to the window's client area, in logical pixels.
    pub fn work_area(&self, at: Point<Pixels>, scale: f32) -> Option<Bounds<Pixels>> {
        let origin = self.client_origin()?;
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let monitor = monitor(origin, at, scale);
        unsafe { GetMonitorInfoW(monitor, &mut info).ok().ok()? };
        let work = info.rcWork;
        let logical = |x: i32, y: i32| {
            point(
                px((x - origin.x) as f32 / scale),
                px((y - origin.y) as f32 / scale),
            )
        };
        Some(Bounds::from_corners(
            logical(work.left, work.top),
            logical(work.right, work.bottom),
        ))
    }

    /// The display nearest `at`, relative to the window's client area, in logical pixels.
    pub fn display(&self, at: Point<Pixels>, scale: f32) -> Option<DisplayId> {
        let monitor = monitor(self.client_origin()?, at, scale);
        // GPUI's displays go by their monitor's handle.
        (!monitor.is_invalid()).then(|| DisplayId::new(monitor.0 as u64))
    }

    /// Moves the window by `delta`, rounded to whole device pixels, and returns how far it
    /// actually moved, in logical pixels.
    ///
    /// Called while GPUI draws, the window's move notification fails to borrow the app and
    /// is dropped: GPUI only uses it to refresh the cursor and bounds it caches, which this
    /// window doesn't read.
    pub fn move_by(&self, delta: Point<Pixels>, scale: f32) -> Point<Pixels> {
        let none = point(px(0.), px(0.));
        let dx = (f32::from(delta.x) * scale).round() as i32;
        let dy = (f32::from(delta.y) * scale).round() as i32;
        if dx == 0 && dy == 0 {
            return none;
        }
        let mut rect = RECT::default();
        let moved = unsafe {
            GetWindowRect(self.hwnd, &mut rect).is_ok()
                && SetWindowPos(
                    self.hwnd,
                    None,
                    rect.left + dx,
                    rect.top + dy,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                )
                .is_ok()
        };
        if !moved {
            return none;
        }
        point(px(dx as f32 / scale), px(dy as f32 / scale))
    }

    fn client_origin(&self) -> Option<POINT> {
        let mut origin = POINT::default();
        unsafe { ClientToScreen(self.hwnd, &mut origin).ok().ok()? };
        Some(origin)
    }

    /// Lets clicks through to the windows below. The caller polls the cursor against the
    /// companion's shape, since a click-through window gets no mouse events.
    pub fn set_click_through(&self, through: bool) {
        set_ex_style(self.hwnd, WS_EX_TRANSPARENT.0, through);
    }

    pub fn set_activatable(&self, activatable: bool) {
        NO_ACTIVATE.store(!activatable, Ordering::Relaxed);
        set_ex_style(self.hwnd, WS_EX_NOACTIVATE.0, !activatable);
    }

    /// Brings the overlay to the foreground, so it gets the keyboard.
    pub fn activate(&self) -> bool {
        unsafe { SetForegroundWindow(self.hwnd).as_bool() }
    }

    /// The foreground window, if it belongs to another app.
    pub fn foreground_app(&self) -> Option<AppWindow> {
        AppWindow::foreground().filter(|app| app.0 != self.hwnd && app.is_other_app())
    }

    /// Whether another app fills the display the overlay is on, as a game or a video in full
    /// screen does: Windows says so, and its window covers the whole display.
    pub fn full_screen_app_in_front(&self) -> bool {
        let Some(app) = self.foreground_app().filter(|app| !app.is_desktop()) else {
            return false;
        };
        let full_screen = unsafe { SHQueryUserNotificationState() }.is_ok_and(|state| {
            [
                QUNS_BUSY,
                QUNS_RUNNING_D3D_FULL_SCREEN,
                QUNS_PRESENTATION_MODE,
            ]
            .contains(&state)
        });
        // A maximized window covers the display too when the taskbar hides itself.
        if !full_screen || unsafe { IsZoomed(app.0).as_bool() || IsIconic(app.0).as_bool() } {
            return false;
        }
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let mut window = RECT::default();
        unsafe {
            let monitor = MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST);
            if !GetMonitorInfoW(monitor, &mut info).as_bool()
                || GetWindowRect(app.0, &mut window).is_err()
            {
                return false;
            }
        }
        let display = info.rcMonitor;
        window.left <= display.left
            && window.top <= display.top
            && window.right >= display.right
            && window.bottom >= display.bottom
    }

    /// Shows the window, without taking the focus, or hides it.
    pub fn set_visible(&self, visible: bool) {
        let command = if visible { SW_SHOWNOACTIVATE } else { SW_HIDE };
        let _ = unsafe { ShowWindow(self.hwnd, command) };
    }
}

/// The monitor nearest `at`, in logical pixels from `origin`, itself on the screen.
fn monitor(origin: POINT, at: Point<Pixels>, scale: f32) -> HMONITOR {
    let at = POINT {
        x: origin.x + (f32::from(at.x) * scale).round() as i32,
        y: origin.y + (f32::from(at.y) * scale).round() as i32,
    };
    unsafe { MonitorFromPoint(at, MONITOR_DEFAULTTONEAREST) }
}

/// Makes a transparent window of the app one that is never activated, with nothing around what
/// is drawn in it, and that `WS_EX_TRANSPARENT` lets clicks through.
pub(super) fn float(window: &Window) -> HWND {
    let handle = HasWindowHandle::window_handle(window).expect("window handle");
    let RawWindowHandle::Win32(raw) = handle.as_raw() else {
        unreachable!("not a Win32 window")
    };
    let hwnd = HWND(raw.hwnd.get() as *mut c_void);
    set_ex_style(hwnd, WS_EX_NOACTIVATE.0, true);
    // Windows 11 rounds and shadows every top-level window, a transparent one included.
    unsafe {
        let corners = DWMWCP_DONOTROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corners as *const _ as *const c_void,
            size_of_val(&corners) as u32,
        );
        let policy = DWMNCRP_DISABLED;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_NCRENDERING_POLICY,
            &policy as *const _ as *const c_void,
            size_of_val(&policy) as u32,
        );
    }
    // Without attributes, a layered window is never shown.
    set_ex_style(hwnd, WS_EX_LAYERED.0, true);
    let _ = unsafe { SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA) };
    hwnd
}

pub(super) fn set_ex_style(hwnd: HWND, flag: u32, on: bool) {
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let next = if on {
            style | flag as isize
        } else {
            style & !(flag as isize)
        };
        if next != style {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, next);
        }
    }
}
