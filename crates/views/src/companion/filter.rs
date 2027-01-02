use gpui::{Context, Window};
use sound::{Sound, play};
use state::{Kind, Source};
use ui::IconName;

use super::Companion;

impl Companion {
    pub(super) fn filter_by_source(
        &mut self,
        source: Source,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_details();
        self.set_source(Some(source), cx);
        self.focus_search(window, cx);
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
        self.refiltered();
    }

    pub(super) fn filter_by_kind(&mut self, kind: Option<Kind>, cx: &mut Context<Self>) {
        if kind == self.clips.read(cx).kind() {
            return;
        }
        self.clips.update(cx, |clips, cx| clips.set_kind(kind, cx));
        self.refiltered();
    }

    fn refiltered(&mut self) {
        play(Sound::Tick);
        self.selected = 0;
        self.rig.scroll.jump(0.);
        self.rig.held_header = None;
        self.rig.tab_fade.jump(0.);
        self.rig.tab_fade.to(1.);
    }
}

pub const KINDS: [Kind; 6] = [
    Kind::Text,
    Kind::Link,
    Kind::Code,
    Kind::Image,
    Kind::Color,
    Kind::Files,
];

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
