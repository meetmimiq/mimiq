// Else Windows opens a terminal next to the app. In debug, it is where the errors show.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod tray;
mod window;

use gpui::App;
use state::Settings;
use views::setup::Job;

fn main() {
    let asked = |option: &str| std::env::args().any(|argument| argument == option);
    if asked(platform::QUIT) {
        platform::quit_running();
        return;
    }
    if let Some(job) = job() {
        set_up(job);
        return;
    }
    let replaces = asked(platform::REPLACE);
    let mut calls = None;
    if !replaces {
        calls = platform::run_alone();
        if calls.is_none() {
            return;
        }
    }
    gpui_platform::application()
        .with_assets(ui::Assets)
        .run(move |cx: &mut App| {
            // Only now that the slowest part of the launch is done: the companion is hardly gone
            // before it is back.
            if replaces {
                platform::quit_running();
                calls = platform::run_alone();
            }
            let Some(calls) = calls else {
                cx.quit();
                return;
            };
            ui::init(cx);
            sound::init();
            state::init(cx);
            apply_volume(cx);
            window::open_companion(calls, cx);
        });
}

/// What the installer or the uninstaller asks, if it is what launched the app.
fn job() -> Option<Job> {
    let mut arguments = std::env::args_os().skip(1);
    let option = arguments.next()?;
    let mut path = || arguments.next().map(Into::into);
    if option == platform::SETUP {
        Some(Job::Install(path()?))
    } else if option == platform::UNINSTALL {
        Some(Job::Uninstall {
            folder: path()?,
            uninstaller: path()?,
        })
    } else {
        None
    }
}

/// The installer's window, or the uninstaller's.
fn set_up(job: Job) {
    gpui_platform::application()
        .with_assets(ui::Assets)
        .run(|cx: &mut App| {
            ui::init(cx);
            sound::init();
            views::setup::open(job, cx);
        });
}

/// Plays the sounds at the volume the settings set.
fn apply_volume(cx: &mut App) {
    let settings = Settings::global(cx);
    sound::set_volume(settings.read(cx).volume());
    cx.observe(&settings, |settings, cx| {
        sound::set_volume(settings.read(cx).volume())
    })
    .detach();
}
