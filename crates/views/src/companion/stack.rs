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

const KICK: f32 = 1.5;
const GONE: f32 = 0.01;
const TOP_NOTE: usize = 10;
const CANCEL: f32 = 18.;
const CANCEL_ICON: f32 = 10.;

pub struct Pile {
    clips: Vec<Clip>,
    next: usize,
    shown: Spring,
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

    pub fn position(&self, id: ClipId) -> Option<usize> {
        self.clips.iter().position(|clip| clip.id == id)
    }

    fn last_note(&self) -> i32 {
        (self.clips.len().saturating_sub(1)).min(TOP_NOTE) as i32
    }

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

    pub fn height(&self) -> f32 {
        let tall = BUBBLE_TILE + 2. * (BUBBLE_PADDING[1] + panel::BORDER) + BUBBLE_ABOVE;
        tall * self.shown.value().clamp(0., 1.)
    }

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

fn label(next: usize, count: usize, name: &str) -> String {
    format!("{} of {count} · {}", next + 1, shorten(name))
}

impl Companion {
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

    pub(super) fn toggle_stacked(&mut self, id: ClipId, cx: &App) {
        let on = !self.rig.pile.has(id);
        self.stack(id, on, cx);
    }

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
