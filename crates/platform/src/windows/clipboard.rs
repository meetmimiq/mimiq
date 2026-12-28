use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::time::Duration;

use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL};
use windows::Win32::Graphics::Gdi::{BI_RGB, BITMAPINFOHEADER};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, GetClipboardOwner,
    GetClipboardSequenceNumber, IsClipboardFormatAvailable, OpenClipboard,
    RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};
use windows::Win32::UI::Shell::DROPFILES;
use windows::core::{PCWSTR, w};

use super::app_window::AppWindow;
use crate::Formatting;

const CF_DIB: u32 = 8;
const CF_UNICODETEXT: u32 = 13;
const CF_HDROP: u32 = 15;
const DROPEFFECT_COPY: u32 = 1;
const HTML: PCWSTR = w!("HTML Format");
const RTF: PCWSTR = w!("Rich Text Format");
/// A larger HTML or RTF is left out, as Windows' own history does.
const LARGEST_FORMATTING: usize = 4 << 20;
/// HTML this large is a long table's, or a long document's: its app could freeze for seconds to
/// write it in RTF too.
const LARGE_HTML: usize = 512 << 10;
/// Other apps look at a copy as it is made, and keep the clipboard to themselves meanwhile.
const OPEN_TRIES: u32 = 10;
const OPEN_AGAIN_AFTER: Duration = Duration::from_millis(30);

/// Adds a bitmap of `rgba` (rows from the top) to what the clipboard holds: some apps, such as
/// Paint, read no PNG.
pub fn add_bitmap_to_clipboard(width: u32, height: u32, rgba: &[u8]) {
    let header = BITMAPINFOHEADER {
        biSize: size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: width as i32,
        // Positive: rows from the bottom, which every app reads.
        biHeight: height as i32,
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB.0,
        biSizeImage: width * height * 4,
        ..Default::default()
    };
    let row = width as usize * 4;
    if rgba.len() != row * height as usize {
        return;
    }
    let size = size_of::<BITMAPINFOHEADER>() + rgba.len();
    unsafe {
        if OpenClipboard(None).is_err() {
            return;
        }
        if let Ok(global) = GlobalAlloc(GMEM_MOVEABLE, size) {
            let memory = GlobalLock(global).cast::<u8>();
            if memory.is_null() {
                let _ = GlobalFree(Some(global));
            } else {
                let dib = std::slice::from_raw_parts_mut(memory, size);
                let (head, pixels) = dib.split_at_mut(size_of::<BITMAPINFOHEADER>());
                head.copy_from_slice(std::slice::from_raw_parts(
                    (&raw const header).cast::<u8>(),
                    size_of::<BITMAPINFOHEADER>(),
                ));
                for (to, from) in pixels
                    .chunks_exact_mut(row)
                    .zip(rgba.chunks_exact(row).rev())
                {
                    for (to, from) in to
                        .as_chunks_mut::<4>()
                        .0
                        .iter_mut()
                        .zip(from.as_chunks::<4>().0)
                    {
                        *to = [from[2], from[1], from[0], from[3]];
                    }
                }
                let _ = GlobalUnlock(global);
                // The clipboard owns the memory once set, and only then.
                if SetClipboardData(CF_DIB, Some(HANDLE(global.0))).is_err() {
                    let _ = GlobalFree(Some(global));
                }
            }
        }
        let _ = CloseClipboard();
    }
}

/// Puts files on the clipboard as Explorer copies them: pasted there, they are copied.
pub fn write_files_to_clipboard<'a>(paths: impl IntoIterator<Item = &'a Path>) {
    let data = drop_files(paths);
    unsafe {
        if OpenClipboard(None).is_err() {
            return;
        }
        if EmptyClipboard().is_ok() {
            set_clipboard_data(CF_HDROP, &data);
            set_clipboard_data(preferred_drop_effect(), &DROPEFFECT_COPY.to_le_bytes());
        }
        let _ = CloseClipboard();
    }
}

/// Puts a text on the clipboard with how it looks: each app takes what it can show of it.
pub fn write_text_to_clipboard(text: &str, formatting: &Formatting) {
    unsafe {
        if OpenClipboard(None).is_err() {
            return;
        }
        if EmptyClipboard().is_ok() {
            for (format, data) in text_formats(text, formatting) {
                set_clipboard_data(format, &data);
            }
        }
        let _ = CloseClipboard();
    }
}

/// A text as Windows hands it over, in each of its formats, the ones that say the most first:
/// some apps take the first they know.
pub(super) fn text_formats(text: &str, formatting: &Formatting) -> Vec<(u32, Vec<u8>)> {
    let named = |name| unsafe { RegisterClipboardFormatW(name) };
    let ended = |bytes: &Vec<u8>| [bytes.as_slice(), &[0]].concat();
    let units = text
        .replace('\0', " ")
        .replace("\r\n", "\n")
        .replace('\n', "\r\n")
        .encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect();
    let rtf = formatting.rtf.as_ref().map(|rtf| (named(RTF), ended(rtf)));
    let html = formatting
        .html
        .as_ref()
        .map(|html| (named(HTML), ended(html)));
    rtf.into_iter()
        .chain(html)
        .filter(|(format, _)| *format != 0)
        .chain([(CF_UNICODETEXT, units)])
        .collect()
}

/// Paths as Windows hands files over, in `CF_HDROP`.
pub(super) fn drop_files<'a>(paths: impl IntoIterator<Item = &'a Path>) -> Vec<u8> {
    let header = DROPFILES {
        pFiles: size_of::<DROPFILES>() as u32,
        fWide: true.into(),
        ..Default::default()
    };
    let mut names: Vec<u16> = paths
        .into_iter()
        .flat_map(|path| path.as_os_str().encode_wide().chain([0]))
        .collect();
    // The list ends with an empty name.
    names.push(0);
    let mut data = unsafe {
        std::slice::from_raw_parts((&raw const header).cast::<u8>(), size_of::<DROPFILES>())
    }
    .to_vec();
    data.extend(names.iter().flat_map(|unit| unit.to_le_bytes()));
    data
}

/// The format saying whether files handed over are to be copied or moved.
pub(super) fn preferred_drop_effect() -> u32 {
    unsafe { RegisterClipboardFormatW(w!("Preferred DropEffect")) }
}

/// A copy of `bytes` in memory Windows can hand over to another app.
pub(super) fn global(bytes: &[u8]) -> Option<HGLOBAL> {
    unsafe {
        let global = GlobalAlloc(GMEM_MOVEABLE, bytes.len()).ok()?;
        let memory = GlobalLock(global).cast::<u8>();
        if memory.is_null() {
            let _ = GlobalFree(Some(global));
            return None;
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), memory, bytes.len());
        let _ = GlobalUnlock(global);
        Some(global)
    }
}

/// Adds `bytes` in `format` to the clipboard, open.
unsafe fn set_clipboard_data(format: u32, bytes: &[u8]) {
    let Some(global) = global(bytes) else {
        return;
    };
    unsafe {
        // The clipboard owns the memory once set, and only then.
        if SetClipboardData(format, Some(HANDLE(global.0))).is_err() {
            let _ = GlobalFree(Some(global));
        }
    }
}

/// Counts the clipboard's changes, across every app.
pub fn clipboard_sequence() -> u32 {
    unsafe { GetClipboardSequenceNumber() }
}

/// Whether the app that wrote the clipboard asked history tools to skip it: password managers
/// do, for instance.
pub fn clipboard_is_private() -> bool {
    [
        w!("ExcludeClipboardContentFromMonitorProcessing"),
        w!("Clipboard Viewer Ignore"),
    ]
    .into_iter()
    .any(|name| unsafe {
        let format = RegisterClipboardFormatW(name);
        format != 0 && IsClipboardFormatAvailable(format).is_ok()
    })
}

/// The web page what the clipboard holds was copied from, as the browser wrote it: Chrome, Edge
/// and Firefox say so in the HTML they add. Never for a copy a private window kept out of the
/// clipboard's history.
pub fn clipboard_page() -> Option<String> {
    let html = unsafe { RegisterClipboardFormatW(HTML) };
    if html == 0 || unsafe { IsClipboardFormatAvailable(html) }.is_err() {
        return None;
    }
    unsafe { OpenClipboard(None) }.ok()?;
    let header = unsafe { (!kept_out_of_history()).then(|| clipboard_bytes(html)) };
    let _ = unsafe { CloseClipboard() };
    source_url(&header.flatten()?)
}

/// How the text on the clipboard looks, and the clipboard's sequence once it is read: an app that
/// only writes a format when it is asked for changes it. `None` if the clipboard no longer holds
/// `text`, or if it can't be read. No formatting for a copy kept out of the clipboard's history.
///
/// Call it away from the UI thread: it waits for the app the text was copied from.
pub fn clipboard_formatting(text: &str) -> Option<(Formatting, u32)> {
    let opened = (0..OPEN_TRIES).any(|i| {
        if i > 0 {
            std::thread::sleep(OPEN_AGAIN_AFTER);
        }
        unsafe { OpenClipboard(None) }.is_ok()
    });
    if !opened {
        return None;
    }
    let read = unsafe {
        let copied = clipboard_bytes(CF_UNICODETEXT).map(|bytes| read_text(&bytes));
        (copied.as_deref() == Some(text)).then(|| {
            let formatting = if kept_out_of_history() {
                Formatting::default()
            } else {
                read_formatting()
            };
            (formatting, clipboard_sequence())
        })
    };
    let _ = unsafe { CloseClipboard() };
    read
}

/// How the text on the open clipboard looks.
unsafe fn read_formatting() -> Formatting {
    let bytes = |name| unsafe {
        let format = RegisterClipboardFormatW(name);
        (format != 0).then(|| clipboard_bytes(format)).flatten()
    };
    let html = bytes(HTML).map(until_nul);
    let large = html.as_ref().is_some_and(|html| html.len() > LARGE_HTML);
    let rtf = (!large).then(|| bytes(RTF)).flatten().map(until_closed);
    let kept = |bytes: &Vec<u8>| (1..=LARGEST_FORMATTING).contains(&bytes.len());
    Formatting {
        html: html.filter(kept),
        rtf: rtf.filter(kept),
    }
}

/// A text without what follows it in the memory it was handed over in, which may be larger.
fn until_nul(mut bytes: Vec<u8>) -> Vec<u8> {
    if let Some(end) = bytes.iter().position(|byte| *byte == 0) {
        bytes.truncate(end);
    }
    bytes
}

/// An RTF without what follows it. It ends as its last group closes: pictures in it may hold zeros.
fn until_closed(mut rtf: Vec<u8>) -> Vec<u8> {
    let end = rtf.iter().rposition(|byte| *byte == b'}');
    rtf.truncate(end.map_or(0, |end| end + 1));
    rtf
}

/// The text of `CF_UNICODETEXT`, its lines ended as a clip's are.
fn read_text(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|unit| u16::from_le_bytes(*unit))
        .take_while(|unit| *unit != 0)
        .collect();
    String::from_utf16_lossy(&units).replace("\r\n", "\n")
}

/// Whether the app that wrote the open clipboard keeps it out of the clipboard's history, as a
/// browser's private window does.
unsafe fn kept_out_of_history() -> bool {
    unsafe {
        let history = RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory"));
        history != 0
            && clipboard_bytes(history)
                .is_some_and(|allowed| allowed.iter().take(4).all(|byte| *byte == 0))
    }
}

/// What the open clipboard holds in `format`.
unsafe fn clipboard_bytes(format: u32) -> Option<Vec<u8>> {
    unsafe {
        let global = HGLOBAL(GetClipboardData(format).ok()?.0);
        let size = GlobalSize(global);
        let memory = GlobalLock(global).cast::<u8>();
        if memory.is_null() {
            return None;
        }
        let bytes = std::slice::from_raw_parts(memory, size).to_vec();
        let _ = GlobalUnlock(global);
        Some(bytes)
    }
}

/// The web page named in the header of the clipboard's HTML, before its markup.
fn source_url(html: &[u8]) -> Option<String> {
    let header = html.split(|byte| *byte == b'<').next()?;
    let url = String::from_utf8_lossy(header)
        .lines()
        .find_map(|line| line.strip_prefix("SourceURL:"))?
        .trim()
        .to_owned();
    (url.starts_with("https://") || url.starts_with("http://")).then_some(url)
}

/// The name of the app that wrote the clipboard, or of the app in front when the writer left
/// no window behind.
pub fn clipboard_source() -> Option<crate::SourceApp> {
    unsafe { GetClipboardOwner() }
        .ok()
        .filter(|hwnd| !hwnd.is_invalid())
        .map(AppWindow)
        .or_else(AppWindow::foreground)
        .and_then(AppWindow::source_app)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_is_read_in_the_header_of_the_html() {
        let html = "Version:0.9\r\nStartHTML:0000000160\r\nEndHTML:0000000300\r\n\
            StartFragment:0000000196\r\nEndFragment:0000000264\r\n\
            SourceURL:https://github.com/zed-industries/zed?tab=readme\r\n\
            <html><body><!--StartFragment-->SourceURL:https://evil.example<!--EndFragment-->";
        assert_eq!(
            source_url(html.as_bytes()).as_deref(),
            Some("https://github.com/zed-industries/zed?tab=readme")
        );
        assert_eq!(
            source_url(b"Version:0.9\r\n<html>SourceURL:https://a.b</html>"),
            None
        );
        assert_eq!(
            source_url(b"Version:0.9\r\nSourceURL:about:blank\r\n<html>"),
            None
        );
        assert_eq!(
            source_url(b"Version:0.9\r\nSourceURL:file:///C:/a.html\r\n<html>"),
            None
        );
    }

    #[test]
    fn a_text_is_handed_over_as_it_was_read_with_its_formatting_first() {
        let formatting = Formatting {
            html: Some(b"Version:0.9\r\n<b>a</b>".to_vec()),
            rtf: Some(br"{\rtf1 {\b a}}".to_vec()),
        };
        let formats = text_formats("a\nb\r\nc", &formatting);
        let [(_, rtf), (_, html), (CF_UNICODETEXT, text)] = &formats[..] else {
            panic!("{formats:?}");
        };
        assert_eq!(Some(until_closed(rtf.clone())), formatting.rtf);
        assert_eq!(Some(until_nul(html.clone())), formatting.html);
        assert_eq!([rtf.last(), html.last()], [Some(&0); 2]);
        assert_eq!(read_text(text), "a\nb\nc");
        assert!(text.windows(4).any(|end| end == [13, 0, 10, 0]));

        let plain = text_formats("a", &Formatting::default());
        assert_eq!(plain, [(CF_UNICODETEXT, vec![97, 0, 0, 0])]);
    }

    #[test]
    fn what_follows_a_text_in_its_memory_is_left_out() {
        assert_eq!(until_nul(b"<b>a</b>\0\0junk".to_vec()), b"<b>a</b>");
        assert_eq!(until_nul(b"a".to_vec()), b"a");
        assert_eq!(
            until_closed(b"{\\bin3 \0\0a}\0\0".to_vec()),
            b"{\\bin3 \0\0a}"
        );
        assert_eq!(until_closed(b"\0".to_vec()), b"");
        assert_eq!(read_text(&[97, 0, 0, 0, 98, 0, 1]), "a");
    }
}
