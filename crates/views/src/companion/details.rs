//! A clip's details: all of its content, larger, and what is known about it. Opened from the
//! clip's menu, the clip's row unfolds into it, and it folds back into the row.

use std::cell::Cell;
use std::cmp::Reverse;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, Context, Div, Hsla, Image, ImageFormat, ImageSource, InteractiveElement,
    IntoElement, MouseButton, ObjectFit, ParentElement, SharedString, Stateful,
    StatefulInteractiveElement, Styled, StyledImage, Transformation, Window, canvas,
    container_query, div, img, percentage, prelude::FluentBuilder, px, rgba,
};
use jiff::Timestamp;
use jiff::tz::TimeZone;
use state::{
    Clip, Clips, Color, Kind, LargeImage, LinkPage, RichText, Source, Words, is_image_file,
};
use ui::{ActiveTheme, IconName, Spring, icon};

use super::excerpt::{Excerpt, Marked};
use super::panel::Scrolled;
use super::panel::{
    self, BORDER, COG, FOOTER_HEIGHT, HEADER_INSET, ROW_TEXT_SIZE, SMALL_TEXT_SIZE,
};
use super::rig::Rig;
use super::{COPIED_FOR, Companion, lerp, motion, rich};

/// What the row shows is gone by the time it is this far unfolded.
const ROW_GONE_AT: f32 = 0.3;
/// How far below its place each thing on the page comes in from, and the preview's text.
const ITEM_RISE: f32 = 14.;
const WORDS_RISE: f32 = 8.;
/// The back button waits for the box's top to be this close to the panel's, not to be cut by it.
const BACK_ROOM: f32 = 10.;
const INSET: f32 = 10.;
const GAP: f32 = 10.;
// The footer's pills.
const BUTTON_PADDING: f32 = 11.;
const BUTTON_GAP: f32 = 6.;
const BUTTON_ICON: f32 = 12.;
const BUTTONS_GAP: f32 = 6.;
const NOTATION_LABEL_WIDTH: f32 = 46.;
const NOTATION_ICON: f32 = 12.;
// Hover group: a notation's copy icon lights up over its line.
const NOTATION: &str = "notation";
// Hover group: the chevron lights up over the line that unfolds what is under it.
const UNFOLDS: &str = "unfolds";
const CHEVRON: f32 = 12.;
const CHEVRON_GAP: f32 = 4.;
const PREVIEW_RADIUS: f32 = 10.;
/// An image clips itself to the corners: its frame's do not cut what it holds. Inside the
/// frame's border.
const IMAGE_RADIUS: f32 = PREVIEW_RADIUS - BORDER;
const PREVIEW_PADDING: f32 = 10.;
/// Between a link's page title and the link.
const LINK_GAP: f32 = 2.;
/// The tallest a preview gets: past it, an image shrinks and a text scrolls in its box.
const PREVIEW_MAX_HEIGHT: f32 = 220.;
/// The tallest an image gets over a file's name or its own text: with that line, the preview is
/// as tall as the others.
const IMAGE_OVER_LINE_MAX_HEIGHT: f32 = 181.;
/// Over and under an image file smaller than its place.
const SMALL_IMAGE_MARGIN: f32 = 24.;
const SWATCH_HEIGHT: f32 = 96.;
const INFO_ROW_HEIGHT: f32 = 30.;
const INFO_PADDING: f32 = 10.;
/// SVG code drawn in its line. A sixth of it is margin on each side, taken back on the right to
/// line up with the values above and below.
const INFO_DRAWING: f32 = 28.;
const INFO_DRAWING_MARGIN: f32 = INFO_DRAWING / 6.;
const APP_ICON: f32 = 14.;
const APP_ICON_GAP: f32 = 6.;
/// A link's image while it loads: most pages' images are this wide for their height.
const LINK_IMAGE_RATIO: f32 = 1.91;
/// Found, the image comes into focus from this blur as the loading text fades out.
const LINK_IMAGE_FADE: Duration = Duration::from_millis(400);
const LINK_IMAGE_BLUR: f32 = 2.;
/// The loading link image's glow, from dim to bright and back.
const LOADING_PULSE: f32 = 1.4;
const LOADING_OPACITY: [f32; 2] = [0.35, 0.8];
/// Past this, the text shown stops: laying out more would stall the frame.
const SHOWN_CHARS: usize = 20_000;
/// Past this, the files listed stop: each is looked at on the disk.
const SHOWN_FILES: usize = 100;
const FILE_ICON: f32 = 14.;
/// An image file's thumbnail, and the place of the others' icon.
const FILE_TILE: f32 = 20.;
const FILE_TILE_RADIUS: f32 = 4.;
/// Among several, a file's picture is as tall as its name and its folder under it.
const FILE_TILE_TALL: f32 = 32.;
const FILE_ICON_TALL: f32 = 20.;
const FILE_TILE_TALL_RADIUS: f32 = 6.;
const FILE_ROW_PADDING: f32 = 8.;
/// Its row, over the divider.
const FILE_ROW_TALL: f32 = 52.;
const FILE_IMAGE_RADIUS: f32 = 6.;
/// Between the row, lit up under the cursor, and the image.
const FILE_IMAGE_GAP: f32 = 4.;
/// Left over and under a row that opens, out of the fades at the page's edges.
const ROW_MARGIN: f32 = 20.;
/// How much of an image's text shows with it as its file's row opens.
const TEXT_PEEK: f32 = 40.;
/// The line under a file's name, where its folder is.
const FILE_FOLDER_HEIGHT: f32 = 16.;

pub struct Details {
    pub clip: Clip,
    /// An image clip's full image, and its size as PNG.
    pub image: Option<(Arc<Image>, usize)>,
    /// A web address's page image: looked for or not, found or not.
    pub link_image: Option<LinkPreview>,
    /// A link's page title, once found.
    pub title: Option<String>,
    /// A text as it looked where it was copied, when it did look like something.
    rich_text: Option<RichText>,
    /// The files copied, as found on the disk when the details opened.
    pub files: Vec<CopiedFile>,
    /// Among several files, the one whose row was opened last. It may be folding back.
    opened: Option<usize>,
    pub measured: Rc<Measured>,
    /// The row's place in the list, or the card's, when it was opened: it shrinks back there if
    /// the clip is no longer shown.
    pub from: [f32; 2],
    /// What the search found in it, as its row or its card shows it.
    pub excerpt: Option<Rc<Excerpt>>,
    /// Going back to the list: it stays until the list is back in place.
    pub closing: bool,
    /// The color's notation last copied, by its place among them, or the image's text, and when:
    /// it says so a moment.
    pub copied: Option<(usize, Instant)>,
}

/// The page's heights, as last laid out.
#[derive(Default)]
pub struct Measured {
    /// All that scrolls.
    content: Cell<f32>,
    preview: Cell<f32>,
    /// The text in the preview's box, or the files, their rows folded.
    text: Cell<f32>,
    /// The preview's box inside its border, whose width the text wraps at.
    inside: Cell<f32>,
    /// The text read in the image, unfolded.
    read_text: Cell<f32>,
}

/// From the panel's content edges to the back button and the footer's pills: concentric with
/// the panel's rounded corners, inside its border.
fn corner_inset(theme: &ui::Theme) -> f32 {
    f32::from(theme.metrics.panel_radius) - BORDER - COG / 2.
}

/// The band over the details, as tall as its back button in the corner, and the gap under it.
fn header_height(theme: &ui::Theme) -> f32 {
    corner_inset(theme) + COG + GAP
}

/// Where the details scroll, in a panel this tall.
pub fn scroll(details: Option<&Details>, panel_height: f32, cx: &App) -> panel::Scroll {
    let header = header_height(cx.theme());
    panel::Scroll {
        top: header,
        view: panel_height - 2. * BORDER - header - details.map_or(0., footer_height),
        content: details.map_or(0., |details| details.measured.content.get()),
        right: 0.,
    }
}

/// Where the text in the preview's box scrolls, with the page scrolled this far.
pub fn text_scroll(details: Option<&Details>, scrolled: f32, cx: &App) -> panel::Scroll {
    let folded = details.map_or(0., |details| details.measured.text.get());
    // What a file's row opens onto makes the box taller: the page scrolls it.
    let unfolded = details.map_or(0., Details::unfolded);
    panel::Scroll {
        top: header_height(cx.theme()) - scrolled + BORDER,
        view: folded.min(PREVIEW_MAX_HEIGHT - 2. * BORDER) + unfolded,
        content: folded + unfolded,
        right: INSET + BORDER,
    }
}

impl Details {
    pub fn new(
        clip: Clip,
        png: Option<Vec<u8>>,
        from: [f32; 2],
        excerpt: Option<Rc<Excerpt>>,
    ) -> Self {
        Self {
            image: png.map(|png| {
                let size = png.len();
                (Arc::new(Image::from_bytes(ImageFormat::Png, png)), size)
            }),
            link_image: Kind::is_web_address(&clip.content).then_some(LinkPreview::Offered),
            title: None,
            rich_text: None,
            files: if clip.kind == Kind::Files {
                Kind::paths(&clip.content)
                    .take(SHOWN_FILES)
                    .map(CopiedFile::at)
                    .collect()
            } else {
                Vec::new()
            },
            opened: None,
            clip,
            measured: Rc::default(),
            from,
            excerpt,
            closing: false,
            copied: None,
        }
    }
}

/// A file or folder of a `Files` clip.
pub struct CopiedFile {
    pub path: PathBuf,
    name: SharedString,
    found: Found,
    /// An image larger than its thumbnail, once it is read.
    image: Option<Arc<Image>>,
    /// The text read in an image copied with other files, the words searched marked.
    read_text: Option<Marked>,
    /// From 0 (folded) to 1 (open): an image's row among several, over the image and its text.
    row: Spring,
    /// How tall these are, as last laid out.
    under_row: Rc<Cell<f32>>,
}

enum Found {
    /// A file, this many bytes.
    File(u64),
    Folder,
    /// No longer there.
    Gone,
}

impl CopiedFile {
    fn at(path: &Path) -> Self {
        Self {
            path: path.to_owned(),
            // A drive's root has no name: it goes by its path.
            name: path
                .file_name()
                .unwrap_or(path.as_os_str())
                .to_string_lossy()
                .into_owned()
                .into(),
            found: match std::fs::metadata(path) {
                Ok(metadata) if metadata.is_dir() => Found::Folder,
                Ok(metadata) => Found::File(metadata.len()),
                Err(_) => Found::Gone,
            },
            image: None,
            read_text: None,
            row: Spring::new(0., motion::SLIDE),
            under_row: Rc::default(),
        }
    }

    fn is_there(&self) -> bool {
        matches!(self.found, Found::File(_))
    }
}

/// A link's page image, before it is looked for, while it is and once it is found.
pub enum LinkPreview {
    Offered,
    /// Looked for since then.
    Loading(Instant),
    Found {
        image: Arc<Image>,
        /// Its width over its height.
        ratio: f32,
        /// Since when it was looked for: the loading text glows on as it fades out.
        looked_since: Instant,
        found_at: Instant,
    },
    Missing,
}

impl Details {
    /// Takes the text read in the clip's images if it was since the details opened.
    pub fn follow(&mut self, clips: &Clips) {
        if self.clip.read_text.is_none() {
            let shown = clips.shown().iter().find(|clip| clip.id == self.clip.id);
            self.clip.read_text = shown.and_then(|clip| clip.read_text.clone());
            self.take_file_texts(clips);
        }
    }

    /// Takes the text read in each of several files, if they were.
    pub fn take_file_texts(&mut self, clips: &Clips) {
        if self.has_rows() && self.clip.read_text.is_some() {
            let words = Words::new(clips.query());
            for (place, text) in clips.file_texts(self.clip.id) {
                if let Some(file) = self.files.get_mut(place) {
                    file.read_text = Some(Marked::new(&words, text));
                }
            }
        }
    }

    pub fn take_rich_text(&mut self, clips: &Clips) {
        if matches!(self.clip.kind, Kind::Text | Kind::Code) {
            self.rich_text = clips.rich_text(self.clip.id, &shown_text(&self.clip.content));
        }
    }

    /// Several files are listed, a row each: an image's opens onto it.
    fn has_rows(&self) -> bool {
        self.files.len() > 1
    }

    /// The only file copied, still there.
    fn only_file(&self) -> Option<&CopiedFile> {
        match self.files.as_slice() {
            [file] if file.is_there() => Some(file),
            _ => None,
        }
    }

    /// Among several files, the one whose row is open, or still folding back.
    fn open_file(&self) -> Option<&CopiedFile> {
        self.files
            .get(self.opened?)
            .filter(|file| file.row.value() > 0.)
    }

    /// The file the footer's actions are about: the only one, or among several the one whose row
    /// is open. `None` when they are about all of them.
    pub fn picked_file(&self) -> Option<&Path> {
        let file = if self.has_rows() {
            self.open_file().filter(|file| file.row.target() > 0.)
        } else {
            self.files.first()
        };
        file.map(|file| file.path.as_path())
    }

    /// The text read in the clip's only image, or in the one a file's row is open onto, when it
    /// has some.
    pub fn read_text(&self) -> Option<&str> {
        if self.has_rows() {
            let text = self.open_file()?.read_text.as_ref()?;
            return Some(&text.text);
        }
        self.clip
            .read_text
            .as_deref()
            .filter(|text| !text.is_empty())
    }

    /// How much an action of the footer shows, from 0 to 1: those about the file whose row is open
    /// come and go with it.
    fn extra_shown(&self, extra: Extra) -> f32 {
        let of_row = matches!(extra, Extra::CopyText | Extra::Open);
        if !of_row || !self.has_rows() {
            return 1.;
        }
        let files = self.files.iter();
        files
            .filter(|file| extra == Extra::Open || file.read_text.is_some())
            .map(|file| file.row.value())
            .sum::<f32>()
            .clamp(0., 1.)
    }

    /// The text of the clip's only image, when the search found something in it.
    pub fn found_text(&self) -> Option<&Marked> {
        self.read_text()
            .filter(|_| !self.has_rows())
            .and(self.excerpt.as_ref()?.read_text.as_ref())
    }

    /// Among several files, the first one whose text holds the most of the words searched.
    pub fn found_row(&self, query: &str) -> Option<usize> {
        let words = Words::new(query);
        let found = self.files.iter().enumerate().filter_map(|(i, file)| {
            let text = file.read_text.as_ref().filter(|text| text.is_found())?;
            Some((words.count(&text.text), Reverse(i)))
        });
        found.max().map(|(_, Reverse(i))| i)
    }

    /// Opens the row of a file onto its image, or folds it back. The others fold back: only one
    /// is open at a time. Whether it opens.
    pub fn toggle_row(&mut self, i: usize, cx: &App) -> bool {
        let opens = self
            .files
            .get(i)
            .is_some_and(|file| file.row.target() == 0.);
        for file in &mut self.files {
            file.row.to_with(0., motion::QUICK);
        }
        self.copied = None;
        if opens {
            self.expect_under_row(i, cx);
            self.files[i].row.to_with(1., motion::SLIDE);
        }
        opens
    }

    /// Opens the row of a file at once.
    pub fn open_row(&mut self, i: usize, cx: &App) {
        self.expect_under_row(i, cx);
        self.files[i].row.jump(1.);
    }

    fn expect_under_row(&mut self, i: usize, cx: &App) {
        self.opened = Some(i);
        let file = &self.files[i];
        if file.under_row.get() == 0. {
            file.under_row.set(self.about_under_row(i, cx));
        }
    }

    /// About how tall what a file's row opens onto is: its image, and the start of its text.
    fn about_under_row(&self, i: usize, cx: &App) -> f32 {
        let file = &self.files[i];
        let width = self.measured.inside.get() - 2. * INFO_PADDING;
        let image = PreviewImage::of_file(file, cx)
            .filter(|_| width > 0.)
            .map_or(IMAGE_OVER_LINE_MAX_HEIGHT, |image| image.height(width));
        let text = file.read_text.as_ref().map_or(0., |_| TEXT_PEEK);
        FILE_IMAGE_GAP + image + text + INFO_PADDING
    }

    /// Where the files scroll in their box, and the page, `view` tall, to show the row of a file
    /// with its image, once it is open and the others folded.
    pub fn scrolled_to_row(&self, i: usize, view: f32, scrolled: [f32; 2], cx: &App) -> [f32; 2] {
        let rows = self.files.len();
        row_in_view([i, rows], self.about_under_row(i, cx), view, scrolled)
    }

    pub fn step(&mut self, dt: f32) {
        for file in &mut self.files {
            file.row.step(dt);
        }
    }

    /// How tall what the files' rows are open onto is, as far as they are.
    fn unfolded(&self) -> f32 {
        let files = self.files.iter();
        files
            .map(|file| file.under_row.get() * file.row.value().max(0.))
            .sum()
    }

    /// How much taller the page still gets as something unfolds in it, or shorter as it folds
    /// back. `None` when nothing does.
    pub fn left_to_unfold(&self, read_text: &Spring) -> Option<f32> {
        let rows = self.files.iter();
        let mut moving = rows
            .map(|file| (&file.row, file.under_row.get()))
            .chain([(read_text, self.measured.read_text.get())])
            .filter(|(spring, _)| !spring.is_at_rest())
            .peekable();
        moving.peek()?;
        let left = moving.map(|(spring, height)| height * (spring.target() - spring.value()));
        Some(left.sum())
    }

    /// A file to read larger than its thumbnail: an image that was not yet.
    pub fn unread_image(&self, i: usize) -> Option<&Path> {
        let file = self.files.get(i)?;
        let unread = file.image.is_none() && file.is_there() && is_image_file(&file.path);
        unread.then_some(&file.path)
    }

    pub fn set_file_image(&mut self, i: usize, image: LargeImage) {
        if let Some(file) = self.files.get_mut(i) {
            file.image = Some(large_image(image));
        }
    }

    pub fn set_link_page(&mut self, page: LinkPage) {
        self.title = page.title;
        let looked_since = match self.link_image {
            Some(LinkPreview::Loading(since)) => since,
            _ => Instant::now(),
        };
        self.link_image = Some(match page.image {
            Some(image) => LinkPreview::Found {
                looked_since,
                ratio: image.width as f32 / image.height.max(1) as f32,
                image: large_image(image),
                found_at: Instant::now(),
            },
            None => LinkPreview::Missing,
        });
    }
}

/// [`Details::scrolled_to_row`] for the row `i` of so many, over what is `under_row`. Both
/// scroll no more than it takes.
fn row_in_view(
    [i, rows]: [usize; 2],
    under_row: f32,
    view: f32,
    [list, page]: [f32; 2],
) -> [f32; 2] {
    let end = |rows: usize| rows as f32 * (FILE_ROW_TALL + BORDER);
    let (top, bottom) = (end(i), end(i + 1));
    let list_bottom = (bottom + ROW_MARGIN).min(end(rows) - BORDER);
    let list = list
        .max(list_bottom - (PREVIEW_MAX_HEIGHT - 2. * BORDER))
        .min(top);
    let scrolled = (list + page)
        .max(bottom + under_row + ROW_MARGIN - view)
        .min((top - ROW_MARGIN).max(0.));
    [list, (scrolled - list).max(0.)]
}

fn large_image(image: LargeImage) -> Arc<Image> {
    let format = if image.png {
        ImageFormat::Png
    } else {
        ImageFormat::Jpeg
    };
    Arc::new(Image::from_bytes(format, image.bytes))
}

/// Where the details grow from, in the panel's content: the clip's row or card, as `[left, top,
/// width, height]`, and its tile or preview in it, from its corner.
#[derive(Clone, Copy, Debug)]
pub struct Origin {
    pub bounds: [f32; 4],
    pub tile: [f32; 4],
    pub tile_radius: f32,
    /// A card in the grid: its preview shows more than a row's tile.
    pub card: bool,
}

/// The details' page, in the panel's content `size`: a header like the list's, the content
/// scrolling under it, and a footer if the clip has actions of its own. The clip's `row`, or
/// card, laid out as listed, unfolds into it from `origin`.
pub fn render(
    details: &Details,
    rig: &Rig,
    size: [f32; 2],
    row: Div,
    origin: Origin,
    cx: &Context<Companion>,
) -> impl IntoElement {
    let theme = cx.theme();
    let colors = theme.colors;
    let clip = &details.clip;
    let id = clip.id;
    let closing = details.closing;

    let unfold = &rig.page;
    let unfolded = unfold.unfolded();
    let settled = unfold.is_settled();
    let mut items = unfold.items();
    let [left, top, box_width, box_height] = unfold.bounds(origin.bounds, size);
    let radius = lerp(
        f32::from(theme.metrics.row_radius),
        rig.geometry.panel_radius - BORDER,
        unfolded,
    );
    // The row's highlight fades into the body.
    let highlight = Hsla {
        a: colors.row_hover.a * (1. - unfolded),
        ..colors.row_hover
    };

    let corner_inset = corner_inset(theme);
    // Back to the list, a pill like the footer's, under the clip's kind.
    let back_shown = items.next().unwrap_or(1.);
    let back = button(
        "details-back",
        IconName::ChevronLeft,
        label(details),
        closing,
        cx,
    );
    let back = coming_in(
        back,
        back_shown.min(1.) * (1. - top / BACK_ROOM).clamp(0., 1.),
    )
    .flex_none()
    .when(!closing, |back| {
        back.on_click(cx.listener(|this, _, _, _| this.close_details()))
    });
    let header = div()
        .flex_none()
        .h(px(header_height(theme)))
        .pt(px(corner_inset))
        .pl(px(corner_inset))
        .pr(px(HEADER_INSET.1))
        .flex()
        .items_start()
        .text_color(colors.text)
        .child(back);

    let scrolled = rig.details_scroll.value();
    let scroll = scroll(Some(details), size[1] + 2. * BORDER, cx);
    let measured = &details.measured;
    let has_footer = extras(details).next().is_some();
    let content = div()
        .absolute()
        .top(px(-scrolled))
        .left_0()
        .right_0()
        .px(px(INSET))
        .when(has_footer, |content| content.pb(px(INSET)))
        .flex()
        .flex_col()
        .gap(px(GAP))
        .child(measure({
            let measured = measured.clone();
            move |height| measured.content.set(height)
        }))
        // Hidden while the row's tile grows into it, and measured for that.
        .child(
            div()
                .relative()
                .when(!settled, |preview| preview.opacity(0.))
                .child(measure({
                    let measured = measured.clone();
                    move |height| measured.preview.set(height)
                }))
                .child(preview(
                    details,
                    size[0] - 2. * INSET,
                    [scrolled, rig.text_scroll.value()],
                    rig.text_scrollbar.value().clamp(0., 1.),
                    rig.read_text.value(),
                    cx,
                )),
        )
        .children(notations(details, &mut items, cx))
        .child(info(details, &mut items, cx));
    let body =
        div()
            .id("details-body")
            .flex_1()
            .min_h_0()
            .relative()
            .overflow_hidden()
            .on_scroll(cx.listener(|this, event, _, cx| {
                panel::scroll_wheel(this, Scrolled::Details, event, cx)
            }))
            .child(content)
            // Only as wide as the content: without a footer, they would show past the panel's
            // rounded corners.
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(px(INSET))
                    .right(px(INSET))
                    .children(panel::edge_fades(
                        [scrolled, scroll.max() - scrolled],
                        [1., 1.],
                        colors.body,
                    )),
            );

    // Concentric with the panel's rounded corner, as the list's cog.
    let extras = extras(details).map(|extra| {
        let id_name = match extra {
            Extra::CopyText => "details-copy-text",
            Extra::Open => "details-open",
            Extra::ShowInFolder => "details-show",
            Extra::OpenPage => "details-open-page",
        };
        let (glyph, label) = if extra == Extra::CopyText && just_copied(details, 0) {
            (IconName::Check, "Copied")
        } else {
            (extra.icon(), extra.label())
        };
        let shown = items.next().unwrap_or(1.);
        coming_in(button(id_name, glyph, label, closing, cx), shown)
            .opacity(shown.clamp(0., 1.) * details.extra_shown(extra))
            .when(!closing, |button| {
                button.on_click(cx.listener(move |this, _, _, cx| this.run_extra(id, extra, cx)))
            })
    });
    let footer = div()
        .flex_none()
        .h(px(footer_height(details)))
        .pr(px(corner_inset))
        .pb(px(corner_inset))
        .flex()
        .items_end()
        .justify_end()
        .gap(px(BUTTONS_GAP))
        .children(extras);

    // It stands still in the panel: the box's edges uncover it as they part.
    let page = div()
        .absolute()
        .top(px(-top))
        .left(px(-left))
        .w(px(size[0]))
        .h(px(size[1]))
        .flex()
        .flex_col()
        .text_color(colors.text)
        .child(header)
        .child(body)
        .child(footer)
        .when(!closing, |page| {
            page.children(panel::scrollbar(
                Scrolled::Details,
                scroll,
                scrolled,
                rig.scrollbar.value().clamp(0., 1.),
                cx,
            ))
        });

    let in_box = || {
        div()
            .absolute()
            .left(px(left))
            .top(px(top))
            .w(px(box_width))
            .h(px(box_height))
            .overflow_hidden()
    };
    let unfolding = in_box()
        .id("details")
        .rounded(px(radius))
        .bg(colors.body.blend(highlight))
        // In the list's place, it takes the mouse from it until it goes back.
        .when(!closing, |details| {
            details
                .occlude()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
        })
        .child(page);

    let place = preview_place(details, rig, size, cx);
    let [from_left, from_top, row_width, row_height] = origin.bounds;
    let [tile_left, tile_top, tile_width, tile_height] = origin.tile;
    let tile = [
        from_left + tile_left,
        from_top + tile_top,
        tile_width,
        tile_height,
    ];
    let grown = unfold.preview(tile, place.bounds);
    let row_shown = fading(unfolded);
    let row = (row_shown > 0.).then(|| {
        let [grown_left, grown_top, grown_width, grown_height] = grown;
        // A card's line stays under its growing preview. A row's text keeps to its tile's right,
        // which pushes it out.
        let row = if origin.card {
            row.left(px(grown_left - tile_left - left))
                .w(px(row_width + grown_width - tile_width))
                .h(px(row_height + grown_height - tile_height))
        } else {
            row.left(px(grown_left + grown_width - tile_left - tile_width - left))
                .w(px(row_width))
        };
        in_box().child(
            row.absolute()
                .top(px(grown_top - tile_top - top))
                .opacity(row_shown),
        )
    });
    div()
        .absolute()
        .inset_0()
        // Off the pixel grid, it glides to rest instead of sitting on its last pixel.
        .pixel_snap(false)
        .child(unfolding)
        .when(!settled, |page| {
            page.child(growing_preview(details, rig, origin, &place, grown, cx))
        })
        .children(row)
}

/// `item` of the page, come in this far: it rises to its place as it fades in.
fn coming_in<E: Styled>(item: E, shown: f32) -> E {
    item.relative()
        .top(px((1. - shown) * ITEM_RISE))
        .opacity(shown.clamp(0., 1.))
}

/// Notes the height its parent is laid out at.
fn measure(height: impl Fn(f32) + 'static) -> impl IntoElement {
    canvas(
        move |bounds, _, _| height(f32::from(bounds.size.height)),
        |_, _, _, _| {},
    )
    .absolute()
    .size_full()
}

/// `frame`, noting how wide it is inside its border.
fn noting_inside(frame: Div, details: &Details) -> Div {
    let measured = details.measured.clone();
    frame.relative().child(
        canvas(
            move |bounds, _, _| measured.inside.set(f32::from(bounds.size.width)),
            |_, _, _, _| {},
        )
        .absolute()
        .size_full(),
    )
}

/// How far what the row shows still does, grown this far.
fn fading(grown: f32) -> f32 {
    (1. - grown / ROW_GONE_AT).clamp(0., 1.)
}

/// Where the preview is on the page, as far as the body shows it.
struct PreviewPlace {
    /// In the panel's content, as `[left, top, width, height]`.
    bounds: [f32; 4],
    /// How much of its top is scrolled out of sight.
    hidden: f32,
}

/// Its height comes from the last layout.
fn preview_place(details: &Details, rig: &Rig, size: [f32; 2], cx: &App) -> PreviewPlace {
    let header = header_height(cx.theme());
    let top = header - rig.details_scroll.value();
    let bottom = (top + details.measured.preview.get()).min(size[1] - footer_height(details));
    let shown_top = top.max(header);
    PreviewPlace {
        bounds: [
            INSET,
            shown_top,
            size[0] - 2. * INSET,
            (bottom - shown_top).max(0.),
        ],
        hidden: shown_top - top,
    }
}

/// The row's tile, or the card's preview, on its way from `origin` to the preview's `place`,
/// `bounds` so far.
fn growing_preview(
    details: &Details,
    rig: &Rig,
    origin: Origin,
    place: &PreviewPlace,
    bounds: [f32; 4],
    cx: &Context<Companion>,
) -> impl IntoElement {
    let widened = rig.page.widened();
    let grown = rig.page.grown().max(0.);
    let words = rig.page.words();
    let theme = cx.theme();
    let colors = theme.colors;
    let clip = &details.clip;

    let width = place.bounds[2];
    let rounded = |tile: f32, preview: f32| lerp(tile, preview, rig.page.unfolded());
    let radius = rounded(origin.tile_radius, PREVIEW_RADIUS);
    let inner = radius - BORDER;
    // As wide as the preview's text, which wraps there: a border is not quite `BORDER` wide
    // on the device's pixels, and a line that just fits would wrap a word earlier.
    let inside = match details.measured.inside.get() {
        measured if measured > 0. => measured,
        _ => width - 2. * BORDER,
    };

    let frame = preview_frame(&colors)
        .relative()
        .size_full()
        .rounded(px(radius));
    // Laid out as in the card, it stays so as it fades.
    let card_content = div()
        .absolute()
        .top_0()
        .left_0()
        .w(px(origin.tile[2] - 2. * BORDER))
        .h(px(origin.tile[3] - 2. * BORDER))
        .opacity(fading(widened))
        .child(panel::card_content(clip, details.excerpt.as_deref(), theme));
    let growing_text = div()
        .absolute()
        .top(px((1. - words) * WORDS_RISE
            - place.hidden
            - rig.text_scroll.value()))
        .left_0()
        .w(px(inside))
        .opacity(words)
        .child(text_contents(details, width, cx));
    // From the tile's crop to the whole image, fit in its place, its corners this round.
    let growing_image = |source: ImageSource, fit: ObjectFit, [top, bottom]: [f32; 2]| {
        div()
            .absolute()
            .size_full()
            .child(
                img(source.clone())
                    .absolute()
                    .size_full()
                    .object_fit(ObjectFit::Cover)
                    .rounded_t(px(top))
                    .rounded_b(px(bottom))
                    .opacity(1. - widened),
            )
            .child(
                img(source)
                    .absolute()
                    .size_full()
                    .object_fit(fit)
                    .rounded_t(px(top))
                    .rounded_b(px(bottom))
                    .opacity(widened),
            )
            .children(
                details
                    .excerpt
                    .as_ref()
                    .filter(|_| origin.card)
                    .and_then(|excerpt| panel::found_label(excerpt, &colors))
                    .map(|label| label.opacity(fading(widened))),
            )
    };
    let frame = match clip.kind {
        // The image takes the whole tile, then leaves its place to what is under it.
        Kind::Image | Kind::Files if let Some(image) = PreviewImage::of(details, cx) => {
            let corners = image
                .corners(inside)
                .map(|corner| rounded(origin.tile_radius - BORDER, corner));
            let image_height = lerp(origin.tile[3] - 2. * BORDER, image.height(inside), grown);
            let hidden = place.hidden * grown;
            frame
                .child(
                    div()
                        .absolute()
                        .top(px(-hidden))
                        .left_0()
                        .right_0()
                        .h(px(image_height))
                        .child(growing_image(image.source, image.fit, corners)),
                )
                .child(
                    div()
                        .absolute()
                        .top(px(image_height - hidden))
                        .left_0()
                        .w(px(inside))
                        .opacity(words)
                        .children(under_image(details, rig.read_text.value(), cx)),
                )
        }
        Kind::Color => frame
            .when_some(Kind::color(&clip.content), |frame, hex| {
                panel::swatch(frame, rgba(hex).into(), inner, &colors)
            })
            .when(origin.card, |frame| frame.child(card_content)),
        // The glyph, or the card's content, gives way to the text, laid out as in the preview and
        // revealed.
        _ if origin.card => frame.child(card_content).child(growing_text),
        _ => frame
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .opacity(fading(widened))
                    .children(panel::tile_glyph(clip, &colors)),
            )
            .child(growing_text),
    };
    div()
        .absolute()
        .left(px(bounds[0]))
        .top(px(bounds[1]))
        .w(px(bounds[2]))
        .h(px(bounds[3]))
        .child(frame)
}

/// What is done with a clip besides copying and pasting it, as its kind allows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Extra {
    /// The text read in an image, or in the file shown large.
    CopyText,
    /// A link in the browser, an image or a file with its app.
    Open,
    /// Files in an Explorer window on their folder, or only the one whose row is open.
    ShowInFolder,
    /// The web page it was copied from, in the browser.
    OpenPage,
}

impl Extra {
    fn icon(self) -> IconName {
        match self {
            Self::CopyText => IconName::Copy,
            Self::Open | Self::OpenPage => IconName::ArrowUpRightFromSquare,
            Self::ShowInFolder => IconName::Folder,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::CopyText => "Copy text",
            Self::Open => "Open",
            Self::ShowInFolder => "Show in folder",
            Self::OpenPage => "Open page",
        }
    }
}

/// What the footer offers, as the clip's kind allows and from what was found on the disk: a file
/// only if it is still there, alone or with its row open, a folder if any of the files is.
fn extras(details: &Details) -> impl Iterator<Item = Extra> + use<> {
    let clip = &details.clip;
    let there = details
        .files
        .iter()
        .any(|file| !matches!(file.found, Found::Gone));
    let (open, show) = match clip.kind {
        Kind::Link => (true, false),
        Kind::Image => (clip.image.is_some(), false),
        Kind::Files => (
            there && (!details.has_rows() || details.open_file().is_some()),
            there,
        ),
        Kind::Text | Kind::Code | Kind::Color => (false, false),
    };
    let has_text = details.read_text().is_some();
    [
        (Extra::CopyText, has_text),
        (Extra::Open, open),
        (Extra::ShowInFolder, show),
        (Extra::OpenPage, clip.source_page.is_some()),
    ]
    .into_iter()
    .filter_map(|(extra, offered)| offered.then_some(extra))
}

/// Without actions, only the margin under the content is left of the footer.
fn footer_height(details: &Details) -> f32 {
    if extras(details).next().is_some() {
        FOOTER_HEIGHT
    } else {
        INSET
    }
}

/// A pill of the footer. Once the page is on its way out, it no longer takes the mouse.
fn button(
    id: &'static str,
    name: IconName,
    label: &'static str,
    closing: bool,
    cx: &Context<Companion>,
) -> Stateful<Div> {
    let colors = cx.theme().colors;
    div()
        .id(id)
        .h(px(COG))
        .px(px(BUTTON_PADDING))
        .flex()
        .items_center()
        .gap(px(BUTTON_GAP))
        .rounded_full()
        .bg(colors.chip)
        .text_size(px(SMALL_TEXT_SIZE))
        .font_weight(gpui::FontWeight::MEDIUM)
        .when(!closing, |button| {
            button
                .cursor_pointer()
                .hover(|button| button.bg(colors.chip_hover))
        })
        .child(icon(name, colors.text).size(px(BUTTON_ICON)))
        .child(label)
}

/// Whether the color's notation in this place, or the image's text, was copied a moment ago.
fn just_copied(details: &Details, notation: usize) -> bool {
    details
        .copied
        .is_some_and(|(copied, at)| copied == notation && at.elapsed() < COPIED_FOR)
}

/// A color in each notation, a line each, copied with a click. The next of the page's `items`
/// to come in are the box, then its lines.
fn notations(
    details: &Details,
    items: &mut impl Iterator<Item = f32>,
    cx: &Context<Companion>,
) -> Option<impl IntoElement> {
    let clip = &details.clip;
    let color = Color::parse(&clip.content).filter(|_| clip.kind == Kind::Color)?;
    let colors = cx.theme().colors;
    let (id, closing) = (clip.id, details.closing);
    let notations = color.notations();
    let last = notations.len() - 1;
    let inner_radius = px(PREVIEW_RADIUS - BORDER);
    Some(
        coming_in(div(), items.next().unwrap_or(1.))
            .rounded(px(PREVIEW_RADIUS))
            .border_1()
            .border_color(colors.tile_border)
            .text_size(px(SMALL_TEXT_SIZE))
            .children(
                notations
                    .into_iter()
                    .enumerate()
                    .map(move |(i, (label, notation))| {
                        let copied = just_copied(details, i);
                        let shown = notation.clone();
                        coming_in(div(), items.next().unwrap_or(1.))
                            .id(("notation", i))
                            .group(NOTATION)
                            .h(px(INFO_ROW_HEIGHT))
                            .px(px(INFO_PADDING))
                            .flex()
                            .items_center()
                            .gap(px(GAP))
                            // Its hover stays inside the card's rounded corners.
                            .when(i == 0, |line| line.rounded_t(inner_radius))
                            .when(i == last, |line| line.rounded_b(inner_radius))
                            .when(i < last, |line| {
                                line.border_b_1().border_color(colors.divider)
                            })
                            .when(!closing, |line| {
                                line.cursor_pointer()
                                    .hover(|line| line.bg(colors.row_hover))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.copy_notation(id, i, notation.clone(), cx)
                                    }))
                            })
                            .child(
                                div()
                                    .flex_none()
                                    .w(px(NOTATION_LABEL_WIDTH))
                                    .text_color(colors.text_muted)
                                    .child(label),
                            )
                            .child(div().flex_1().min_w_0().truncate().child(shown))
                            .child(
                                icon(
                                    if copied {
                                        IconName::Check
                                    } else {
                                        IconName::Copy
                                    },
                                    if copied {
                                        colors.text
                                    } else {
                                        colors.text_faint
                                    },
                                )
                                .flex_none()
                                .size(px(NOTATION_ICON))
                                .group_hover(NOTATION, |icon| icon.text_color(colors.text)),
                            )
                    }),
            ),
    )
}

/// The clip's content, whole: its text, its image as large as fits, its color.
/// `scrolled` is how far the page and the text in its box are, and `scrollbar_shown` how much
/// the text's scrollbar shows. The text read in its image is `unfolded` this far.
fn preview(
    details: &Details,
    width: f32,
    [page_scrolled, text_scrolled]: [f32; 2],
    scrollbar_shown: f32,
    unfolded: f32,
    cx: &Context<Companion>,
) -> AnyElement {
    let colors = cx.theme().colors;
    let clip = &details.clip;
    let frame = preview_frame(&colors);
    match clip.kind {
        Kind::Image | Kind::Files if let Some(image) = PreviewImage::of(details, cx) => {
            let inside = width - 2. * BORDER;
            let height = image.height(inside);
            let [top, bottom] = image.corners(inside);
            noting_inside(frame, details)
                .child(
                    img(image.source)
                        .w_full()
                        .h(px(height))
                        .object_fit(image.fit)
                        .rounded_t(px(top))
                        .rounded_b(px(bottom)),
                )
                .children(under_image(details, unfolded, cx))
                .into_any_element()
        }
        Kind::Image => frame.h(px(PREVIEW_MAX_HEIGHT)).into_any_element(),
        Kind::Color => frame
            .h(px(SWATCH_HEIGHT))
            .when_some(Kind::color(&clip.content), |frame, hex| {
                panel::swatch(frame, rgba(hex).into(), PREVIEW_RADIUS - BORDER, &colors)
            })
            .into_any_element(),
        Kind::Link => noting_inside(frame, details)
            .child(text_contents(details, width, cx))
            .into_any_element(),
        // At most so tall, the rest scrolling in the box.
        Kind::Text | Kind::Code | Kind::Files => {
            let scroll = text_scroll(Some(details), page_scrolled, cx);
            let max = scroll.max();
            let inner = PREVIEW_RADIUS - BORDER;
            let [top, bottom] = panel::edge_fades(
                [text_scrolled, max - text_scrolled],
                [1., 1.],
                colors.body.blend(colors.tile),
            );
            let unfolded = details.unfolded();
            noting_inside(frame, details)
                .max_h(px(PREVIEW_MAX_HEIGHT + unfolded))
                .on_scroll(
                    cx.listener(|this, event, _, cx| {
                        this.scroll_text(panel::wheel_delta(event), cx)
                    }),
                )
                .child(
                    div()
                        .relative()
                        .top(px(-text_scrolled))
                        .child(measure({
                            let measured = details.measured.clone();
                            move |height| measured.text.set(height - unfolded)
                        }))
                        .child(text_contents(details, width, cx)),
                )
                .when(max > 0., |frame| {
                    frame
                        .child(top.rounded_t(px(inner)))
                        .child(bottom.rounded_b(px(inner)))
                })
                // Next to the page's, which scrolls what a row is open onto, it would be one too many.
                .when(!details.closing && unfolded == 0., |frame| {
                    frame.children(panel::scrollbar(
                        Scrolled::Text,
                        scroll,
                        text_scrolled,
                        scrollbar_shown,
                        cx,
                    ))
                })
                .into_any_element()
        }
    }
}

fn preview_frame(colors: &ui::Colors) -> Div {
    div()
        .rounded(px(PREVIEW_RADIUS))
        .bg(colors.tile)
        .border_1()
        .border_color(colors.tile_border)
        .overflow_hidden()
}

/// An image, or its thumbnail until it is there: read, it still takes a few frames to be
/// decoded.
fn image_source(image: Option<Arc<Image>>, thumbnail: Arc<Image>) -> ImageSource {
    let Some(image) = image else {
        return thumbnail.into();
    };
    ImageSource::from(move |window: &mut Window, cx: &mut App| {
        let decoded = image.clone().use_render_image(window, cx);
        decoded
            .or_else(|| thumbnail.clone().use_render_image(window, cx))
            .map(Ok)
    })
}

/// The image a preview shows: an image clip's, or a file copied.
struct PreviewImage {
    source: ImageSource,
    size: [f32; 2],
    fit: ObjectFit,
    /// A file's name or its own text is under it.
    over_line: bool,
}

impl PreviewImage {
    fn of(details: &Details, cx: &App) -> Option<Self> {
        if let Some(file) = details.only_file() {
            return Self::of_file(file, cx);
        }
        let image = details.clip.image.as_ref()?;
        let full = details.image.as_ref().map(|(full, _)| full.clone());
        Some(Self {
            source: image_source(full, panel::thumbnail_image(&image.thumbnail)),
            size: [image.width, image.height].map(|side| side.max(1) as f32),
            fit: ObjectFit::Contain,
            over_line: details.read_text().is_some(),
        })
    }

    fn of_file(file: &CopiedFile, cx: &App) -> Option<Self> {
        let clips = Clips::global(cx);
        let clips = clips.read(cx);
        let thumbnail = panel::thumbnail_image(clips.file_image(&file.path)?);
        Some(Self {
            source: image_source(file.image.clone(), thumbnail),
            size: clips.file_image_size(&file.path)?.map(|side| side as f32),
            // An icon's file is often small: enlarged, it would be a blur.
            fit: ObjectFit::ScaleDown,
            over_line: true,
        })
    }

    /// How tall its place is in a preview `width` wide inside.
    fn height(&self, width: f32) -> f32 {
        let [own_width, own_height] = self.size;
        let max = if self.over_line {
            IMAGE_OVER_LINE_MAX_HEIGHT
        } else {
            PREVIEW_MAX_HEIGHT - 2. * BORDER
        };
        let height = (width * own_height / own_width).min(max);
        match self.fit {
            ObjectFit::ScaleDown => height.min(own_height + 2. * SMALL_IMAGE_MARGIN),
            _ => height,
        }
    }

    /// How round its top and bottom corners are there, where they meet the preview's.
    fn corners(&self, width: f32) -> [f32; 2] {
        let [own_width, own_height] = self.size;
        let height = self.height(width);
        if self.is_small(width) {
            [0., 0.]
        } else if !self.over_line || width * own_height / own_width > height {
            [IMAGE_RADIUS, IMAGE_RADIUS]
        } else {
            [IMAGE_RADIUS, 0.]
        }
    }

    /// Whether it is left smaller than its place there.
    fn is_small(&self, width: f32) -> bool {
        let [own_width, own_height] = self.size;
        matches!(self.fit, ObjectFit::ScaleDown)
            && own_width < width
            && own_height < self.height(width)
    }
}

/// Points down over what is folded, up over what is unfolded.
fn chevron(unfolded: f32, colors: &ui::Colors) -> impl IntoElement {
    let turn = 0.75 - unfolded.clamp(0., 1.) / 2.;
    icon(IconName::ChevronLeft, colors.text_muted)
        .size(px(CHEVRON))
        .group_hover(UNFOLDS, |icon| icon.text_color(colors.text))
        .with_transformation(Transformation::rotate(percentage(turn)))
}

/// The line under the preview's image: the file's name, and what unfolds the text read in the
/// image, `unfolded` this far under it. `None` when there is neither.
fn under_image(details: &Details, unfolded: f32, cx: &Context<Companion>) -> Option<Div> {
    let colors = cx.theme().colors;
    let text = details.read_text();
    let file = details.files.first();
    let label = match file {
        Some(file) => div().child(file.name.clone()),
        None => {
            text?;
            div().text_color(colors.text_muted).child("Text in image")
        }
    };
    let unfolded = unfolded.max(0.);
    let folded = unfolded < 0.01;
    let line = div()
        .id("details-read-text")
        .group(UNFOLDS)
        .px(px(INFO_PADDING))
        .py(px(FILE_ROW_PADDING))
        .flex()
        .items_center()
        .gap(px(GAP))
        .text_size(px(ROW_TEXT_SIZE))
        .when(folded, |line| line.rounded_b(px(PREVIEW_RADIUS - BORDER)))
        .child(label.flex_1().min_w_0().truncate())
        .when(text.is_some(), |line| {
            line.child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(CHEVRON_GAP))
                    .text_size(px(SMALL_TEXT_SIZE))
                    .text_color(colors.text_muted)
                    .children(file.map(|_| "Text"))
                    .child(chevron(unfolded, &colors)),
            )
            .when(!details.closing, |line| {
                line.cursor_pointer()
                    .hover(|line| line.bg(colors.row_hover))
                    .on_click(cx.listener(|this, _, _, _| this.toggle_read_text()))
            })
        });
    let text = text.filter(|_| !folded).map(|text| {
        let measured = details.measured.clone();
        let text = match details.found_text() {
            Some(found) => found.render(&colors).into_any_element(),
            None => shown_text(text).into_any_element(),
        };
        div()
            .h(px(details.measured.read_text.get() * unfolded))
            .overflow_hidden()
            .opacity(unfolded.min(1.))
            .child(
                text_frame()
                    .relative()
                    .border_t_1()
                    .border_color(colors.divider)
                    .child(measure(move |height| measured.read_text.set(height)))
                    .child(text),
            )
    });
    Some(
        div()
            .border_t_1()
            .border_color(colors.tile_border)
            .child(line)
            .children(text),
    )
}

/// The text in a preview `width` wide. A link reads as its page's title, then itself, under
/// the page's image.
fn text_contents(details: &Details, width: f32, cx: &Context<Companion>) -> AnyElement {
    let colors = cx.theme().colors;
    let clip = &details.clip;
    match clip.kind {
        Kind::Link => {}
        Kind::Files => return files(details, width - 2. * BORDER, cx).into_any_element(),
        _ => return text_preview(details, cx).into_any_element(),
    }
    let link = SharedString::from(unbroken(shown_link(clip.content.trim())));
    div()
        .children(link_image(details, width - 2. * BORDER, cx))
        .child(
            text_frame()
                .flex()
                .flex_col()
                .gap(px(LINK_GAP))
                .map(|text| match &details.title {
                    Some(title) => text
                        .child(
                            div()
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .child(SharedString::from(title.clone())),
                        )
                        .child(
                            div()
                                .text_size(px(SMALL_TEXT_SIZE))
                                .text_color(colors.text_muted)
                                .child(link),
                        ),
                    None => text.child(link),
                }),
        )
        .into_any_element()
}

/// The files copied, a line each: its image or an icon, its name, and its size or what it is.
/// Several, each has its folder under its name, and an image's row opens onto it. Alone, its
/// size and its folder are in the info below. Their box is `width` wide inside.
fn files(details: &Details, width: f32, cx: &Context<Companion>) -> impl IntoElement {
    let colors = cx.theme().colors;
    let all = Kind::paths(&details.clip.content).count();
    let alone = all == 1;
    let more = all.saturating_sub(details.files.len());
    let clips = Clips::global(cx);
    let clips = clips.read(cx);
    let count = details.files.len() + usize::from(more > 0);
    let opens = |file: &CopiedFile| {
        details.has_rows() && file.is_there() && clips.file_image(&file.path).is_some()
    };
    let any_opens = details.files.iter().any(opens);
    let divided = |i: usize, line: Div| {
        line.when(i + 1 < count, |line| {
            line.border_b_1().border_color(colors.divider)
        })
    };
    let lines = details.files.iter().enumerate().map(|(i, file)| {
        let (glyph, what) = match file.found {
            Found::File(_) if alone => (IconName::File, None),
            Found::File(size) => (IconName::File, Some(bytes(size as usize))),
            Found::Folder if alone => (IconName::Folder, None),
            Found::Folder => (IconName::Folder, Some("Folder".to_owned())),
            Found::Gone => (IconName::File, Some("Missing".to_owned())),
        };
        let folder = file
            .path
            .parent()
            .filter(|_| !alone)
            .map(|folder| folder.to_string_lossy().into_owned());
        let name = div()
            .flex_1()
            .min_w_0()
            .child(div().truncate().child(file.name.clone()))
            .children(folder.map(|folder| {
                div()
                    .h(px(FILE_FOLDER_HEIGHT))
                    .text_size(px(SMALL_TEXT_SIZE))
                    .text_color(colors.text_muted)
                    .child(path(folder, false))
            }));
        let tile = div()
            .flex_none()
            .size(px(if alone { FILE_TILE } else { FILE_TILE_TALL }))
            .flex()
            .items_center()
            .justify_center()
            .map(|tile| {
                if let Some(png) = clips.file_image(&file.path) {
                    let radius = if alone {
                        FILE_TILE_RADIUS
                    } else {
                        FILE_TILE_TALL_RADIUS
                    };
                    tile.child(panel::thumbnail(png, radius).size_full())
                } else if let Some(png) = clips.file_icon(&file.path) {
                    tile.child(
                        img(Arc::new(Image::from_bytes(ImageFormat::Png, png.to_vec())))
                            .size_full()
                            .object_fit(ObjectFit::Contain),
                    )
                } else {
                    let size = if alone { FILE_ICON } else { FILE_ICON_TALL };
                    tile.child(icon(glyph, colors.text_muted).size(px(size)))
                }
            });
        let open = file.row.value().max(0.);
        let row = div()
            .id(("details-file", i))
            .group(UNFOLDS)
            .when(!alone, |row| row.h(px(FILE_ROW_TALL)))
            .px(px(INFO_PADDING))
            .py(px(FILE_ROW_PADDING))
            .flex()
            .items_center()
            .gap(px(GAP))
            .child(tile)
            .child(name)
            .children(what.map(|what| {
                div()
                    .flex_none()
                    .text_size(px(SMALL_TEXT_SIZE))
                    .text_color(colors.text_muted)
                    .child(what)
            }))
            // Without a chevron, its place: the sizes line up.
            .when(any_opens, |row| {
                let chevron = opens(file).then(|| chevron(open, &colors));
                row.child(div().flex_none().size(px(CHEVRON)).children(chevron))
            })
            .when(opens(file) && !details.closing, |row| {
                row.cursor_pointer()
                    // It stays inside the box's rounded corners.
                    .when(i == 0, |row| row.rounded_t(px(IMAGE_RADIUS)))
                    .when(i + 1 == count && open == 0., |row| {
                        row.rounded_b(px(IMAGE_RADIUS))
                    })
                    .hover(|row| row.bg(colors.row_hover))
                    .on_click(cx.listener(move |this, _, _, cx| this.toggle_file(i, cx)))
            });
        divided(i, div())
            .child(row)
            .children((open > 0.).then(|| under_row(file, open, width, cx)))
    });
    let more = (more > 0).then(|| {
        div()
            .px(px(INFO_PADDING))
            .py(px(FILE_ROW_PADDING))
            .text_size(px(SMALL_TEXT_SIZE))
            .text_color(colors.text_muted)
            .child(format!("And {more} more"))
    });
    div()
        .text_size(px(ROW_TEXT_SIZE))
        .children(lines)
        .children(more)
}

/// What a file's row opens onto, `open` this far: its image, and the text read in it.
fn under_row(file: &CopiedFile, open: f32, width: f32, cx: &App) -> Div {
    let colors = cx.theme().colors;
    let width = width - 2. * INFO_PADDING;
    let image = PreviewImage::of_file(file, cx).map(|image| {
        let radius = if image.is_small(width) {
            0.
        } else {
            FILE_IMAGE_RADIUS
        };
        let height = image.height(width);
        img(image.source)
            .flex_none()
            .w_full()
            .h(px(height))
            .object_fit(image.fit)
            .rounded(px(radius))
    });
    let height = file.under_row.clone();
    div()
        .h(px(height.get() * open))
        .overflow_hidden()
        .opacity(open.min(1.))
        .child(
            div()
                .relative()
                .px(px(INFO_PADDING))
                .pt(px(FILE_IMAGE_GAP))
                .pb(px(INFO_PADDING))
                .flex()
                .flex_col()
                .gap(px(INFO_PADDING))
                .child(measure(move |laid_out| height.set(laid_out)))
                .children(image)
                .children(file.read_text.as_ref().map(|text| text.render(&colors))),
        )
}

/// A link as shown, without its scheme nor the slash of a site alone: `x.com/zed/status/1`
/// for `https://x.com/zed/status/1`, `github.com` for `https://github.com/`.
pub(super) fn shown_link(link: &str) -> &str {
    let rest = link
        .strip_prefix("https://")
        .or_else(|| link.strip_prefix("http://"))
        .unwrap_or(link);
    rest.strip_suffix('/')
        .filter(|site| !site.contains('/'))
        .unwrap_or(rest)
}

/// `link` wrapping only where its line is full: GPUI would break it after a hyphen, leaving the
/// line half empty. The word joiners that prevent it show nothing.
fn unbroken(link: &str) -> String {
    const WORD_JOINER: char = '\u{2060}';
    link.chars()
        .flat_map(|c| [Some(c), c.is_ascii_punctuation().then_some(WORD_JOINER)])
        .flatten()
        .collect()
}

/// A link's page image, `width` wide, or where it will be while it loads, or the line that
/// loads it: the top of the link's box, over a divider.
fn link_image(details: &Details, width: f32, cx: &Context<Companion>) -> Option<AnyElement> {
    let colors = cx.theme().colors;
    let frame = div().w_full().border_b_1().border_color(colors.tile_border);
    let loading = |since: &Instant, fade: f32| {
        let age = since.elapsed().as_secs_f32();
        let pulse = (age * std::f32::consts::TAU / LOADING_PULSE).cos();
        let [dim, bright] = LOADING_OPACITY;
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(SMALL_TEXT_SIZE))
            .text_color(colors.text_faint)
            .child(
                div()
                    .opacity((dim + (bright - dim) * (0.5 - pulse / 2.)) * fade)
                    .child("Loading preview…"),
            )
    };
    match details.link_image.as_ref()? {
        LinkPreview::Offered => Some(
            frame
                .id("details-load-preview")
                .h(px(INFO_ROW_HEIGHT))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(SMALL_TEXT_SIZE))
                .text_color(colors.text_muted)
                .when(!details.closing, |line| {
                    line.cursor_pointer()
                        .hover(|line| line.text_color(colors.text))
                        .on_click(cx.listener(|this, _, _, cx| this.load_link_page(cx)))
                })
                .child("Load preview")
                .into_any_element(),
        ),
        LinkPreview::Loading(since) => Some(
            frame
                .relative()
                .h(px((width / LINK_IMAGE_RATIO).min(PREVIEW_MAX_HEIGHT)))
                .child(loading(since, 1.))
                .into_any_element(),
        ),
        LinkPreview::Found {
            image,
            ratio,
            looked_since,
            found_at,
        } => {
            let shown =
                ease_in_out(found_at.elapsed().as_secs_f32() / LINK_IMAGE_FADE.as_secs_f32());
            let blur = LINK_IMAGE_BLUR * (1. - shown);
            Some(
                frame
                    .relative()
                    .h(px((width / ratio).min(PREVIEW_MAX_HEIGHT)))
                    .child(
                        div()
                            .size_full()
                            .opacity(shown)
                            .when(blur > 0.2, |image| image.blur(px(blur)))
                            .child(
                                img(image.clone())
                                    .size_full()
                                    .object_fit(ObjectFit::Cover)
                                    .rounded_t(px(IMAGE_RADIUS)),
                            ),
                    )
                    .when(shown < 1., |frame| {
                        frame.child(loading(looked_since, 1. - shown))
                    })
                    .into_any_element(),
            )
        }
        LinkPreview::Missing => None,
    }
}

/// From 0 to 1, slow at both ends, as CSS's `ease-in-out`.
fn ease_in_out(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

/// The clip's text, whole up to a point, as it looked where it was copied. Code is monospaced.
fn text_preview(details: &Details, cx: &App) -> Div {
    let theme = cx.theme();
    let clip = &details.clip;
    text_frame()
        .when(clip.kind == Kind::Code, |frame| {
            frame.font_family(theme.code_font_family)
        })
        .map(|frame| match &details.rich_text {
            Some(text) => frame.children(rich::render(text, theme)),
            None => frame.child(shown_text(&clip.content)),
        })
}

fn shown_text(text: &str) -> SharedString {
    match text.char_indices().nth(SHOWN_CHARS) {
        Some((end, _)) => format!("{}…", &text[..end]).into(),
        None => text.to_owned().into(),
    }
}

fn text_frame() -> Div {
    div().p(px(PREVIEW_PADDING)).text_size(px(ROW_TEXT_SIZE))
}

/// What is known about the clip, a line each. The next of the page's `items` to come in are the
/// box, then its lines.
fn info(
    details: &Details,
    items: &mut impl Iterator<Item = f32>,
    cx: &Context<Companion>,
) -> impl IntoElement {
    let colors = cx.theme().colors;
    let clip = &details.clip;
    // A click on the app shows only the clips copied from there.
    let source = clip.source_app.as_ref().map_or_else(
        || div().child("Unknown").into_any_element(),
        |app| {
            let filter = app.clone();
            div()
                .id("details-source")
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(APP_ICON_GAP))
                .when(!details.closing, |source| {
                    source
                        .cursor_pointer()
                        .hover(|source| source.underline())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.filter_by_source(Source::App(filter.clone()), cx)
                        }))
                })
                .children(clip.app_icon.as_ref().map(|png| {
                    img(Arc::new(Image::from_bytes(ImageFormat::Png, png.to_vec())))
                        .flex_none()
                        .size(px(APP_ICON))
                        .object_fit(ObjectFit::Contain)
                }))
                .child(div().min_w_0().truncate().child(app.clone()))
                .into_any_element()
        },
    );
    // A click on the site shows only the clips copied from there.
    let page = clip.source_site().map(|site| {
        let filter = site.clone();
        div()
            .id("details-page")
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(APP_ICON_GAP))
            .when(!details.closing, |page| {
                page.cursor_pointer()
                    .hover(|page| page.underline())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.filter_by_source(Source::Site(filter.clone()), cx)
                    }))
            })
            .children(clip.page_icon.as_ref().map(|png| {
                img(Arc::new(Image::from_bytes(ImageFormat::Png, png.to_vec())))
                    .flex_none()
                    .size(px(APP_ICON))
                    .object_fit(ObjectFit::Contain)
            }))
            .child(div().min_w_0().truncate().child(site))
            .into_any_element()
    });
    let mut lines = vec![("Type", text(label(details))), ("Source", source)];
    lines.extend(page.map(|page| ("Page", page)));
    lines.push(("Copied", text(copied_on(clip.copied_at))));
    match clip.kind {
        Kind::Text | Kind::Code => {
            if let Some(png) = &clip.preview {
                let drawing = panel::thumbnail(png, 0.)
                    .flex_none()
                    .size(px(INFO_DRAWING))
                    .mr(px(-INFO_DRAWING_MARGIN));
                lines.push(("Preview", drawing.into_any_element()));
            }
            lines.push(("Characters", text(clip.content.chars().count().to_string())));
            lines.push((
                "Words",
                text(clip.content.split_whitespace().count().to_string()),
            ));
            lines.push(("Lines", text(clip.content.lines().count().to_string())));
        }
        Kind::Link => {
            if let Some(host) = Kind::host(&clip.content) {
                let site = div()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(APP_ICON_GAP))
                    .children(clip.favicon.as_ref().map(|png| {
                        img(Arc::new(Image::from_bytes(ImageFormat::Png, png.to_vec())))
                            .flex_none()
                            .size(px(APP_ICON))
                            .object_fit(ObjectFit::Contain)
                    }))
                    .child(div().min_w_0().truncate().child(host));
                lines.push(("Site", site.into_any_element()));
            }
        }
        // As copied: the other notations are above.
        Kind::Color => lines.push(("Value", text(clip.content.trim().to_owned()))),
        Kind::Image => {
            if let Some(image) = &clip.image {
                lines.push((
                    "Dimensions",
                    text(format!("{} × {} px", image.width, image.height)),
                ));
            }
            if let Some((_, size)) = details.image {
                lines.push(("Size", text(bytes(size))));
            }
        }
        Kind::Files => {
            let items = Kind::paths(&clip.content).count();
            match details.files.as_slice() {
                [file] if items == 1 => {
                    if let Found::File(size) = file.found {
                        lines.push(("Size", text(bytes(size as usize))));
                    }
                }
                _ => lines.push(("Items", text(items.to_string()))),
            }
            // Several, each has its folder under its name, above.
            if let Some(folder) = Kind::paths(&clip.content)
                .next()
                .filter(|_| items == 1)
                .and_then(|path| path.parent())
            {
                lines.push((
                    "Location",
                    path(folder.to_string_lossy().into_owned(), true),
                ));
            }
        }
    }
    let count = lines.len();
    coming_in(div(), items.next().unwrap_or(1.))
        .rounded(px(PREVIEW_RADIUS))
        .border_1()
        .border_color(colors.tile_border)
        .text_size(px(SMALL_TEXT_SIZE))
        .children(lines.into_iter().enumerate().map(|(i, (label, value))| {
            coming_in(div(), items.next().unwrap_or(1.))
                .h(px(INFO_ROW_HEIGHT))
                .px(px(INFO_PADDING))
                .flex()
                .items_center()
                .gap(px(GAP))
                .when(i + 1 < count, |line| {
                    line.border_b_1().border_color(colors.divider)
                })
                .child(div().flex_none().text_color(colors.text_muted).child(label))
                .child(
                    div()
                        .h_full()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .justify_end()
                        .child(value),
                )
        }))
}

fn text(value: impl Into<SharedString>) -> AnyElement {
    div()
        .min_w_0()
        .truncate()
        .child(value.into())
        .into_any_element()
}

/// A path, without its middle folders when it is too long for its line, against its line's end
/// or its start.
fn path(value: String, at_end: bool) -> AnyElement {
    container_query(move |size, window, _| {
        let style = window.text_style();
        let font_size = style.font_size.to_pixels(window.rem_size());
        let fits = |path: &str| {
            let run = style.to_run(path.len());
            let line =
                window
                    .text_system()
                    .shape_line(path.to_owned().into(), font_size, &[run], None);
            line.width() <= size.width
        };
        let shown = shortened(&value, fits);
        let cut = !fits(&shown);
        div()
            .size_full()
            .flex()
            .items_center()
            .when(at_end, |line| line.justify_end())
            .child(
                div()
                    .min_w_0()
                    .whitespace_nowrap()
                    .when(cut, |path| path.truncate())
                    .child(shown),
            )
    })
    .into_any_element()
}

/// `path` with as few of its middle folders as it takes to fit left out: `C:\Users\…\src\ui`.
/// Its drive, or its server, and its last folder always stay.
fn shortened(path: &str, fits: impl Fn(&str) -> bool) -> String {
    if fits(path) {
        return path.to_owned();
    }
    let parts: Vec<&str> = path.split('\\').collect();
    let root = if path.starts_with(r"\\") { 3 } else { 1 };
    let mut shown = path.to_owned();
    for kept in (root + 1..parts.len()).rev() {
        let head = root.max(kept / 2);
        let tail = parts.len() - (kept - head);
        shown = [&parts[..head], &["…"], &parts[tail..]].concat().join(r"\");
        if fits(&shown) {
            break;
        }
    }
    shown
}

/// What the clip is. Files copied are told apart from folders as found on the disk.
fn label(details: &Details) -> &'static str {
    match details.clip.kind {
        Kind::Text => "Text",
        Kind::Link => "Link",
        Kind::Code => "Code",
        Kind::Color => "Color",
        Kind::Image => "Image",
        Kind::Files => files_label(&details.files),
    }
}

fn files_label(files: &[CopiedFile]) -> &'static str {
    let folders = files
        .iter()
        .filter(|file| matches!(file.found, Found::Folder))
        .count();
    match (files.len(), folders) {
        (1, 1) => "Folder",
        (1, _) => "File",
        (_, 0) => "Files",
        (all, folders) if folders == all => "Folders",
        _ => "Files and folders",
    }
}

/// The local date and time: "Dec 14, 2026 at 14:32".
fn copied_on(at: i64) -> String {
    Timestamp::from_millisecond(at)
        .map(|at| {
            at.to_zoned(TimeZone::system())
                .strftime("%b %-d, %Y at %H:%M")
                .to_string()
        })
        .unwrap_or_default()
}

/// A size in bytes, in the largest unit under a thousand: "840 B", "12.4 KB", "3.1 MB".
fn bytes(size: usize) -> String {
    const UNITS: [&str; 3] = ["KB", "MB", "GB"];
    if size < 1000 {
        return format!("{size} B");
    }
    let mut value = size as f64 / 1000.;
    let mut unit = 0;
    while value >= 1000. && unit + 1 < UNITS.len() {
        value /= 1000.;
        unit += 1;
    }
    format!("{value:.1} {}", UNITS[unit])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_scrolls_into_sight_with_its_image() {
        let row = FILE_ROW_TALL + BORDER;
        let box_height = PREVIEW_MAX_HEIGHT - 2. * BORDER;
        // Already in sight, nothing moves.
        assert_eq!(row_in_view([0, 9], 200., 400., [0., 0.]), [0., 0.]);
        assert_eq!(row_in_view([2, 9], 200., 400., [0., 5.]), [0., 5.]);
        // Under the page's end, it only comes up as much as it takes.
        let under = 4. * row + 200. + ROW_MARGIN - 400.;
        assert_eq!(row_in_view([3, 4], 200., 400., [0., 0.]), [0., under]);
        // Cut by the end of its box, the list scrolls first.
        let [list, page] = row_in_view([6, 9], 200., 400., [0., 0.]);
        assert_eq!(list, 7. * row + ROW_MARGIN - box_height);
        assert_eq!(list + page, 7. * row + 200. + ROW_MARGIN - 400.);
        // The last one, to the list's end.
        let [list, _] = row_in_view([8, 9], 200., 400., [0., 0.]);
        assert_eq!(list, 9. * row - BORDER - box_height);
        // Taller than the page, or over its start: from its own start.
        let start = 3. * row - ROW_MARGIN;
        assert_eq!(row_in_view([3, 4], 900., 400., [0., 0.]), [0., start]);
        assert_eq!(row_in_view([0, 4], 200., 400., [0., 300.]), [0., 0.]);
    }

    #[test]
    fn an_image_leaves_room_for_the_line_under_it() {
        let image = |size, fit, over_line| PreviewImage {
            source: "image".into(),
            size,
            fit,
            over_line,
        };
        let photo = [400., 300.];
        let copied = image(photo, ObjectFit::Contain, false);
        assert_eq!(copied.height(338.), PREVIEW_MAX_HEIGHT - 2. * BORDER);
        let with_text = image(photo, ObjectFit::Contain, true);
        assert_eq!(with_text.height(338.), IMAGE_OVER_LINE_MAX_HEIGHT);
        assert_eq!(with_text.corners(338.), [IMAGE_RADIUS; 2]);
        // From side to side, its bottom is straight over the line.
        let wide = image([676., 200.], ObjectFit::ScaleDown, true);
        assert_eq!(wide.height(338.), 100.);
        assert_eq!(wide.corners(338.), [IMAGE_RADIUS, 0.]);
        let icon = image([32., 32.], ObjectFit::ScaleDown, true);
        assert_eq!(icon.height(338.), 32. + 2. * SMALL_IMAGE_MARGIN);
        assert_eq!(icon.corners(338.), [0., 0.]);
    }

    #[test]
    fn a_link_shows_without_its_scheme() {
        assert_eq!(
            shown_link("https://x.com/zed/status/1?s=20"),
            "x.com/zed/status/1?s=20"
        );
        assert_eq!(shown_link("http://GitHub.com/"), "GitHub.com");
        assert_eq!(shown_link("site.dev/docs/"), "site.dev/docs/");
    }

    #[test]
    fn a_link_does_not_break_at_its_punctuation() {
        assert_eq!(unbroken("a-b/c"), "a-\u{2060}b/\u{2060}c");
    }

    #[test]
    fn files_are_told_apart_from_folders() {
        let item = |found| CopiedFile {
            found,
            ..CopiedFile::at(Path::new("a"))
        };
        assert_eq!(files_label(&[item(Found::Folder)]), "Folder");
        assert_eq!(files_label(&[item(Found::Gone)]), "File");
        assert_eq!(
            files_label(&[item(Found::File(1)), item(Found::Gone)]),
            "Files"
        );
        assert_eq!(
            files_label(&[item(Found::Folder), item(Found::Folder)]),
            "Folders"
        );
        assert_eq!(
            files_label(&[item(Found::Folder), item(Found::File(1))]),
            "Files and folders"
        );
    }

    #[test]
    fn a_long_path_is_cut_between_its_folders() {
        let within = |path, width| shortened(path, |shown| shown.chars().count() <= width);
        let path = r"C:\Users\me\projects\mimiq\src";
        assert_eq!(within(path, 40), path);
        assert_eq!(within(path, 29), r"C:\Users\…\projects\mimiq\src");
        assert_eq!(within(path, 20), r"C:\Users\…\mimiq\src");
        assert_eq!(within(path, 12), r"C:\…\src");
        assert_eq!(within(path, 2), r"C:\…\src");
        assert_eq!(within(r"C:\projects", 2), r"C:\projects");
        assert_eq!(within(r"\\nas\media\films\old", 14), r"\\nas\…\old");
    }

    #[test]
    fn sizes_read_in_the_largest_unit_under_a_thousand() {
        assert_eq!(bytes(840), "840 B");
        assert_eq!(bytes(12_400), "12.4 KB");
        assert_eq!(bytes(3_100_000), "3.1 MB");
    }
}
