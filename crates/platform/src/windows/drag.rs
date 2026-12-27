use std::ffi::c_void;
use std::mem::ManuallyDrop;
use std::path::PathBuf;

use gpui::{Pixels, Size, Window};
use windows::Win32::Foundation::{
    DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, DRAGDROP_S_USEDEFAULTCURSORS, GlobalFree, HWND, POINT,
    RECT, S_OK,
};
use windows::Win32::Graphics::Dwm::{DWMWA_TRANSITIONS_FORCEDISABLED, DwmSetWindowAttribute};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::System::Com::{
    DVASPECT_CONTENT, FORMATETC, IDataObject, STGMEDIUM, STGMEDIUM_0, TYMED_HGLOBAL,
};
use windows::Win32::System::Ole::{
    CF_HDROP, CF_UNICODETEXT, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_NONE, DoDragDrop,
    IDropSource, IDropSource_Impl,
};
use windows::Win32::System::SystemServices::{MK_LBUTTON, MK_RBUTTON, MODIFIERKEYS_FLAGS};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Shell::SHCreateDataObject;
use windows::Win32::UI::WindowsAndMessaging::{
    GetClientRect, GetCursorPos, GetWindowRect, SET_WINDOW_POS_FLAGS, SWP_HIDEWINDOW,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, SendMessageW,
    SetWindowPos, USER_DEFAULT_SCREEN_DPI, WM_PAINT, WS_EX_TRANSPARENT,
};
use windows::core::{BOOL, HRESULT, implement};

use super::clipboard::{drop_files, global, preferred_drop_effect};
use super::overlay::{float, set_ex_style};
use crate::DragOut;

/// A window of the app that follows the cursor over the other apps during [`drag_out`]. It never
/// takes the focus, nor the drop: Windows looks through it.
#[derive(Clone, Copy)]
pub struct DragPreview {
    hwnd: HWND,
    size: Size<Pixels>,
}

impl DragPreview {
    /// `window` is transparent and not shown yet. What it draws is `size`, its top left corner
    /// under the cursor.
    pub fn attach(window: &Window, size: Size<Pixels>) -> Self {
        let hwnd = float(window);
        set_ex_style(hwnd, WS_EX_TRANSPARENT.0, true);
        // Windows would have it grow into place, behind the cursor.
        let still = BOOL::from(true);
        let _ = unsafe {
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_TRANSITIONS_FORCEDISABLED,
                &still as *const _ as *const c_void,
                size_of_val(&still) as u32,
            )
        };
        Self { hwnd, size }
    }

    fn show(self) {
        // On the cursor's display first: its scale gives the size.
        self.follow();
        let [mut outer, mut inner] = [RECT::default(); 2];
        unsafe {
            let scale = GetDpiForWindow(self.hwnd) as f32 / USER_DEFAULT_SCREEN_DPI as f32;
            let _ = GetWindowRect(self.hwnd, &mut outer);
            let _ = GetClientRect(self.hwnd, &mut inner);
            let side =
                |inside: Pixels, around: i32| (f32::from(inside) * scale).ceil() as i32 + around;
            self.place(
                [0, 0],
                [
                    side(self.size.width, outer.right - outer.left - inner.right),
                    side(self.size.height, outer.bottom - outer.top - inner.bottom),
                ],
                SWP_NOMOVE | SWP_SHOWWINDOW,
            );
        }
        self.draw();
    }

    /// Call it once the window has nothing left to draw: it keeps its last frame for the next
    /// drag. As [`drag_out`], call it while handling no message.
    pub fn hide(self) {
        self.draw();
        self.place([0, 0], [0, 0], SWP_NOMOVE | SWP_NOSIZE | SWP_HIDEWINDOW);
    }

    /// At once: Windows only paints a window it looks through once no other has anything left to
    /// paint.
    fn draw(self) {
        unsafe { SendMessageW(self.hwnd, WM_PAINT, None, None) };
    }

    fn follow(self) {
        let [mut cursor, mut corner] = [POINT::default(); 2];
        let mut outer = RECT::default();
        let found = unsafe {
            GetCursorPos(&mut cursor).is_ok()
                && ClientToScreen(self.hwnd, &mut corner).as_bool()
                && GetWindowRect(self.hwnd, &mut outer).is_ok()
        };
        if found && cursor != corner {
            let at = [
                outer.left + cursor.x - corner.x,
                outer.top + cursor.y - corner.y,
            ];
            self.place(at, [0, 0], SWP_NOSIZE);
        }
    }

    fn place(self, [x, y]: [i32; 2], [width, height]: [i32; 2], flags: SET_WINDOW_POS_FLAGS) {
        let flags = flags | SWP_NOZORDER | SWP_NOACTIVATE;
        let _ = unsafe { SetWindowPos(self.hwnd, None, x, y, width, height, flags) };
    }
}

/// Where a drag comes from: asked at each move of the mouse whether it goes on.
#[implement(IDropSource)]
struct Source {
    preview: Option<DragPreview>,
}

impl IDropSource_Impl for Source_Impl {
    fn QueryContinueDrag(&self, escape: BOOL, held: MODIFIERKEYS_FLAGS) -> HRESULT {
        if let Some(preview) = self.preview {
            preview.follow();
        }
        goes_on(escape.as_bool(), held)
    }

    fn GiveFeedback(&self, _: DROPEFFECT) -> HRESULT {
        DRAGDROP_S_USEDEFAULTCURSORS
    }
}

/// As Explorer's drags: dropped on release, given up on Escape or with the other button.
fn goes_on(escape: bool, held: MODIFIERKEYS_FLAGS) -> HRESULT {
    if escape || held.contains(MK_RBUTTON) {
        DRAGDROP_S_CANCEL
    } else if held.contains(MK_LBUTTON) {
        S_OK
    } else {
        DRAGDROP_S_DROP
    }
}

/// Drags `what` under the mouse, `preview` following it, until it is dropped or the drag is given
/// up: whether an app took it. Only a copy is offered, so files are never moved.
///
/// Windows runs the drag in a loop of its own until then, which keeps handling the app's
/// messages: call it while handling none, nor drawing.
pub fn drag_out(what: &DragOut, preview: Option<DragPreview>) -> bool {
    let Ok(data) =
        (unsafe { SHCreateDataObject::<_, IDataObject>(None, None, None::<&IDataObject>) })
    else {
        return false;
    };
    let given = match what {
        DragOut::Text(text) => {
            let units: Vec<u8> = text
                .encode_utf16()
                .chain([0])
                .flat_map(u16::to_le_bytes)
                .collect();
            give(&data, CF_UNICODETEXT.0, &units)
        }
        DragOut::Files(paths) => {
            give(
                &data,
                CF_HDROP.0,
                &drop_files(paths.iter().map(PathBuf::as_path)),
            ) && give(
                &data,
                preferred_drop_effect() as u16,
                &DROPEFFECT_COPY.0.to_le_bytes(),
            )
        }
    };
    if !given {
        return false;
    }
    if let Some(preview) = preview {
        preview.show();
    }
    let source: IDropSource = Source { preview }.into();
    let mut taken = DROPEFFECT_NONE;
    let ended = unsafe { DoDragDrop(&data, &source, DROPEFFECT_COPY, &mut taken) };
    ended == DRAGDROP_S_DROP && taken != DROPEFFECT_NONE
}

/// Adds `bytes` in `format` to `data`, which owns them once they are in.
fn give(data: &IDataObject, format: u16, bytes: &[u8]) -> bool {
    let Some(memory) = global(bytes) else {
        return false;
    };
    let format = FORMATETC {
        cfFormat: format,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
    };
    let medium = STGMEDIUM {
        tymed: TYMED_HGLOBAL.0 as u32,
        u: STGMEDIUM_0 { hGlobal: memory },
        pUnkForRelease: ManuallyDrop::new(None),
    };
    let given = unsafe { data.SetData(&format, &medium, true) }.is_ok();
    if !given {
        let _ = unsafe { GlobalFree(Some(memory)) };
    }
    given
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drag_drops_on_release_and_gives_up_on_escape() {
        let none = MODIFIERKEYS_FLAGS(0);
        assert_eq!(goes_on(false, MK_LBUTTON), S_OK);
        assert_eq!(goes_on(false, none), DRAGDROP_S_DROP);
        assert_eq!(goes_on(true, MK_LBUTTON), DRAGDROP_S_CANCEL);
        assert_eq!(goes_on(false, MK_LBUTTON | MK_RBUTTON), DRAGDROP_S_CANCEL);
    }
}
