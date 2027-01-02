use gpui::{Bounds, DisplayId, Pixels, Point, Size, Window, point, px};

pub struct Overlay;

impl Overlay {
    pub fn attach(_window: &Window) -> Self {
        Self
    }

    pub fn draw_next() {}

    pub fn cursor(&self, _scale: f32) -> Option<Point<Pixels>> {
        None
    }

    pub fn work_area(&self, _at: Point<Pixels>, _scale: f32) -> Option<Bounds<Pixels>> {
        None
    }

    pub fn display(&self, _at: Point<Pixels>, _scale: f32) -> Option<DisplayId> {
        None
    }

    pub fn move_by(&self, _delta: Point<Pixels>, _scale: f32) -> Point<Pixels> {
        point(px(0.), px(0.))
    }

    pub fn set_click_through(&self, _through: bool) {}

    pub fn set_activatable(&self, _activatable: bool) {}

    pub fn activate(&self) -> bool {
        false
    }

    pub fn foreground_app(&self) -> Option<AppWindow> {
        None
    }

    pub fn full_screen_app_in_front(&self) -> bool {
        false
    }

    pub fn set_visible(&self, _visible: bool) {}
}

#[derive(Clone, Copy)]
pub struct DragPreview;

impl DragPreview {
    pub fn attach(_window: &Window, _size: Size<Pixels>) -> Self {
        Self
    }

    pub fn hide(self) {}
}

pub fn drag_out(_what: &crate::DragOut, _preview: Option<DragPreview>) -> bool {
    false
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct AppWindow;

impl AppWindow {
    pub fn activate(self) -> bool {
        false
    }

    pub fn is_foreground(self) -> bool {
        false
    }

    pub fn source_app(self) -> Option<crate::SourceApp> {
        None
    }
}

pub fn add_bitmap_to_clipboard(_width: u32, _height: u32, _rgba: &[u8]) {}

pub fn write_files_to_clipboard<'a>(_paths: impl IntoIterator<Item = &'a std::path::Path>) {}

pub fn write_text_to_clipboard(_text: &str, _formatting: &crate::Formatting) {}

pub fn clipboard_formatting(_text: &str) -> Option<(crate::Formatting, u32)> {
    None
}

pub fn clipboard_sequence() -> u32 {
    0
}

pub fn clipboard_is_private() -> bool {
    false
}

pub fn clipboard_source() -> Option<crate::SourceApp> {
    None
}

pub fn clipboard_page() -> Option<String> {
    None
}

pub(crate) fn app_icon(
    _executable: &std::path::Path,
    _app_id: Option<&str>,
    _size: u32,
) -> Option<Vec<u8>> {
    None
}

pub fn file_icon(_path: &std::path::Path, _size: u32) -> Option<Vec<u8>> {
    None
}

pub fn open(_target: &std::ffi::OsStr) -> bool {
    false
}

pub fn reveal(_paths: &[&std::path::Path]) -> bool {
    false
}

pub fn send_paste() -> bool {
    false
}

pub fn mouse_on_screen() -> Option<[i32; 2]> {
    None
}

pub fn primary_button_down() -> bool {
    false
}

pub struct PasteKey;

impl PasteKey {
    pub fn new() -> Option<(Self, futures::channel::mpsc::UnboundedReceiver<()>)> {
        None
    }

    pub fn arm(&self, _armed: bool) {}
}

pub struct ShortcutKeys;

impl ShortcutKeys {
    pub fn new() -> Option<(
        Self,
        futures::channel::mpsc::UnboundedReceiver<crate::ShortcutEvent>,
    )> {
        None
    }

    pub fn set(&self, _shortcut: Option<crate::Shortcut>) {}

    pub fn record(&self, _recording: bool) {}
}

pub fn key_name(key: u16) -> String {
    format!("Key {key}")
}

pub struct Tray;

impl Tray {
    pub fn new(
        _tooltip: &str,
        _items: Vec<crate::TrayItem>,
    ) -> Option<(
        Self,
        futures::channel::mpsc::UnboundedReceiver<crate::TrayEvent>,
    )> {
        None
    }

    pub fn set_items(&self, _items: Vec<crate::TrayItem>) {}
}

pub fn run_alone() -> Option<futures::channel::mpsc::UnboundedReceiver<crate::Call>> {
    Some(futures::channel::mpsc::unbounded().1)
}

pub fn quit_running() -> bool {
    true
}

pub fn is_installed() -> bool {
    false
}

pub fn install_update(_installer: &std::path::Path) -> bool {
    false
}

pub fn launch_update() -> bool {
    false
}

pub fn delete_replaced() {}

pub fn installed_app() -> Option<std::path::PathBuf> {
    None
}

pub fn set_up(_installer: &std::path::Path, _launch_at_startup: bool) -> bool {
    false
}

pub fn uninstall(
    _uninstaller: &std::path::Path,
    _folder: &std::path::Path,
    _delete_clips: bool,
) -> bool {
    false
}

pub fn launch_installed() -> bool {
    false
}

pub fn starts_at_sign_in(_app: &std::path::Path) -> bool {
    false
}

pub fn launches_at_startup() -> bool {
    false
}

pub fn set_launch_at_startup(_launch: bool) -> bool {
    false
}

pub fn set_window_icon(_window: &Window) {}

pub fn is_on_disk(path: &std::path::Path) -> bool {
    path.exists()
}

pub fn longest_readable_side() -> Option<u32> {
    None
}

pub fn read_text(_width: u32, _height: u32, _gray: &[u8]) -> Option<String> {
    None
}
