//! OS integration: the companion's overlay window, the foreground app, the clipboard, sending
//! a paste, dragging a clip out to another app, opening links and files, the shortcut heard from
//! any app, keeping to one Mimiq at a time, and installing a newer one.
//! Windows only for now; on other systems every call does nothing.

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
    longest_readable_side, open, primary_button_down, quit_running, read_text, reveal, run_alone,
    send_paste, set_launch_at_startup, set_up, set_window_icon, starts_at_sign_in, uninstall,
    write_files_to_clipboard, write_text_to_clipboard,
};

#[cfg(windows)]
pub use crate::windows::{
    AppWindow, DragPreview, Overlay, PasteKey, ShortcutKeys, Tray, add_bitmap_to_clipboard,
    clipboard_formatting, clipboard_is_private, clipboard_page, clipboard_sequence,
    clipboard_source, delete_replaced, drag_out, file_icon, install_update, installed_app,
    is_installed, is_on_disk, launch_installed, launch_update, launches_at_startup,
    longest_readable_side, open, primary_button_down, quit_running, read_text, reveal, run_alone,
    send_paste, set_launch_at_startup, set_up, set_window_icon, starts_at_sign_in, uninstall,
    write_files_to_clipboard, write_text_to_clipboard,
};
#[cfg(windows)]
use crate::windows::{app_icon, key_name};
#[cfg(not(windows))]
use fallback::{app_icon, key_name};
pub use shortcut::{Shortcut, ShortcutEvent};

/// Launched with this, the app takes the place of the Mimiq that runs. The installer uses it too.
pub const REPLACE: &str = "--replace";
/// Launched with this, the app only closes the Mimiq that runs, for the uninstaller.
pub const QUIT: &str = "--quit";

/// Launched with this and the installer's path, the app is the installer's window.
pub const SETUP: &str = "--setup";
/// Launched with this, its folder and the uninstaller's path, the app is the uninstaller's window.
pub const UNINSTALL: &str = "--uninstall";

/// What the Mimiq that runs is asked by another launch.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Call {
    Open,
    Quit,
}

/// What a clip dragged out to another app gives it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum DragOut {
    Text(String, Formatting),
    /// Files where they are: dropped, they are copied, never moved.
    Files(Vec<std::path::PathBuf>),
}

/// How a copied text looks, as its app wrote it for the others: its bold, its colors, its tables.
#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub struct Formatting {
    /// Windows' HTML, with the header saying where the text is in it.
    pub html: Option<Vec<u8>>,
    pub rtf: Option<Vec<u8>>,
}

/// The app a copy came from.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SourceApp {
    /// Its display name ("Notepad", "Microsoft Edge"), else its executable's name.
    pub name: String,
    executable: std::path::PathBuf,
    /// A packaged app's ID, such as a Store app's: its icon is in its package, not its
    /// executable.
    app_id: Option<String>,
}

impl SourceApp {
    /// Its icon, `size` pixels square, as RGBA rows.
    pub fn icon(&self, size: u32) -> Option<Vec<u8>> {
        app_icon(&self.executable, self.app_id.as_deref(), size)
    }
}

/// An entry of the tray icon's menu.
#[derive(Clone, Debug)]
pub enum TrayItem {
    Action(String),
    Separator,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TrayEvent {
    /// The icon was clicked, or chosen with the keyboard.
    Click,
    /// The menu's item at this index was chosen.
    Menu(usize),
}
