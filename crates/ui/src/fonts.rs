use std::borrow::Cow;

/// SIL Open Font License: assets/fonts/outfit/OFL.txt.
pub const OUTFIT: [&[u8]; 4] = [
    include_bytes!("../../../assets/fonts/outfit/Outfit-Regular.ttf"),
    include_bytes!("../../../assets/fonts/outfit/Outfit-Medium.ttf"),
    include_bytes!("../../../assets/fonts/outfit/Outfit-SemiBold.ttf"),
    include_bytes!("../../../assets/fonts/outfit/Outfit-ExtraBold.ttf"),
];

/// SIL Open Font License: assets/fonts/geist-mono/OFL.txt.
const GEIST_MONO: &[u8] = include_bytes!("../../../assets/fonts/geist-mono/GeistMono-Regular.ttf");

pub(crate) fn load(cx: &gpui::App) {
    let fonts = OUTFIT
        .into_iter()
        .chain([GEIST_MONO])
        .map(Cow::Borrowed)
        .collect();
    if let Err(error) = cx.text_system().add_fonts(fonts) {
        eprintln!("mimiq: the Outfit and Geist Mono fonts could not be loaded ({error})");
    }
}
