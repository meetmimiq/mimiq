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
    CF_HDROP, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_NONE, DoDragDrop, IDropSource,
    IDropSource_Impl,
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

use super::clipboard::{drop_files, global, preferred_drop_effect, text_formats};
use super::overlay::{float, set_ex_style};
use crate::DragOut;

#[derive(Clone, Copy)]
pub struct DragPreview {
    hwnd: HWND,
    size: Size<Pixels>,
}

impl DragPreview {
    pub fn attach(window: &Window, size: Size<Pixels>) -> Self {
        let hwnd = float(window);
        set_ex_style(hwnd, WS_EX_TRANSPARENT.0, true);
        // Else Windows grows it into place, behind the cursor.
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

    /// Call it once the window is blank, while handling no message.
    pub fn hide(self) {
        self.draw();
        self.place([0, 0], [0, 0], SWP_NOMOVE | SWP_NOSIZE | SWP_HIDEWINDOW);
    }

    /// Windows paints a click-through window only once the others have nothing left to paint.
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

fn goes_on(escape: bool, held: MODIFIERKEYS_FLAGS) -> HRESULT {
    if escape || held.contains(MK_RBUTTON) {
        DRAGDROP_S_CANCEL
    } else if held.contains(MK_LBUTTON) {
        S_OK
    } else {
        DRAGDROP_S_DROP
    }
}

/// Runs a message loop of its own: call it while handling no message, nor drawing.
pub fn drag_out(what: &DragOut, preview: Option<DragPreview>) -> bool {
    let Ok(data) =
        (unsafe { SHCreateDataObject::<_, IDataObject>(None, None, None::<&IDataObject>) })
    else {
        return false;
    };
    let given = match what {
        DragOut::Text(text, formatting) => text_formats(text, formatting)
            .iter()
            .all(|(format, bytes)| give(&data, *format as u16, bytes)),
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

/// `data` owns them once they are in.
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
