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

/// Files from more folders than this only show in the first ones, a window each.
const SHOWN_FOLDERS: usize = 3;

/// Shows files in an Explorer window on their folder, selected, one window per folder. Those no
/// longer there are left out. Whether any showed.
pub fn reveal(paths: &[&Path]) -> bool {
    let folders: Vec<(Pidl, Vec<Pidl>)> = by_folder(paths)
        .into_iter()
        .filter_map(|(folder, files)| {
            let files: Vec<Pidl> = files.into_iter().filter_map(Pidl::of).collect();
            (!files.is_empty()).then_some((Pidl::of(folder)?, files))
        })
        .take(SHOWN_FOLDERS)
        .collect();
    let mut shown = false;
    // The first one's last: it ends up over the others.
    for (folder, files) in folders.iter().rev() {
        let children: Vec<*const ITEMIDLIST> = files
            .iter()
            .map(|file| unsafe { ILFindLastID(file.0) }.cast_const())
            .collect();
        let _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
        shown |= unsafe { SHOpenFolderAndSelectItems(folder.0, Some(&children), 0) }.is_ok();
    }
    shown
}

/// Files with those of the same folder, the folders in the order they first come.
fn by_folder<'a>(paths: &[&'a Path]) -> Vec<(&'a Path, Vec<&'a Path>)> {
    let mut folders: Vec<(&Path, Vec<&Path>)> = Vec::new();
    for path in paths {
        let Some(parent) = path.parent() else {
            continue;
        };
        match folders.iter_mut().find(|(folder, _)| *folder == parent) {
            Some((_, files)) => files.push(path),
            None => folders.push((parent, vec![path])),
        }
    }
    folders
}

/// A path's item in the shell's namespace, freed when dropped.
struct Pidl(*const ITEMIDLIST);

impl Pidl {
    /// `None` when nothing is there.
    fn of(path: &Path) -> Option<Self> {
        let id = unsafe { ILCreateFromPathW(&HSTRING::from(path)) }.cast_const();
        (!id.is_null()).then_some(Self(id))
    }
}

impl Drop for Pidl {
    fn drop(&mut self) {
        unsafe { ILFree(Some(self.0)) };
    }
}

#[cfg(test)]
mod tests {
    use windows::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_NORMAL, SetFileAttributesW};

    use super::*;

    #[test]
    fn files_are_shown_with_those_of_their_folder() {
        let [a, b, c] = [r"C:\one\a.png", r"C:\two\b.png", r"C:\one\c.png"].map(Path::new);
        assert_eq!(
            by_folder(&[a, b, c, Path::new(r"C:\")]),
            [
                (Path::new(r"C:\one"), vec![a, c]),
                (Path::new(r"C:\two"), vec![b])
            ]
        );
    }

    #[test]
    fn a_file_no_longer_there_is_not_shown() {
        let gone = std::env::temp_dir().join("mimiq-gone").join("a.png");
        assert!(Pidl::of(&gone).is_none());
        assert!(Pidl::of(&std::env::temp_dir()).is_some());
    }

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
