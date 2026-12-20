//! Narrowing the panel to the clips copied from one app or one site: a click on a clip's source,
//! in its row or its details, or on its page, in its details. The app or the site shows in the
//! search field until the filter is taken off.

use gpui::Context;
use sound::{Sound, play};
use state::Source;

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
