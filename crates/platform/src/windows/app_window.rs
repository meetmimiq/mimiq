use std::collections::HashMap;
use std::path::Path;
use std::sync::{LazyLock, Mutex};

use windows::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, HANDLE, HWND};
use windows::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
};
use windows::Win32::Storage::Packaging::Appx::{
    APPLICATION_USER_MODEL_ID_MAX_LENGTH, GetApplicationUserModelId,
};
use windows::Win32::System::Threading::{
    GetCurrentProcessId, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    QueryFullProcessImageNameW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetForegroundWindow, GetWindowThreadProcessId, SetForegroundWindow,
};
use windows::core::{HSTRING, PWSTR};

use crate::SourceApp;

const SHELL_CLASSES: [&str; 4] = [
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "NotifyIconOverflowWindow",
    "TopLevelWindowForOverflowXamlIsland",
];

/// Some wallpapers hold the foreground with the second one.
const DESKTOP_CLASSES: [&str; 2] = ["Progman", "WorkerW"];

static APP_NAMES: LazyLock<Mutex<HashMap<String, String>>> = LazyLock::new(Default::default);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct AppWindow(pub(super) HWND);

impl AppWindow {
    pub(super) fn foreground() -> Option<Self> {
        let hwnd = unsafe { GetForegroundWindow() };
        (!hwnd.is_invalid()).then_some(Self(hwnd))
    }

    pub(super) fn is_other_app(self) -> bool {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(self.0, Some(&mut pid)) };
        if pid == unsafe { GetCurrentProcessId() } {
            return false;
        }
        !SHELL_CLASSES.contains(&self.class().as_str())
    }

    pub(super) fn is_desktop(self) -> bool {
        DESKTOP_CLASSES.contains(&self.class().as_str())
    }

    fn class(self) -> String {
        let mut class = [0u16; 64];
        let len = unsafe { GetClassNameW(self.0, &mut class) }.max(0) as usize;
        String::from_utf16_lossy(&class[..len])
    }

    pub fn activate(self) -> bool {
        unsafe { SetForegroundWindow(self.0).as_bool() }
    }

    pub fn is_foreground(self) -> bool {
        Self::foreground() == Some(self)
    }

    pub fn source_app(self) -> Option<SourceApp> {
        let (path, app_id) = process(self.0)?;
        let mut names = APP_NAMES.lock().ok()?;
        let name = names.entry(path.clone()).or_insert_with_key(|path| {
            description(path).unwrap_or_else(|| {
                Path::new(path)
                    .file_stem()
                    .map(|stem| stem.to_string_lossy().into_owned())
                    .unwrap_or_default()
            })
        });
        (!name.is_empty()).then(|| SourceApp {
            name: name.clone(),
            executable: path.into(),
            app_id,
        })
    }
}

fn process(hwnd: HWND) -> Option<(String, Option<String>)> {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    if pid == 0 {
        return None;
    }
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    let read = unsafe {
        QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
    };
    let app_id = read.is_ok().then(|| app_id(process)).flatten();
    unsafe { CloseHandle(process) }.ok();
    read.ok()?;
    Some((String::from_utf16_lossy(&buf[..len as usize]), app_id))
}

fn app_id(process: HANDLE) -> Option<String> {
    let mut buf = [0u16; APPLICATION_USER_MODEL_ID_MAX_LENGTH as usize];
    let mut len = buf.len() as u32;
    let found =
        unsafe { GetApplicationUserModelId(process, &mut len, Some(PWSTR(buf.as_mut_ptr()))) };
    // The length counts the closing nul.
    (found == ERROR_SUCCESS && len > 1).then(|| String::from_utf16_lossy(&buf[..len as usize - 1]))
}

fn description(path: &str) -> Option<String> {
    let path = HSTRING::from(path);
    let size = unsafe { GetFileVersionInfoSizeW(&path, None) };
    if size == 0 {
        return None;
    }
    let mut data = vec![0u8; size as usize];
    unsafe { GetFileVersionInfoW(&path, None, size, data.as_mut_ptr().cast()) }.ok()?;
    let query = |key: &HSTRING| -> Option<&[u16]> {
        let mut value = std::ptr::null_mut();
        let mut len = 0u32;
        let found = unsafe { VerQueryValueW(data.as_ptr().cast(), key, &mut value, &mut len) };
        (found.as_bool() && !value.is_null() && len > 0)
            .then(|| unsafe { std::slice::from_raw_parts(value.cast::<u16>(), len as usize) })
    };
    let translation = query(&HSTRING::from("\\VarFileInfo\\Translation"))?;
    let [language, code_page] = [*translation.first()?, *translation.get(1)?];
    let text = query(&HSTRING::from(format!(
        "\\StringFileInfo\\{language:04x}{code_page:04x}\\FileDescription"
    )))?;
    let text = String::from_utf16_lossy(text);
    let text = text.trim_end_matches('\0').trim();
    (!text.is_empty()).then(|| text.to_owned())
}

#[cfg(test)]
mod tests {
    use windows::Win32::UI::WindowsAndMessaging::GetShellWindow;

    use super::*;

    #[test]
    fn the_desktop_takes_a_paste_but_is_no_full_screen_app() {
        let desktop = unsafe { GetShellWindow() };
        // No desktop without Explorer, as on a build server.
        if desktop.is_invalid() {
            return;
        }
        assert!(AppWindow(desktop).is_other_app());
        assert!(AppWindow(desktop).is_desktop());
    }
}
