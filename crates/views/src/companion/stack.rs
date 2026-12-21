//! The paste order: clips set aside to be pasted one after the other, each Ctrl+V pasting the
//! next one. Over the compact companion, a bubble tells which one comes next.

use futures::StreamExt;
use gpui::{
    App, Context, Div, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement,
    Styled, canvas, div, px,
};
use sound::{Sound, play, play_note};
use state::{Clip, ClipId};
use ui::{Colors, IconName, Spring, icon};

use super::browse::shorten;
use super::rig::{BUBBLE_FROM, BUBBLE_LEAVE, BUBBLE_RISE};
use super::{
    BUBBLE_ABOVE, BUBBLE_PADDING, BUBBLE_TILE, Companion, DROP_EYE_KICK, NOT_FOUND, bubble_pill,
    motion, panel, place_bubble,
};

/// A clip put in the order, or the next one coming, while it shows: it swells a little.
const KICK: f32 = 1.5;
const GONE: f32 = 0.01;
/// Two octaves up: the clips after sound the same.
const TOP_NOTE: usize = 10;
/// The button that cancels the order, after the clip.
const CANCEL: f32 = 18.;
const CANCEL_ICON: f32 = 10.;

pub struct Pile {
    /// In the order they are pasted, those already pasted included.
    clips: Vec<Clip>,
    /// The one the next Ctrl+V pastes.
    next: usize,
    /// From 0 to 1 as its bubble appears.
    shown: Spring,
    /// The order over, what its bubble said, on its way out.
    leaving: Option<(String, Clip)>,
}

impl Pile {
    pub fn new() -> Self {
        Self {
            clips: Vec::new(),
            next: 0,
            shown: Spring::new(0., motion::POP),
            leaving: None,
        }
    }

    pub fn has(&self, id: ClipId) -> bool {
        self.position(id).is_some()
    }

    /// The clip's place in the order, from 0.
    pub fn position(&self, id: ClipId) -> Option<usize> {
        self.clips.iter().position(|clip| clip.id == id)
    }

    /// How far up the scale the clip put last sounds: a note higher each.
    fn last_note(&self) -> i32 {
        (self.clips.len().saturating_sub(1)).min(TOP_NOTE) as i32
    }

    /// The clip the next Ctrl+V pastes, if any is left.
    pub fn next(&self) -> Option<&Clip> {
        self.clips.get(self.next)
    }

    pub fn put(&mut self, clip: Clip) {
        self.leaving = None;
        self.clips.push(clip);
        if self.shown.target() < 1. {
            self.shown.to_with(1., motion::POP);
        } else {
            self.shown.kick(KICK);
        }
    }

    pub fn take_out(&mut self, id: ClipId) {
        let Some(at) = self.position(id) else {
            return;
        };
        self.clips.remove(at);
        if at < self.next {
            self.next -= 1;
        }
        self.end_if_done();
    }

    /// The next clip was pasted: on to the one after, the order over after the last.
    pub fn advance(&mut self) {
        self.next += 1;
        self.shown.kick(KICK);
        self.end_if_done();
    }

    fn end_if_done(&mut self) {
        if self.next >= self.clips.len() {
            self.cancel();
        }
    }

    pub fn cancel(&mut self) {
        // The last one pasted, once the order is through.
        let last = self.next.min(self.clips.len().saturating_sub(1));
        if let Some(clip) = self.clips.get(last) {
            let said = label(last, self.clips.len(), &panel::name(clip));
            self.leaving = Some((said, clip.clone()));
        }
        self.clips.clear();
        self.next = 0;
        self.shown.to_with(0., motion::QUICK);
    }

    pub fn springs(&mut self) -> [&mut Spring; 1] {
        [&mut self.shown]
    }

    /// How much room its bubble takes above the head, for the bubbles that rise over it.
    pub fn height(&self) -> f32 {
        let tall = BUBBLE_TILE + 2. * (BUBBLE_PADDING[1] + panel::BORDER) + BUBBLE_ABOVE;
        tall * self.shown.value().clamp(0., 1.)
    }

    /// Its bubble, `above_head` from the window's right and bottom, ending with `cancel`.
    /// `fade` from 1 (seen) to 0 (gone); `pixels` device pixels to a point.
    fn render(
        &self,
        above_head: [f32; 2],
        fade: f32,
        pixels: f32,
        colors: &Colors,
        cancel: impl IntoElement,
    ) -> Option<Div> {
        let shown = self.shown.value();
        let opacity = shown.clamp(0., 1.) * fade;
        if opacity < GONE {
            return None;
        }
        // As the words' bubble: it pops up from below, and leaves upwards at its size.
        let (said, clip, below, scale) = match self.next() {
            Some(next) => (
                label(self.next, self.clips.len(), &panel::name(next)),
                next,
                BUBBLE_RISE * (1. - shown),
                BUBBLE_FROM + (1. - BUBBLE_FROM) * shown,
            ),
            None => {
                let (said, clip) = self.leaving.as_ref()?;
                let gone = (1. - shown).clamp(0., 1.);
                (said.clone(), clip, BUBBLE_LEAVE * gone, 1.)
            }
        };
        Some(
            place_bubble(
                bubble_pill(said.into(), Some(clip), colors).child(cancel),
                [above_head[0], above_head[1] - below],
                scale,
                pixels,
            )
            .opacity(opacity),
        )
    }
}

/// The clip `next` of `count` in the order, and its name cut short.
fn label(next: usize, count: usize, name: &str) -> String {
    format!("{} of {count} · {}", next + 1, shorten(name))
}

impl Companion {
    /// Listens for the Ctrl+V held back while clips wait in the paste order.
    pub(super) fn listen_to_paste_key(&mut self, cx: &mut Context<Self>) {
        let Some((key, mut pressed)) = platform::PasteKey::new() else {
            return;
        };
        self.paste_key = Some(key);
        cx.spawn(async move |this, cx| {
            while pressed.next().await.is_some() {
                if this.update(cx, |this, cx| this.paste_next(cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    /// Puts a clip of the panel in the paste order, or takes it out.
    pub(super) fn stack(&mut self, id: ClipId, on: bool, cx: &App) {
        if !on {
            self.rig.pile.take_out(id);
            self.arm_paste_key();
            play(Sound::Tick);
            return;
        }
        let Some(clip) = self
            .clips
            .read(cx)
            .shown()
            .iter()
            .find(|clip| clip.id == id)
            .cloned()
        else {
            return;
        };
        self.rig.pile.put(clip);
        self.arm_paste_key();
        play_note(Sound::Queue, self.rig.pile.last_note());
        self.wake();
        self.rig.eye_scale.kick(DROP_EYE_KICK);
    }

    /// Ctrl+click on a clip of the panel: in the paste order, or out of it.
    pub(super) fn toggle_stacked(&mut self, id: ClipId, cx: &App) {
        let on = !self.rig.pile.has(id);
        self.stack(id, on, cx);
    }

    /// Ctrl+V in another app: the next clip of the order goes on the clipboard and is pasted.
    /// One whose files are gone is skipped, and nothing is pasted.
    fn paste_next(&mut self, cx: &mut Context<Self>) {
        let Some(clip) = self.rig.pile.next().cloned() else {
            return;
        };
        let written = self.clips.update(cx, |clips, cx| {
            let written = clips.write_clip(&clip, cx);
            if written {
                clips.count_paste(clip.id);
            }
            written
        });
        self.rig.pile.advance();
        self.arm_paste_key();
        if !written {
            self.refuse(NOT_FOUND);
            return;
        }
        platform::send_paste();
        self.react();
        Self::hop(&mut self.timeline, "Pasted");
    }

    /// The bubble of the paste order, with its button to cancel it. Where that button is, the
    /// window takes clicks.
    pub(super) fn paste_order_bubble(
        &self,
        above_head: [f32; 2],
        fade: f32,
        pixels: f32,
        colors: &Colors,
        cx: &Context<Self>,
    ) -> Option<Div> {
        let at = self.cancel_paste_order_at.clone();
        at.set(None);
        let hover = colors.chip_hover;
        let cancel = div()
            .id("cancel-paste-order")
            .relative()
            .flex_none()
            .size(px(CANCEL))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .hover(move |button| button.bg(hover))
            .on_click(cx.listener(|this, _, _, _| this.cancel_paste_order()))
            .child(icon(IconName::Xmark, colors.text_muted).size(px(CANCEL_ICON)))
            .child(
                canvas(move |bounds, _, _| at.set(Some(bounds)), |_, _, _, _| {})
                    .absolute()
                    .size_full(),
            );
        self.rig
            .pile
            .render(above_head, fade, pixels, colors, cancel)
    }

    fn cancel_paste_order(&mut self) {
        self.rig.pile.cancel();
        self.arm_paste_key();
        play(Sound::Scatter);
        self.wake();
    }

    fn arm_paste_key(&self) {
        if let Some(key) = &self.paste_key {
            key.arm(self.rig.pile.next().is_some());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_count_from_one() {
        assert_eq!(label(0, 3, "npm install"), "1 of 3 · npm install");
        assert!(label(1, 2, &"a".repeat(100)).ends_with('…'));
    }
}
