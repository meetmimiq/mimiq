use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use windows::core::{PCWSTR, w};

use super::startup;
use crate::REPLACE;

// The names `installer/windows/mimiq.nsi` gives.
const APP: &str = "mimiq.exe";
const UNINSTALLER: &str = "uninstall.exe";
/// The version an update took the place of: it was still running.
const REPLACED: &str = "mimiq.old.exe";

const UNINSTALL_KEY: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Mimiq");

/// Whether this executable was put there by the installer: it can then be updated.
pub fn is_installed() -> bool {
    next_to_app(UNINSTALLER).is_some_and(|uninstaller| uninstaller.is_file())
}

/// Installs a newer version over this one, which goes on running. Returns whether it worked.
pub fn install_update(installer: &Path) -> bool {
    let Some(folder) = next_to_app("") else {
        return false;
    };
    Command::new(installer)
        .arg("/S")
        // The installer takes the folder as it is to the end of the line, without quotes.
        .raw_arg(format!("/D={}", folder.display()).trim_end_matches('\\'))
        .status()
        .is_ok_and(|status| status.success())
}

/// Launches the app installed now, which takes the place of this one.
pub fn launch_update() -> bool {
    std::env::current_exe().is_ok_and(|app| Command::new(app).arg(REPLACE).spawn().is_ok())
}

/// The app the installer has put on this PC, if any.
pub fn installed_app() -> Option<PathBuf> {
    let folder = startup::read_string(UNINSTALL_KEY, w!("InstallLocation"))?;
    let app = Path::new(&folder).join(APP);
    app.is_file().then_some(app)
}

/// Installs the app with this `installer`, for it to start when the user signs in or not. Returns
/// whether it worked.
pub fn set_up(installer: &Path, launch_at_startup: bool) -> bool {
    let installed = Command::new(installer)
        .arg("/S")
        .status()
        .is_ok_and(|status| status.success());
    let app = installed.then(installed_app).flatten();
    if let Some(app) = &app
        && !startup::set_starts_at_sign_in(app, launch_at_startup)
    {
        eprintln!("mimiq: the launch at startup could not be changed");
    }
    app.is_some()
}

/// Uninstalls the app from its `folder`, with everything the user copied or not. Returns whether it
/// worked.
pub fn uninstall(uninstaller: &Path, folder: &Path, delete_clips: bool) -> bool {
    let mut command = Command::new(uninstaller);
    command.arg("/S");
    if delete_clips {
        command.arg("/CLIPS");
    }
    command
        // Taken as it is to the end of the line too. Without it, the uninstaller goes on alone, from
        // a copy, and there is no knowing when it is done.
        .raw_arg(format!("_?={}", folder.display()).trim_end_matches('\\'))
        .status()
        .is_ok_and(|status| status.success())
}

/// Launches the app installed, in place of the one that runs, if any.
pub fn launch_installed() -> bool {
    let Some(app) = installed_app() else {
        return false;
    };
    // Not from the installer's temporary folder: it couldn't be deleted.
    let folder = app.parent().unwrap_or(&app);
    Command::new(&app)
        .arg(REPLACE)
        .current_dir(folder)
        .spawn()
        .is_ok()
}

/// Deletes the version replaced by the last update, if any.
pub fn delete_replaced() {
    if let Some(replaced) = next_to_app(REPLACED) {
        let _ = std::fs::remove_file(replaced);
    }
}

fn next_to_app(name: &str) -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.parent()?.join(name))
}
