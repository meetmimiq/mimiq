use std::rc::Rc;

use futures::StreamExt;
use futures::channel::mpsc::UnboundedReceiver;
use gpui::{
    App, AppContext, Bounds, PlatformDisplay, WindowBackgroundAppearance, WindowBounds,
    WindowHandle, WindowKind, WindowOptions, point, size,
};
use platform::Call;
use state::{Settings, ShortcutPressed};
use ui::ActiveTheme;
use views::companion::Companion;

use crate::tray;

/// Opens the companion's window, then its tray icon, in the bottom-right corner of the work area
/// (above the taskbar) of the display it was left on, from where it goes to its place itself. It
/// is sized for the open panel, plus room for springs that overshoot and for the companion to go
/// out by the side of the screen. The `calls` come from the other launches of the app.
pub fn open_companion(calls: UnboundedReceiver<Call>, cx: &mut App) {
    let Some(display) = display(cx) else {
        eprintln!("mimiq: no display to show the companion on");
        return;
    };
    let metrics = cx.theme().metrics;
    let work_area = display.visible_bounds();
    let window_size = size(
        metrics.panel.width + metrics.overshoot + metrics.side_reach,
        metrics.panel.height + metrics.overshoot * 2.,
    );
    // The margin is transparent and lets clicks through, so it may overlap the taskbar.
    let origin = point(
        work_area.right() - metrics.right_gap - metrics.panel.width - metrics.overshoot,
        work_area.bottom() - metrics.taskbar_gap - metrics.panel.height - metrics.overshoot,
    );
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(origin, window_size))),
        display_id: Some(display.id()),
        titlebar: None,
        focus: false,
        kind: WindowKind::PopUp,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Transparent,
        // The companion is almost always inactive, and must still animate at full rate.
        inactive_frame_interval: None,
        low_power_frame_interval: None,
        ..Default::default()
    };
    let window = cx.open_window(options, |window, cx| {
        cx.new(|cx| Companion::new(window, cx))
    });
    cx.spawn(async move |cx| match window.await {
        Ok(companion) => {
            cx.update(|cx| {
                open_with_shortcut(companion, cx);
                answer_calls(companion, calls, cx);
            });
            tray::run(companion, cx).await
        }
        Err(error) => eprintln!("mimiq: could not open the companion: {error:#}"),
    })
    .detach();
}

/// The display the companion was left on, if it is still there, else the primary one.
fn display(cx: &App) -> Option<Rc<dyn PlatformDisplay>> {
    let settings = Settings::global(cx);
    let left_on = settings.read(cx).place().and_then(|place| {
        cx.displays().into_iter().find(|display| {
            display
                .uuid()
                .is_ok_and(|uuid| uuid.to_string() == place.display)
        })
    });
    left_on.or_else(|| cx.primary_display())
}

/// Launched again, the app opens the panel. An update, or the uninstaller, makes it quit.
fn answer_calls(
    companion: WindowHandle<Companion>,
    mut calls: UnboundedReceiver<Call>,
    cx: &mut App,
) {
    cx.spawn(async move |cx| {
        while let Some(call) = calls.next().await {
            match call {
                Call::Open => {
                    let _ =
                        companion.update(cx, |companion, window, cx| companion.show(window, cx));
                }
                Call::Quit => cx.update(|cx| cx.quit()),
            }
        }
    })
    .detach();
}

fn open_with_shortcut(companion: WindowHandle<Companion>, cx: &mut App) {
    cx.subscribe(&Settings::global(cx), move |_, _: &ShortcutPressed, cx| {
        let _ = companion.update(cx, |companion, window, cx| {
            companion.toggle_with_keyboard(window, cx)
        });
    })
    .detach();
}
