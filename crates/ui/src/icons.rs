//! Icons from Gravity UI (MIT, assets/icons/gravity-ui/LICENSE), and ours, drawn as they are, for
//! what it has none for. Embedded in the binary.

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
    MouseLeft,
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
            concat!("icons/", $file),
            include_bytes!(concat!("../../../assets/icons/", $file)),
        )),*];
    };
}

icons! {
    ArrowDownToSquare => "gravity-ui/arrow-down-to-square.svg",
    ArrowLeft => "gravity-ui/arrow-left.svg",
    ArrowUpRight => "gravity-ui/arrow-up-right.svg",
    ArrowUpRightFromSquare => "gravity-ui/arrow-up-right-from-square.svg",
    Check => "gravity-ui/check.svg",
    ChevronLeft => "gravity-ui/chevron-left.svg",
    CircleInfo => "gravity-ui/circle-info.svg",
    Copy => "gravity-ui/copy.svg",
    CurlyBrackets => "gravity-ui/curly-brackets.svg",
    File => "gravity-ui/file.svg",
    Files => "gravity-ui/files.svg",
    Folder => "gravity-ui/folder.svg",
    FontCase => "gravity-ui/font-case.svg",
    Funnel => "gravity-ui/funnel.svg",
    Gear => "gravity-ui/gear.svg",
    LayoutCellsLarge => "gravity-ui/layout-cells-large.svg",
    Link => "gravity-ui/link.svg",
    ListOl => "gravity-ui/list-ol.svg",
    ListUl => "gravity-ui/list-ul.svg",
    Magnifier => "gravity-ui/magnifier.svg",
    MouseLeft => "mimiq/mouse-left.svg",
    Palette => "gravity-ui/palette.svg",
    Pencil => "gravity-ui/pencil.svg",
    Picture => "gravity-ui/picture.svg",
    Plus => "gravity-ui/plus.svg",
    Star => "gravity-ui/star.svg",
    StarFill => "gravity-ui/star-fill.svg",
    TrashBin => "gravity-ui/trash-bin.svg",
    Xmark => "gravity-ui/xmark.svg",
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
