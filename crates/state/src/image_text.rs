//! Reads the text in the images and the image files copied, with the system's own recognition:
//! it never leaves the computer.

use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui::{AsyncApp, Context};
use storage::{ClipId, Error, UnreadFiles};

use crate::Clips;

/// Between two images, for a history full of them not to keep the processor busy.
const PAUSE: Duration = Duration::from_millis(250);
/// Among the files copied together, only these first images are read: a folder's photos can be
/// hundreds.
const FILES_READ: usize = 20;

enum Unread {
    Image(ClipId, Vec<u8>),
    Files(UnreadFiles),
}

impl Clips {
    /// Reads the images not read yet, then the image files, the latest first, away from the UI
    /// thread.
    pub(crate) fn read_image_texts(&mut self, cx: &mut Context<Self>) {
        if self.reading_images {
            return;
        }
        self.reading_images = true;
        cx.spawn(async move |this, cx| {
            let longest = cx
                .background_executor()
                .spawn(async { platform::longest_readable_side() })
                .await;
            // No language Windows can read: they are read once one is installed.
            let Some(longest) = longest else {
                return;
            };
            while let Ok(Some(unread)) = this.update(cx, |this, _| this.next_unread()) {
                let saved = match unread {
                    Unread::Image(id, png) => {
                        let text = cx
                            .background_executor()
                            .spawn(async move { read_image(&png, longest) })
                            .await
                            .unwrap_or_default();
                        this.update(cx, |this, cx| {
                            let saved = this.store.set_image_text(id, &text);
                            this.text_saved(saved, !text.is_empty(), cx)
                        })
                    }
                    Unread::Files(files) => {
                        let texts = read_files(&files.images, longest, cx).await;
                        this.update(cx, |this, cx| {
                            let saved = this.store.set_file_texts(&files, &texts);
                            let has_text = texts.iter().any(|(_, text)| !text.is_empty());
                            this.text_saved(saved, has_text, cx)
                        })
                    }
                };
                if !matches!(saved, Ok(true)) {
                    return;
                }
                cx.background_executor().timer(PAUSE).await;
            }
        })
        .detach();
    }

    /// The next images to read. Without any, the reading is over.
    fn next_unread(&mut self) -> Option<Unread> {
        let unread = match self.store.unread_image() {
            Ok(Some((id, png))) => Ok(Some(Unread::Image(id, png))),
            Ok(None) => self
                .store
                .unread_files()
                .map(|files| files.map(Unread::Files)),
            Err(error) => Err(error),
        };
        let unread = unread.unwrap_or_else(|error| {
            eprintln!("mimiq: an image to read could not be found ({error})");
            None
        });
        self.reading_images = unread.is_some();
        unread
    }

    /// Shows the clips again when there is a text to find in them. Whether it was saved.
    fn text_saved(
        &mut self,
        saved: Result<(), Error>,
        has_text: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        let done = saved.is_ok();
        self.log(saved);
        if done && has_text {
            self.reload(cx);
            cx.notify();
        }
        done
    }
}

fn read_image(png: &[u8], longest: u32) -> Option<String> {
    let (width, height, gray) = storage::gray_pixels(png, longest)?;
    let text = platform::read_text(width, height, &gray)?;
    Some(text.trim().to_owned())
}

/// The texts of the image files that could be read, each with the file's place.
async fn read_files(
    images: &[(usize, PathBuf)],
    longest: u32,
    cx: &AsyncApp,
) -> Vec<(usize, String)> {
    let mut texts = Vec::new();
    for (place, path) in images.iter().take(FILES_READ) {
        let path = path.clone();
        if !texts.is_empty() {
            cx.background_executor().timer(PAUSE).await;
        }
        let text = cx
            .background_executor()
            .spawn(async move { read_file(&path, longest) })
            .await;
        texts.extend(text.map(|text| (*place, text)));
    }
    texts
}

fn read_file(path: &Path, longest: u32) -> Option<String> {
    if !platform::is_on_disk(path) {
        return None;
    }
    let (width, height, gray) = storage::file_gray_pixels(path, longest)?;
    let text = platform::read_text(width, height, &gray)?;
    Some(text.trim().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    const INVOICE: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="480" height="160">
        <text x="20" y="60" font-family="Arial" font-size="32">Invoice 2048</text>
        <text x="20" y="120" font-family="Arial" font-size="32">Hello world</text>
    </svg>"#;

    #[test]
    fn reads_the_text_drawn_in_an_image() {
        // Not every Windows has the recognition, nor any other system.
        let Some(longest) = platform::longest_readable_side() else {
            return;
        };
        let png = storage::draw_svg(INVOICE, &[]).unwrap();
        let text = read_image(&png, longest);
        assert_eq!(text.as_deref(), Some("Invoice 2048\nHello world"));
    }

    #[test]
    fn reads_the_text_drawn_in_an_image_file() {
        let Some(longest) = platform::longest_readable_side() else {
            return;
        };
        let folder = std::env::temp_dir().join(format!("mimiq-text-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let [svg, png, broken] = ["a.svg", "a.png", "b.png"].map(|name| folder.join(name));
        std::fs::write(&svg, INVOICE).unwrap();
        std::fs::write(&png, storage::draw_svg(INVOICE, &[]).unwrap()).unwrap();
        std::fs::write(&broken, "not an image").unwrap();
        let read =
            [&svg, &png, &broken, &folder.join("gone.png")].map(|path| read_file(path, longest));
        std::fs::remove_dir_all(&folder).unwrap();
        let text = || Some("Invoice 2048\nHello world".to_owned());
        assert_eq!(read, [text(), text(), None, None]);
    }
}
