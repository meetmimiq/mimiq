//! Copied images: kept as PNG, with a thumbnail for the clip list and the grid.

use std::borrow::Cow;
use std::io::Cursor;
use std::path::Path;

use image::codecs::jpeg::JpegEncoder;
use image::{
    DynamicImage, ImageDecoder, ImageFormat, ImageReader, RgbaImage, imageops, imageops::FilterType,
};
use resvg::{tiny_skia, usvg};

use crate::Kind;

/// A thumbnail's shorter side: enough for a card in the grid on a 300% screen. The list's tile
/// and the cards crop it to their shape.
const THUMBNAIL: u32 = 320;
/// A thumbnail's longer side is at most this many times its shorter one: past that, only its
/// middle would show.
const THUMBNAIL_RATIO: f32 = 2.5;
/// SVG code's thumbnail is a square tile.
const SVG_TILE: u32 = 288;
/// A favicon's largest side, for the tile's glyph on a 300% screen.
const FAVICON: u32 = 64;
/// The details' width on a 200% screen: their images are no wider.
const LARGE_IMAGE: u32 = 640;
const JPEG_QUALITY: u8 = 85;
/// Past this, an image file is not read: it would take too much memory.
const MAX_FILE_PIXELS: u64 = 150_000_000;
/// A drawing's largest side in its thumbnail: it keeps a margin from the tile's edges.
const DRAWING: u32 = 192;
/// An SVG file's drawing in the details: its largest side, and the margin around it, as a share
/// of that side.
const LARGE_DRAWING: u32 = 500;
const DRAWING_MARGIN: f32 = 0.1;
/// An SVG file is drawn at its own size for its text to be read, but no larger than this.
const SVG_PAGE: u32 = 4_000;
/// Longer SVG code, in bytes, stays code.
const MAX_SVG_CODE: usize = 1_000_000;

pub struct Picture {
    pub png: Vec<u8>,
    pub thumbnail: Vec<u8>,
    pub width: u32,
    pub height: u32,
    /// The same for the same pixels, whatever format they came in.
    pub key: String,
}

impl Picture {
    /// Reads an image in a format the clipboard gives: PNG, BMP, JPEG or GIF.
    pub fn read(bytes: &[u8]) -> Option<Self> {
        let format = image::guess_format(bytes).ok()?;
        let mut rgba = image::load_from_memory_with_format(bytes, format)
            .ok()?
            .into_rgba8();
        // Bitmaps on the clipboard often leave alpha at zero, yet they are opaque.
        if format == ImageFormat::Bmp && rgba.pixels().all(|pixel| pixel[3] == 0) {
            rgba.pixels_mut().for_each(|pixel| pixel[3] = u8::MAX);
        }
        let (width, height) = rgba.dimensions();
        if width == 0 || height == 0 {
            return None;
        }
        let png = if format == ImageFormat::Png {
            bytes.to_vec()
        } else {
            encode(&rgba)?
        };
        Some(Self {
            thumbnail: thumbnail(&rgba)?,
            key: key(&rgba),
            png,
            width,
            height,
        })
    }
}

/// The image shrunk, never enlarged, to its shorter side's [`THUMBNAIL`], and its middle if it
/// is very long. JPEG, or PNG where it is see-through.
fn thumbnail(rgba: &RgbaImage) -> Option<Vec<u8>> {
    let (width, height) = rgba.dimensions();
    let short = width.min(height);
    let long = (short as f32 * THUMBNAIL_RATIO) as u32;
    let (kept_width, kept_height) = (width.min(long), height.min(long));
    let middle = imageops::crop_imm(
        rgba,
        (width - kept_width) / 2,
        (height - kept_height) / 2,
        kept_width,
        kept_height,
    );
    let scale = THUMBNAIL as f32 / short as f32;
    let shrunk = if scale < 1. {
        let side = |side: u32| ((side as f32 * scale).round() as u32).max(1);
        imageops::resize(
            &*middle,
            side(kept_width),
            side(kept_height),
            FilterType::CatmullRom,
        )
    } else {
        middle.to_image()
    };
    if shrunk.pixels().any(|pixel| pixel[3] < u8::MAX) {
        encode(&shrunk)
    } else {
        jpeg(shrunk)
    }
}

/// Whether a file is an image that can be read, from its extension alone.
pub fn is_image_file(path: &Path) -> bool {
    is_svg(path) || ImageFormat::from_path(path).is_ok_and(|format| format.reading_enabled())
}

/// Whether the files of a `Files` clip are all images.
pub fn are_image_files(content: &str) -> bool {
    Kind::paths(content).all(is_image_file)
}

fn is_svg(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("svg"))
}

/// An image file's thumbnail: JPEG, or PNG where it is see-through. With it, the file's width
/// and height, or its drawing's, which the thumbnail may only show the middle of.
pub fn file_thumbnail(path: &Path) -> Option<(Vec<u8>, [u32; 2])> {
    let (thumbnail, (width, height)) = if is_svg(path) {
        let drawing = drawing(&std::fs::read_to_string(path).ok()?, DRAWING)?;
        (svg_tile(&drawing)?, with_margin(&drawing).dimensions())
    } else {
        let image = open(path)?.into_rgba8();
        (thumbnail(&image)?, image.dimensions())
    };
    Some((thumbnail, [width, height]))
}

/// An image file, the right way up.
fn open(path: &Path) -> Option<DynamicImage> {
    let mut decoder = ImageReader::open(path)
        .ok()?
        .with_guessed_format()
        .ok()?
        .into_decoder()
        .ok()?;
    let (width, height) = decoder.dimensions();
    if width == 0 || height == 0 || u64::from(width) * u64::from(height) > MAX_FILE_PIXELS {
        return None;
    }
    // Photos are often saved sideways, with how to turn them.
    let orientation = decoder.orientation().ok();
    let mut image = DynamicImage::from_decoder(decoder).ok()?;
    if let Some(orientation) = orientation {
        image.apply_orientation(orientation);
    }
    Some(image)
}

/// An image as the details show it, a link's page's (`og:image`) or a file's: JPEG, or PNG where
/// it is see-through.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LargeImage {
    pub bytes: Vec<u8>,
    pub png: bool,
    pub width: u32,
    pub height: u32,
}

impl LargeImage {
    /// Reads a page's image, shrunk to the details' width.
    pub fn read(bytes: &[u8]) -> Option<Self> {
        Self::shrunk(image::load_from_memory(bytes).ok()?, LARGE_IMAGE * 8)
    }

    /// Reads an image file, shrunk to the details' width, and as tall at most.
    pub fn of_file(path: &Path) -> Option<Self> {
        let image = if is_svg(path) {
            let code = std::fs::read_to_string(path).ok()?;
            with_margin(&drawing(&code, LARGE_DRAWING)?).into()
        } else {
            open(path)?
        };
        Self::shrunk(image, LARGE_IMAGE)
    }

    fn shrunk(mut image: DynamicImage, tallest: u32) -> Option<Self> {
        if image.width() == 0 || image.height() == 0 {
            return None;
        }
        if image.width() > LARGE_IMAGE || image.height() > tallest {
            image = image.resize(LARGE_IMAGE, tallest, FilterType::CatmullRom);
        }
        let rgba = image.into_rgba8();
        let png = rgba.pixels().any(|pixel| pixel[3] < u8::MAX);
        let (width, height) = rgba.dimensions();
        let bytes = if png { encode(&rgba)? } else { jpeg(rgba)? };
        Some(Self {
            bytes,
            png,
            width,
            height,
        })
    }

    /// One saved from [`LargeImage::read`].
    pub fn saved(bytes: Vec<u8>) -> Option<Self> {
        let format = image::guess_format(&bytes).ok()?;
        let (width, height) = ImageReader::with_format(Cursor::new(&bytes), format)
            .into_dimensions()
            .ok()?;
        Some(Self {
            png: format == ImageFormat::Png,
            bytes,
            width,
            height,
        })
    }
}

/// A site's icon, as a PNG small enough for the tile. A dark one-color glyph turns white, as
/// sites draw it in dark mode: it would not show on the app's dark tile.
pub fn favicon(bytes: &[u8]) -> Option<Vec<u8>> {
    let Ok(mut icon) = image::load_from_memory(bytes) else {
        return encode(&lighten(svg(bytes)?));
    };
    if icon.width() == 0 || icon.height() == 0 {
        return None;
    }
    if icon.width().max(icon.height()) > FAVICON {
        icon = icon.resize(FAVICON, FAVICON, FilterType::CatmullRom);
    }
    encode(&lighten(icon.into_rgba8()))
}

/// An app's icon from its RGBA rows, `size` pixels square, as PNG.
pub fn app_icon(size: u32, rgba: Vec<u8>) -> Option<Vec<u8>> {
    encode(&RgbaImage::from_raw(size, size, rgba)?)
}

fn lighten(mut rgba: RgbaImage) -> RgbaImage {
    if is_dark_glyph(&rgba) {
        rgba.pixels_mut()
            .for_each(|pixel| pixel.0 = [u8::MAX, u8::MAX, u8::MAX, pixel[3]]);
    }
    rgba
}

/// Whether a text looks like an SVG's code. Only drawing it tells for sure.
pub fn is_svg_code(text: &str) -> bool {
    let text = text.trim_start();
    text.len() <= MAX_SVG_CODE
        && (text.starts_with("<svg")
            || (text.starts_with("<?xml") || text.starts_with("<!")) && text.contains("<svg"))
}

/// SVG code drawn whole in the middle of the square tile, as PNG. A dark one-color glyph turns
/// white, as a favicon.
pub fn svg_thumbnail(code: &str) -> Option<Vec<u8>> {
    svg_tile(&drawing(code, DRAWING)?)
}

fn svg_tile(drawing: &RgbaImage) -> Option<Vec<u8>> {
    let mut tile = RgbaImage::new(SVG_TILE, SVG_TILE);
    let (x, y) = (
        SVG_TILE.saturating_sub(drawing.width()) / 2,
        SVG_TILE.saturating_sub(drawing.height()) / 2,
    );
    imageops::replace(&mut tile, drawing, x.into(), y.into());
    encode(&tile)
}

fn with_margin(drawing: &RgbaImage) -> RgbaImage {
    let (width, height) = drawing.dimensions();
    let margin = (width.max(height) as f32 * DRAWING_MARGIN).round() as u32;
    let mut page = RgbaImage::new(width + 2 * margin, height + 2 * margin);
    imageops::replace(&mut page, drawing, margin.into(), margin.into());
    page
}

/// SVG code drawn with its largest side `side` long, unless nothing shows.
fn drawing(code: &str, side: u32) -> Option<RgbaImage> {
    let tree = svg_tree(code)?;
    let size = tree.size();
    let drawing = draw(&tree, side as f32 / size.width().max(size.height()))?;
    drawing
        .pixels()
        .any(|pixel| pixel[3] > 0)
        .then(|| lighten(drawing))
}

fn svg_tree(code: &str) -> Option<usvg::Tree> {
    let mut options = svg_options();
    if code.contains("<text") {
        options.fontdb_mut().load_system_fonts();
    }
    usvg::Tree::from_str(&with_namespaces(code.trim()), &options).ok()
}

/// The namespaces an SVG needs on its own, which it goes without inside a web page.
fn with_namespaces(code: &str) -> Cow<'_, str> {
    const SVG: &str = r#" xmlns="http://www.w3.org/2000/svg""#;
    const XLINK: &str = r#" xmlns:xlink="http://www.w3.org/1999/xlink""#;
    let Some(start) = code.find("<svg") else {
        return code.into();
    };
    let (before, rest) = code.split_at(start + "<svg".len());
    let tag = rest.split('>').next().unwrap_or_default();
    let svg = if tag.contains("xmlns=") { "" } else { SVG };
    let xlink = if code.contains("xlink:") && !tag.contains("xmlns:xlink") {
        XLINK
    } else {
        ""
    };
    format!("{before}{svg}{xlink}{rest}").into()
}

/// An SVG comes from anywhere: by default, the images it links to would be read from the disk,
/// or from a network share that learns who asks.
fn svg_options() -> usvg::Options<'static> {
    let mut options = usvg::Options::default();
    options.image_href_resolver.resolve_string = Box::new(|_, _| None);
    options
}

/// An SVG drawn at the favicon's size.
fn svg(bytes: &[u8]) -> Option<RgbaImage> {
    let tree = usvg::Tree::from_data(bytes, &svg_options()).ok()?;
    let size = tree.size();
    draw(&tree, FAVICON as f32 / size.width().max(size.height()))
}

/// An SVG as PNG, its texts in `fonts`, then in the system's for what they lack.
pub fn draw_svg(svg: &str, fonts: &[&[u8]]) -> Option<Vec<u8>> {
    let mut options = svg_options();
    let database = options.fontdb_mut();
    for font in fonts {
        database.load_font_data(font.to_vec());
    }
    database.load_system_fonts();
    encode(&draw(&usvg::Tree::from_str(svg, &options).ok()?, 1.)?)
}

fn draw(tree: &usvg::Tree, scale: f32) -> Option<RgbaImage> {
    let size = tree.size();
    let width = (size.width() * scale).round().max(1.) as u32;
    let height = (size.height() * scale).round().max(1.) as u32;
    let mut pixmap = tiny_skia::Pixmap::new(width, height)?;
    resvg::render(
        tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    let rgba = pixmap
        .pixels()
        .iter()
        .flat_map(|pixel| {
            let color = pixel.demultiply();
            [color.red(), color.green(), color.blue(), color.alpha()]
        })
        .collect();
    RgbaImage::from_raw(width, height, rgba)
}

/// Gray, nearly black where it is drawn, and see-through around.
fn is_dark_glyph(rgba: &RgbaImage) -> bool {
    const SEEN: u8 = 64;
    const DARK: u8 = 72;
    const GRAY: u8 = 24;
    let total = rgba.pixels().len();
    let drawn: Vec<_> = rgba.pixels().filter(|pixel| pixel[3] >= SEEN).collect();
    let see_through = total - drawn.len();
    let dark = drawn
        .iter()
        .filter(|pixel| {
            let [r, g, b, _] = pixel.0;
            r.max(g).max(b) <= DARK && r.max(g).max(b) - r.min(g).min(b) <= GRAY
        })
        .count();
    !drawn.is_empty() && see_through * 10 >= total && dark * 20 >= drawn.len() * 19
}

/// A PNG's size and pixels, as RGBA rows from the top.
pub fn pixels(png: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let rgba = image::load_from_memory_with_format(png, ImageFormat::Png)
        .ok()?
        .into_rgba8();
    let (width, height) = rgba.dimensions();
    Some((width, height, rgba.into_raw()))
}

/// A PNG's size and gray levels, row by row from the top, shrunk to `longest` on its longest
/// side. What is see-through shows as on a white page.
pub fn gray_pixels(png: &[u8], longest: u32) -> Option<(u32, u32, Vec<u8>)> {
    let image = image::load_from_memory_with_format(png, ImageFormat::Png).ok()?;
    Some(gray(image, longest))
}

/// An image file's, as [`gray_pixels`] gives a PNG's.
pub fn file_gray_pixels(path: &Path, longest: u32) -> Option<(u32, u32, Vec<u8>)> {
    let image = if is_svg(path) {
        let tree = svg_tree(&std::fs::read_to_string(path).ok()?)?;
        let size = tree.size();
        let scale = SVG_PAGE as f32 / size.width().max(size.height());
        draw(&tree, scale.min(1.))?.into()
    } else {
        open(path)?
    };
    Some(gray(image, longest))
}

fn gray(mut image: DynamicImage, longest: u32) -> (u32, u32, Vec<u8>) {
    if image.color().has_alpha() {
        let mut rgba = image.into_rgba8();
        for pixel in rgba.pixels_mut().filter(|pixel| pixel[3] < u8::MAX) {
            let [r, g, b, a] = pixel.0.map(u32::from);
            let on_white = |level: u32| ((level * a + 255 * (255 - a)) / 255) as u8;
            pixel.0 = [on_white(r), on_white(g), on_white(b), u8::MAX];
        }
        image = rgba.into();
    }
    if image.width().max(image.height()) > longest {
        image = image.resize(longest, longest, FilterType::Triangle);
    }
    let gray = image.into_luma8();
    let (width, height) = gray.dimensions();
    (width, height, gray.into_raw())
}

fn jpeg(rgba: RgbaImage) -> Option<Vec<u8>> {
    let rgb = DynamicImage::ImageRgba8(rgba).into_rgb8();
    let mut jpeg = Vec::new();
    JpegEncoder::new_with_quality(&mut jpeg, JPEG_QUALITY)
        .encode_image(&rgb)
        .ok()?;
    Some(jpeg)
}

fn encode(rgba: &RgbaImage) -> Option<Vec<u8>> {
    let mut png = Vec::new();
    rgba.write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
        .ok()?;
    Some(png)
}

/// FNV-1a over the size and pixels: stable across builds, unlike the standard hasher.
fn key(rgba: &RgbaImage) -> String {
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0100_0000_01b3;
    let (width, height) = rgba.dimensions();
    let hash = width
        .to_le_bytes()
        .iter()
        .chain(&height.to_le_bytes())
        .chain(rgba.as_raw())
        .fold(OFFSET, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(PRIME)
        });
    format!("{hash:016x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(width: u32, height: u32, rgba: [u8; 4]) -> Vec<u8> {
        encode(&RgbaImage::from_pixel(width, height, image::Rgba(rgba))).unwrap()
    }

    /// A thumbnail's format and size.
    fn shape(bytes: &[u8]) -> (ImageFormat, u32, u32) {
        let image = image::load_from_memory(bytes).unwrap();
        (
            image::guess_format(bytes).unwrap(),
            image.width(),
            image.height(),
        )
    }

    #[test]
    fn svg_code_is_drawn() {
        // As copied from a web page: no namespace, and the text's color.
        let icon = r##"
            <svg viewBox="0 0 24 12" fill="none" stroke="currentColor">
                <defs><path id="a" d="M2 6h20"/></defs><use xlink:href="#a"/>
            </svg>"##;
        assert!(is_svg_code(icon));
        let (width, height, rgba) = pixels(&svg_thumbnail(icon).unwrap()).unwrap();
        assert_eq!((width, height), (SVG_TILE, SVG_TILE));
        let middle = ((height / 2 * width + width / 2) * 4) as usize;
        assert_eq!(rgba[middle..middle + 4], [255; 4]);
        let margin = (SVG_TILE - DRAWING) / 2;
        let drawn = |x: u32| (0..height).any(|y| rgba[((y * width + x) * 4 + 3) as usize] > 0);
        assert!((0..margin).all(|x| !drawn(x) && !drawn(width - 1 - x)));

        assert!(is_svg_code("<?xml version=\"1.0\"?>\n<svg></svg>"));
        assert!(!is_svg_code("<div><svg></svg></div>"));
        assert!(!is_svg_code("How to draw an <svg>"));
        assert_eq!(svg_thumbnail("<svg width={24}></svg>"), None);
        assert_eq!(svg_thumbnail("<svg viewBox=\"0 0 8 8\"></svg>"), None);
    }

    #[test]
    fn an_image_file_is_shown_whole_in_the_details() {
        let dir = std::env::temp_dir().join(format!("mimiq-large-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let shown = |path: &Path| {
            let (_, size) = file_thumbnail(path)?;
            let large = LargeImage::of_file(path)?;
            Some((size, [large.width, large.height]))
        };
        // Longer than its thumbnail, which only has its middle.
        let long = dir.join("long.png");
        RgbaImage::new(200, 1600).save(&long).unwrap();
        let small = dir.join("small.png");
        RgbaImage::new(30, 20).save(&small).unwrap();
        let drawing = dir.join("wide.svg");
        std::fs::write(
            &drawing,
            r#"<svg width="40" height="20"><rect width="40" height="20"/></svg>"#,
        )
        .unwrap();
        let found = [&long, &small, &drawing, &dir.join("gone.png")].map(|path| shown(path));
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(found[0], Some(([200, 1600], [80, 640])));
        assert_eq!(found[1], Some(([30, 20], [30, 20])));
        assert_eq!(found[2], Some(([230, 134], [600, 350])));
        assert_eq!(found[3], None);
    }

    #[test]
    fn an_image_file_has_a_thumbnail() {
        let dir = std::env::temp_dir().join(format!("mimiq-images-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let side = |path: &Path| Some(shape(&file_thumbnail(path)?.0).1);

        let png = dir.join("a.PNG");
        RgbaImage::new(300, 200)
            .save_with_format(&png, ImageFormat::Png)
            .unwrap();
        let drawing = dir.join("a.svg");
        std::fs::write(
            &drawing,
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><rect width="8" height="8"/></svg>"#,
        )
        .unwrap();
        let broken = dir.join("broken.jpg");
        std::fs::write(&broken, "not an image").unwrap();

        assert!(
            [&png, &drawing, &broken]
                .into_iter()
                .all(|path| is_image_file(path))
        );
        assert_eq!(side(&png), Some(300));
        assert_eq!(side(&drawing), Some(SVG_TILE));
        assert_eq!(side(&broken), None);
        assert_eq!(side(&dir.join("gone.png")), None);
        assert!(!is_image_file(Path::new("C:\\notes.txt")));
        assert!(!is_image_file(Path::new("C:\\png")));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_thumbnail_keeps_the_shape_shrunk_to_its_shorter_side() {
        let photo = Picture::read(&png(1600, 1000, [255, 0, 0, 255])).unwrap();
        assert_eq!((photo.width, photo.height), (1600, 1000));
        assert_eq!(shape(&photo.thumbnail), (ImageFormat::Jpeg, 512, THUMBNAIL));
        // Only its middle would show of a very long one.
        let long = Picture::read(&png(4000, 400, [255, 0, 0, 255])).unwrap();
        assert_eq!(shape(&long.thumbnail), (ImageFormat::Jpeg, 800, THUMBNAIL));
        let small = Picture::read(&png(40, 20, [255, 0, 0, 255])).unwrap();
        assert_eq!(shape(&small.thumbnail), (ImageFormat::Jpeg, 40, 20));
        let see_through = Picture::read(&png(800, 800, [255, 0, 0, 128])).unwrap();
        assert_eq!(
            shape(&see_through.thumbnail),
            (ImageFormat::Png, THUMBNAIL, THUMBNAIL)
        );
    }

    #[test]
    fn a_link_image_is_shrunk_and_kept_as_jpeg_when_opaque() {
        let image = LargeImage::read(&png(1200, 630, [10, 20, 30, 255])).unwrap();
        assert_eq!(
            (image.width, image.height, image.png),
            (LARGE_IMAGE, 336, false)
        );
        assert_eq!(LargeImage::saved(image.bytes.clone()), Some(image));
        let clear = LargeImage::read(&png(40, 20, [0, 0, 0, 0])).unwrap();
        assert_eq!((clear.width, clear.height, clear.png), (40, 20, true));
        assert_eq!(LargeImage::read(b"not an image"), None);
    }

    #[test]
    fn a_large_favicon_is_shrunk() {
        let (width, height, _) = pixels(&favicon(&png(180, 180, [0, 0, 0, 255])).unwrap()).unwrap();
        assert_eq!((width, height), (FAVICON, FAVICON));
        let (width, height, _) = pixels(&favicon(&png(16, 16, [0, 0, 0, 255])).unwrap()).unwrap();
        assert_eq!((width, height), (16, 16));
        assert_eq!(favicon(b"not an image"), None);
    }

    #[test]
    fn an_svg_is_drawn_at_the_favicon_size() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 8">
            <rect width="16" height="8" fill="#f00"/></svg>"##;
        let (width, height, rgba) = pixels(&favicon(svg).unwrap()).unwrap();
        assert_eq!((width, height), (FAVICON, FAVICON / 2));
        assert_eq!(&rgba[..4], [255, 0, 0, 255]);
    }

    #[test]
    fn a_dark_glyph_turns_white() {
        let mut glyph = RgbaImage::from_pixel(8, 8, image::Rgba([0, 0, 0, 0]));
        (2..6).for_each(|x| glyph.put_pixel(x, 4, image::Rgba([20, 20, 24, 255])));
        let (_, _, rgba) = pixels(&favicon(&encode(&glyph).unwrap()).unwrap()).unwrap();
        assert_eq!(&rgba[(4 * 8 + 2) * 4..][..4], [255, 255, 255, 255]);
        assert_eq!(&rgba[..4], [255, 255, 255, 0]);

        let opaque = png(8, 8, [10, 10, 10, 255]);
        let (_, _, rgba) = pixels(&favicon(&opaque).unwrap()).unwrap();
        assert_eq!(&rgba[..4], [10, 10, 10, 255]);
        let colored = png(8, 8, [200, 30, 30, 255]);
        let (_, _, rgba) = pixels(&favicon(&colored).unwrap()).unwrap();
        assert_eq!(&rgba[..4], [200, 30, 30, 255]);
    }

    #[test]
    fn the_same_pixels_give_the_same_key() {
        let red = Picture::read(&png(4, 4, [255, 0, 0, 255])).unwrap();
        let again = Picture::read(&png(4, 4, [255, 0, 0, 255])).unwrap();
        let blue = Picture::read(&png(4, 4, [0, 0, 255, 255])).unwrap();
        assert_eq!(red.key, again.key);
        assert_ne!(red.key, blue.key);
    }

    #[test]
    fn a_bitmap_without_alpha_is_opaque() {
        let mut bmp = Vec::new();
        RgbaImage::from_pixel(2, 2, image::Rgba([10, 20, 30, 0]))
            .write_to(&mut Cursor::new(&mut bmp), ImageFormat::Bmp)
            .unwrap();
        let picture = Picture::read(&bmp).unwrap();
        let (_, _, rgba) = pixels(&picture.png).unwrap();
        assert!(rgba.chunks(4).all(|pixel| pixel[3] == u8::MAX));
    }

    #[test]
    fn what_is_not_an_image_is_refused() {
        assert!(Picture::read(b"hello").is_none());
    }
}
