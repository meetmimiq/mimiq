//! Narrowing the panel to the clips copied from one app or one site: a click on a clip's source,
//! in its row or its details, or on its page, in its details. Or to the clips of one kind, picked
//! from the funnel in the search field. The app, the site or the kind shows in the search field
//! until the filter is taken off.

use gpui::Context;
use sound::{Sound, play};
use state::{Kind, Source};
use ui::IconName;

use super::Companion;

impl Companion {
    pub(super) fn filter_by_source(&mut self, source: Source, cx: &mut Context<Self>) {
        self.close_details();
        self.set_source(Some(source), cx);
    }

    pub(super) fn clear_source(&mut self, cx: &mut Context<Self>) {
        self.set_source(None, cx);
    }

    fn set_source(&mut self, source: Option<Source>, cx: &mut Context<Self>) {
        if source.as_ref() == self.clips.read(cx).source() {
            return;
        }
        self.clips
            .update(cx, |clips, cx| clips.set_source(source, cx));
        self.refiltered(cx);
    }

    pub(super) fn filter_by_kind(&mut self, kind: Option<Kind>, cx: &mut Context<Self>) {
        if kind == self.clips.read(cx).kind() {
            return;
        }
        self.clips.update(cx, |clips, cx| clips.set_kind(kind, cx));
        self.refiltered(cx);
    }

    /// The list starts over, from its top, with the clips the filters leave.
    fn refiltered(&mut self, cx: &mut Context<Self>) {
        play(Sound::Select);
        self.selected = 0;
        self.rig.scroll.jump(0.);
        self.rig.held_header = None;
        // The list fades in anew, as for another tab.
        self.rig.tab_fade.jump(0.);
        self.rig.tab_fade.to(1.);
        if self.clips.read(cx).shown().is_empty() {
            self.puzzled(0.);
        }
    }
}

/// The kinds the list can be narrowed to, in the funnel's menu.
pub const KINDS: [Kind; 6] = [
    Kind::Text,
    Kind::Link,
    Kind::Code,
    Kind::Image,
    Kind::Color,
    Kind::Files,
];

/// What the clips of a kind are called, together.
pub fn kind_label(kind: Kind) -> &'static str {
    match kind {
        Kind::Text => "Text",
        Kind::Link => "Links",
        Kind::Code => "Code",
        Kind::Image => "Images",
        Kind::Color => "Colors",
        Kind::Files => "Files",
    }
}

/// What one clip of a kind is called, in a sentence.
pub fn kind_noun(kind: Kind) -> &'static str {
    match kind {
        Kind::Text => "text",
        Kind::Link => "link",
        Kind::Code => "code",
        Kind::Image => "image",
        Kind::Color => "color",
        Kind::Files => "file",
    }
}

pub fn kind_icon(kind: Kind) -> IconName {
    match kind {
        Kind::Text => IconName::FontCase,
        Kind::Link => IconName::Link,
        Kind::Code => IconName::CurlyBrackets,
        Kind::Image => IconName::Picture,
        Kind::Color => IconName::Palette,
        Kind::Files => IconName::File,
    }
}
