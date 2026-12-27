//! A clip dragged out of the panel goes on to the other apps: once the cursor leaves the panel,
//! the system's drag and drop takes over, and the clip drops as its text, files or image.

use gpui::{App, Context, Window};
use state::{Clip, ClipId};

use super::carried::Follower;
use super::{Companion, Mode};

impl Companion {
    pub(super) fn clip_shown(&self, id: ClipId, cx: &App) -> Option<Clip> {
        let mut shown = self.clips.read(cx).shown().iter();
        shown.find(|clip| clip.id == id).cloned()
    }

    /// Hands a clip dragged past the panel's edge over to the system's drag and drop.
    pub(super) fn drag_out_if_left(
        &mut self,
        over_panel: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !cx.has_active_drag() {
            self.dragged = None;
            return;
        }
        if over_panel || self.mode != Mode::Open || self.dragging_out {
            return;
        }
        let Some(clip) = self.dragged else {
            return;
        };
        let shown = self.clip_shown(clip, cx);
        let follower = self.follower;
        self.dragging_out = true;
        self.sorting = None;
        let companion = window.window_handle();
        cx.spawn_in(window, async move |this, cx| {
            // The panel's bubble stays until this one can take over.
            let follower = match follower {
                Some(follower) => Some(follower),
                None => Follower::open(companion, cx).await,
            };
            let preview = follower
                .zip(shown)
                .and_then(|(follower, shown)| follower.carry(shown, cx));
            let what = this
                .update_in(cx, |this, window, cx| {
                    if cx.stop_active_drag(window) {
                        this.clips.read(cx).drag_out(clip)
                    } else {
                        None
                    }
                })
                .ok()
                .flatten();
            // Out of any update: the system runs the drag in a loop of its own until the drop.
            let dropped = what
                .as_ref()
                .is_some_and(|what| platform::drag_out(what, preview));
            if let Some(follower) = follower {
                follower.put_away(cx);
            }
            let _ = this.update_in(cx, |this, window, cx| {
                this.follower = follower;
                this.dragging_out = false;
                this.dragged = None;
                let back_on_panel = this
                    .overlay
                    .cursor(window.scale_factor())
                    .is_some_and(|cursor| this.pose().contains(cursor));
                if dropped && !back_on_panel {
                    this.clips.update(cx, |clips, _| clips.count_paste(clip));
                    this.dropped_out();
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Dropped in another app: the panel closes and the companion hops, as for a paste.
    fn dropped_out(&mut self) {
        if self.mode == Mode::Open {
            self.close_then(|timeline| Self::hop(timeline, "Dropped"));
        } else {
            self.react();
            Self::hop(&mut self.timeline, "Dropped");
        }
    }
}
