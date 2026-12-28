use std::path::Path;

use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
};
use windows::core::{HSTRING, PCWSTR, w};

const RUN: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
const NAME: PCWSTR = w!("Mimiq");

/// Whether Windows starts this executable when the user signs in.
pub fn launches_at_startup() -> bool {
    std::env::current_exe().is_ok_and(|app| starts_at_sign_in(&app))
}

/// Starts this executable, or stops starting it, when the user signs in. Returns whether it
/// worked.
pub fn set_launch_at_startup(launch: bool) -> bool {
    std::env::current_exe().is_ok_and(|app| set_starts_at_sign_in(&app, launch))
}

/// Whether Windows starts `app` when the user signs in.
pub fn starts_at_sign_in(app: &Path) -> bool {
    read_string(RUN, NAME).is_some_and(|started| started == command(app))
}

/// A text of the user's registry.
pub(super) fn read_string(key: PCWSTR, name: PCWSTR) -> Option<String> {
    let mut buffer = [0u16; 1024];
    let mut size = size_of_val(&buffer) as u32;
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key,
            name,
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    if read != ERROR_SUCCESS {
        return None;
    }
    let len = (size as usize / 2).saturating_sub(1);
    Some(String::from_utf16_lossy(&buffer[..len]))
}

pub(super) fn set_starts_at_sign_in(app: &Path, launch: bool) -> bool {
    let result = if launch {
        let value = HSTRING::from(command(app));
        let bytes = (value.len() + 1) * 2;
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                RUN,
                NAME,
                REG_SZ.0,
                Some(value.as_ptr().cast()),
                bytes as u32,
            )
        }
    } else {
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, NAME) }
    };
    result == ERROR_SUCCESS || (!launch && !starts_at_sign_in(app))
}

fn command(app: &Path) -> String {
    format!("\"{}\"", app.display())
}
