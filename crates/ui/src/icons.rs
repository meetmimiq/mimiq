//! Icons from Gravity UI (MIT, assets/icons/gravity-ui/LICENSE), embedded in the binary.

use std::borrow::Cow;

use gpui::{AssetSource, Hsla, Result, SharedString, Styled, Svg, svg};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum IconName {
    ArrowDownToSquare,
    ArrowLeft,
    ArrowUpRight,
    ArrowUpRightFromSquare,
    Check,
    ChevronLeft,
    CircleInfo,
    Copy,
    CurlyBrackets,
    File,
    Files,
    Folder,
    FontCase,
    Funnel,
    Gear,
    LayoutCellsLarge,
    Link,
    ListOl,
    ListUl,
    Magnifier,
    Palette,
    Pencil,
    Picture,
    Plus,
    Star,
    StarFill,
    TrashBin,
    Xmark,
}

macro_rules! icons {
    ($($name:ident => $file:literal),* $(,)?) => {
        const ICONS: &[(IconName, &str, &[u8])] = &[$((
            IconName::$name,
            concat!("icons/gravity-ui/", $file),
            include_bytes!(concat!("../../../assets/icons/gravity-ui/", $file)),
        )),*];
    };
}

icons! {
    ArrowDownToSquare => "arrow-down-to-square.svg",
    ArrowLeft => "arrow-left.svg",
    ArrowUpRight => "arrow-up-right.svg",
    ArrowUpRightFromSquare => "arrow-up-right-from-square.svg",
    Check => "check.svg",
    ChevronLeft => "chevron-left.svg",
    CircleInfo => "circle-info.svg",
    Copy => "copy.svg",
    CurlyBrackets => "curly-brackets.svg",
    File => "file.svg",
    Files => "files.svg",
    Folder => "folder.svg",
    FontCase => "font-case.svg",
    Funnel => "funnel.svg",
    Gear => "gear.svg",
    LayoutCellsLarge => "layout-cells-large.svg",
    Link => "link.svg",
    ListOl => "list-ol.svg",
    ListUl => "list-ul.svg",
    Magnifier => "magnifier.svg",
    Palette => "palette.svg",
    Pencil => "pencil.svg",
    Picture => "picture.svg",
    Plus => "plus.svg",
    Star => "star.svg",
    StarFill => "star-fill.svg",
    TrashBin => "trash-bin.svg",
    Xmark => "xmark.svg",
}

impl IconName {
    pub fn path(self) -> &'static str {
        ICONS
            .iter()
            .find(|(name, ..)| *name == self)
            .map_or("", |(_, path, _)| path)
    }
}

/// An icon in `color`, sized by the caller. An SVG does not inherit the text color: without
/// one of its own, it draws nothing.
pub fn icon(name: IconName, color: Hsla) -> Svg {
    svg().path(name.path()).text_color(color)
}

/// The app's embedded assets, for `Application::with_assets`.
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(ICONS
            .iter()
            .find(|(_, icon_path, _)| *icon_path == path)
            .map(|(.., bytes)| Cow::Borrowed(*bytes)))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        Ok(ICONS
            .iter()
            .filter(|(_, icon_path, _)| icon_path.starts_with(path))
            .map(|(_, icon_path, _)| SharedString::from(*icon_path))
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_is_served() {
        for (name, ..) in ICONS {
            let bytes = Assets.load(name.path()).unwrap().unwrap();
            assert!(bytes.starts_with(b"<svg"));
        }
    }
}
