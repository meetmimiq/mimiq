#[cfg(not(windows))]
mod fallback;
#[cfg(windows)]
mod windows;

mod shortcut;

#[cfg(not(windows))]
pub use fallback::{
    AppWindow, DragPreview, Overlay, PasteKey, ShortcutKeys, Tray, add_bitmap_to_clipboard,
    clipboard_formatting, clipboard_is_private, clipboard_page, clipboard_sequence,
    clipboard_source, delete_replaced, drag_out, file_icon, install_update, installed_app,
    is_installed, is_on_disk, launch_installed, launch_update, launches_at_startup,
    longest_readable_side, mouse_on_screen, open, primary_button_down, quit_running, read_text,
    reveal, run_alone, send_paste, set_launch_at_startup, set_up, set_window_icon,
    starts_at_sign_in, uninstall, write_files_to_clipboard, write_text_to_clipboard,
};

#[cfg(windows)]
pub use crate::windows::{
    AppWindow, DragPreview, Overlay, PasteKey, ShortcutKeys, Tray, add_bitmap_to_clipboard,
    clipboard_formatting, clipboard_is_private, clipboard_page, clipboard_sequence,
    clipboard_source, delete_replaced, drag_out, file_icon, install_update, installed_app,
    is_installed, is_on_disk, launch_installed, launch_update, launches_at_startup,
    longest_readable_side, mouse_on_screen, open, primary_button_down, quit_running, read_text,
    reveal, run_alone, send_paste, set_launch_at_startup, set_up, set_window_icon,
    starts_at_sign_in, uninstall, write_files_to_clipboard, write_text_to_clipboard,
};
#[cfg(windows)]
use crate::windows::{app_icon, key_name};
#[cfg(not(windows))]
use fallback::{app_icon, key_name};
pub use shortcut::{Shortcut, ShortcutEvent};

/// Like the three below, shared with `installer/windows/mimiq.nsi`.
pub const REPLACE: &str = "--replace";
pub const QUIT: &str = "--quit";

pub const SETUP: &str = "--setup";
pub const UNINSTALL: &str = "--uninstall";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Call {
    Open,
    Quit,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum DragOut {
    Text(String, Formatting),
    Files(Vec<std::path::PathBuf>),
}

#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub struct Formatting {
    pub html: Option<Vec<u8>>,
    pub rtf: Option<Vec<u8>>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SourceApp {
    pub name: String,
    executable: std::path::PathBuf,
    app_id: Option<String>,
}

impl SourceApp {
    pub fn icon(&self, size: u32) -> Option<Vec<u8>> {
        app_icon(&self.executable, self.app_id.as_deref(), size)
    }
}

#[derive(Clone, Debug)]
pub enum TrayItem {
    Action(String),
    Separator,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TrayEvent {
    Click,
    Menu(usize),
}
