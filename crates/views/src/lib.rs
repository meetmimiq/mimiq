//! The app's views: the companion, the clips panel it morphs into, the settings window, and the
//! installer's.

pub mod companion;
pub mod settings;
pub mod setup;

use gpui::{
    Bounds, Pixels, TitlebarOptions, WindowBackgroundAppearance, WindowBounds, WindowKind,
    WindowOptions,
};

/// A regular window, which draws its own title bar: the system's would clash with it.
fn window_options(title: &'static str, bounds: Bounds<Pixels>) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some(title.into()),
            appears_transparent: true,
            ..Default::default()
        }),
        focus: true,
        show: true,
        kind: WindowKind::Normal,
        is_resizable: false,
        window_background: WindowBackgroundAppearance::Opaque,
        ..Default::default()
    }
}
