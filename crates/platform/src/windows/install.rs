use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use windows::core::{PCWSTR, w};

use super::startup;
use crate::REPLACE;

// As in `installer/windows/mimiq.nsi`.
const APP: &str = "mimiq.exe";
const UNINSTALLER: &str = "uninstall.exe";
/// Still running when an update took its place.
const REPLACED: &str = "mimiq.old.exe";

const UNINSTALL_KEY: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Mimiq");

pub fn is_installed() -> bool {
    next_to_app(UNINSTALLER).is_some_and(|uninstaller| uninstaller.is_file())
}

pub fn install_update(installer: &Path) -> bool {
    let Some(folder) = next_to_app("") else {
        return false;
    };
    Command::new(installer)
        .arg("/S")
        // NSIS takes the folder to the end of the line, without quotes.
        .raw_arg(format!("/D={}", folder.display()).trim_end_matches('\\'))
        .status()
        .is_ok_and(|status| status.success())
}

pub fn launch_update() -> bool {
    std::env::current_exe().is_ok_and(|app| Command::new(app).arg(REPLACE).spawn().is_ok())
}

pub fn installed_app() -> Option<PathBuf> {
    let folder = startup::read_string(UNINSTALL_KEY, w!("InstallLocation"))?;
    let app = Path::new(&folder).join(APP);
    app.is_file().then_some(app)
}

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

pub fn uninstall(uninstaller: &Path, folder: &Path, delete_clips: bool) -> bool {
    let mut command = Command::new(uninstaller);
    command.arg("/S");
    if delete_clips {
        command.arg("/CLIPS");
    }
    command
        // To the end of the line too. Without it, the uninstaller goes on from a copy, not waited
        // for.
        .raw_arg(format!("_?={}", folder.display()).trim_end_matches('\\'))
        .status()
        .is_ok_and(|status| status.success())
}

pub fn launch_installed() -> bool {
    let Some(app) = installed_app() else {
        return false;
    };
    // Else the installer's temporary folder couldn't be deleted.
    let folder = app.parent().unwrap_or(&app);
    Command::new(&app)
        .arg(REPLACE)
        .current_dir(folder)
        .spawn()
        .is_ok()
}

pub fn delete_replaced() {
    if let Some(replaced) = next_to_app(REPLACED) {
        let _ = std::fs::remove_file(replaced);
    }
}

fn next_to_app(name: &str) -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.parent()?.join(name))
}
