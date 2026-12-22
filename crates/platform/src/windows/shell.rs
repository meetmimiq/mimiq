use std::ffi::OsStr;
use std::os::windows::fs::MetadataExt;
use std::path::Path;

use windows::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS, FILE_ATTRIBUTE_RECALL_ON_OPEN,
};
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::{
    ILCreateFromPathW, ILFindLastID, ILFree, SHOpenFolderAndSelectItems, ShellExecuteW,
};
use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow, SW_SHOWNORMAL};
use windows::core::{HSTRING, w};

/// Whether a file is there with its content: one that OneDrive keeps in the cloud is downloaded
/// as soon as it is read.
pub fn is_on_disk(path: &Path) -> bool {
    let elsewhere = FILE_ATTRIBUTE_OFFLINE
        | FILE_ATTRIBUTE_RECALL_ON_OPEN
        | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS;
    std::fs::metadata(path).is_ok_and(|file| file.file_attributes() & elsewhere.0 == 0)
}

/// Opens a web address in the browser, or a file with its app: whether it opened.
pub fn open(target: &OsStr) -> bool {
    // The overlay never takes the foreground: what opens may take it from whoever has it.
    let _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
    let opened = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            &HSTRING::from(target),
            None,
            None,
            SW_SHOWNORMAL,
        )
    };
    // Past 32, it is not an error code.
    opened.0 as usize > 32
}

/// Shows files in an Explorer window on their folder, selected: those in the first one's
/// folder. Whether it showed.
pub fn reveal(paths: &[&Path]) -> bool {
    let Some(folder) = paths.first().and_then(|path| path.parent()) else {
        return false;
    };
    let _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
    let folder = Pidl::of(folder);
    let items: Vec<Pidl> = paths
        .iter()
        .filter(|path| path.parent() == Some(folder.path))
        .map(|path| Pidl::of(path))
        .filter(|item| !item.id.is_null())
        .collect();
    if folder.id.is_null() || items.is_empty() {
        return false;
    }
    let children: Vec<*const ITEMIDLIST> = items
        .iter()
        .map(|item| unsafe { ILFindLastID(item.id) }.cast_const())
        .collect();
    unsafe { SHOpenFolderAndSelectItems(folder.id, Some(&children), 0) }.is_ok()
}

/// A path's item in the shell's namespace, freed when dropped.
struct Pidl<'a> {
    path: &'a Path,
    id: *const ITEMIDLIST,
}

impl<'a> Pidl<'a> {
    fn of(path: &'a Path) -> Self {
        Self {
            path,
            id: unsafe { ILCreateFromPathW(&HSTRING::from(path)) }.cast_const(),
        }
    }
}

impl Drop for Pidl<'_> {
    fn drop(&mut self) {
        if !self.id.is_null() {
            unsafe { ILFree(Some(self.id)) };
        }
    }
}

#[cfg(test)]
mod tests {
    use windows::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_NORMAL, SetFileAttributesW};

    use super::*;

    #[test]
    fn a_file_kept_in_the_cloud_is_not_on_the_disk() {
        let file = std::env::temp_dir().join(format!("mimiq-cloud-{}.png", std::process::id()));
        std::fs::write(&file, "content").unwrap();
        let mark = |attributes| unsafe {
            SetFileAttributesW(&HSTRING::from(file.as_os_str()), attributes).unwrap();
        };
        assert!(is_on_disk(&file));
        mark(FILE_ATTRIBUTE_OFFLINE);
        assert!(!is_on_disk(&file));
        mark(FILE_ATTRIBUTE_NORMAL);
        std::fs::remove_file(&file).unwrap();
        assert!(!is_on_disk(&file));
    }
}
