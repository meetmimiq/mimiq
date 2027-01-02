mod app_window;
mod clipboard;
mod drag;
mod icon;
mod install;
mod instance;
mod keyboard;
mod mouse;
mod ocr;
mod overlay;
mod paste;
mod paste_key;
mod shell;
mod shortcut_keys;
mod startup;
mod tray;

pub use app_window::AppWindow;
pub use clipboard::{
    add_bitmap_to_clipboard, clipboard_formatting, clipboard_is_private, clipboard_page,
    clipboard_sequence, clipboard_source, write_files_to_clipboard, write_text_to_clipboard,
};
pub use drag::{DragPreview, drag_out};
pub(crate) use icon::app_icon;
pub use icon::{file_icon, set_window_icon};
pub use install::{
    delete_replaced, install_update, installed_app, is_installed, launch_installed, launch_update,
    set_up, uninstall,
};
pub use instance::{quit_running, run_alone};
pub use mouse::{mouse_on_screen, primary_button_down};
pub use ocr::{longest_readable_side, read_text};
pub use overlay::Overlay;
pub use paste::send_paste;
pub use paste_key::PasteKey;
pub use shell::{is_on_disk, open, reveal};
pub use shortcut_keys::{ShortcutKeys, key_name};
pub use startup::{launches_at_startup, set_launch_at_startup, starts_at_sign_in};
pub use tray::Tray;
