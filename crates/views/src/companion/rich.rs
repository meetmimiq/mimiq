//! A copied text drawn as it looked where it was copied, on the panel's dark background.

use std::ops::Range;

use gpui::{
    Div, FontStyle, FontWeight, HighlightStyle, ParentElement, SharedString, StrikethroughStyle,
    Styled, StyledText, UnderlineStyle, div, px, rgba,
};
use state::{Block, BlockKind, RichText, TextLook};
use ui::Theme;

/// Outfit has no bold, but this and a heavier one.
const BOLD: FontWeight = FontWeight::SEMIBOLD;
/// The largest titles', then the size of all the others.
const TITLES: [f32; 3] = [17., 15., 13.5];
/// How far each list is set in from the one it is in, its items' markers in that room.
const LIST_INDENT: f32 = 16.;
const LINE: f32 = 1.;

pub fn render(text: &RichText, theme: &Theme) -> impl Iterator<Item = Div> {
    text.blocks.iter().map(|block| {
        let text = styled(block, theme);
        match &block.kind {
            BlockKind::Text => div().child(text),
            BlockKind::Heading(level) => {
                let size = TITLES[usize::from(level - 1).min(TITLES.len() - 1)];
                div().text_size(px(size)).font_weight(BOLD).child(text)
            }
            BlockKind::Item { depth, marker } => div()
                .flex()
                .pl(px(f32::from(depth - 1) * LIST_INDENT))
                .child(
                    div()
                        .flex_none()
                        .min_w(px(LIST_INDENT))
                        .text_color(theme.colors.text_muted)
                        .child(marker.clone()),
                )
                .child(div().flex_1().min_w_0().child(text)),
        }
    })
}

fn styled(block: &Block, theme: &Theme) -> StyledText {
    let code = block.looks.iter().filter(|(_, look)| look.code);
    let code: Vec<(Range<usize>, SharedString)> = code
        .map(|(range, _)| (range.clone(), theme.code_font_family.into()))
        .collect();
    StyledText::new(block.text.clone())
        .with_highlights(
            block
                .looks
                .iter()
                .map(|(range, look)| (range.clone(), highlight(*look))),
        )
        .with_font_family_overrides(code)
}

fn highlight(look: TextLook) -> HighlightStyle {
    HighlightStyle {
        color: look.color.map(|color| rgba(color.rgba()).into()),
        font_weight: look.bold.then_some(BOLD),
        font_style: look.italic.then_some(FontStyle::Italic),
        underline: look.underlined.then(|| UnderlineStyle {
            thickness: px(LINE),
            ..Default::default()
        }),
        strikethrough: look.struck.then(|| StrikethroughStyle {
            thickness: px(LINE),
            ..Default::default()
        }),
        ..Default::default()
    }
}
