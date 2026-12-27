//! What follows the cursor while a clip is dragged: the clip in a bubble, as the wheel shows it.
//! GPUI draws it in the panel; over the other apps, it has a window of its own.

use gpui::{
    AnimationExt, AnyWindowHandle, App, AsyncApp, Context, Pixels, Point, Render, SpringAnimation,
    Window, WindowBackgroundAppearance, WindowHandle, WindowKind, WindowOptions, div, point,
    prelude::*, px, size,
};
use platform::DragPreview;
use state::{Clip, ClipId};
use ui::ActiveTheme;

use super::browse::shorten;
use super::{bubble_pill, motion, panel};

/// It sits this far below and right of the cursor.
const NUDGE: f32 = 10.;
// It comes out of the cursor as the clip comes unstuck.
const COMES_FROM: f32 = 0.6;
const BLUR: f32 = 3.;
/// Room in its window for the longest name.
const WINDOW: [f32; 2] = [480., 60.];

/// A clip on its way to a collection, another place in its own, or another app.
#[derive(Clone, Copy)]
pub struct DraggedClip(pub ClipId);

pub struct Carried {
    clip: Option<Clip>,
    /// Where the clip was grabbed: GPUI draws this from the clip's corner, so the bubble is put
    /// back under the cursor.
    grab: Point<Pixels>,
    /// Its own window, once it is out of the panel.
    window: Option<DragPreview>,
}

impl Carried {
    pub fn new(clip: Option<Clip>, grab: Point<Pixels>) -> Self {
        Self {
            clip,
            grab,
            window: None,
        }
    }
}

impl Render for Carried {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let bubble = self.clip.as_ref().map(|clip| {
            let name = shorten(&panel::name(clip));
            let bubble = bubble_pill(name.into(), Some(clip), &theme.colors).flex_none();
            if self.window.is_some() {
                return bubble.into_any_element();
            }
            bubble
                .with_spring(
                    "out",
                    SpringAnimation::new(motion::HATCH).to(true).from(false),
                    |bubble, phase| {
                        let blur = BLUR * (1. - phase.0);
                        bubble
                            .opacity((phase.0 * 2.).clamp(0., 1.))
                            .when((phase.0 - 1.).abs() > 0.001, |bubble| {
                                bubble
                                    .layer_scale(COMES_FROM + (1. - COMES_FROM) * phase.0)
                                    .layer_scale_origin(point(0., 0.))
                            })
                            .when(blur > 0.2, |bubble| bubble.blur(px(blur)))
                    },
                )
                .into_any_element()
        });
        div()
            .pl(self.grab.x + px(NUDGE))
            .pt(self.grab.y + px(NUDGE))
            .flex()
            .items_start()
            .font_family(theme.font_family)
            .text_color(theme.colors.text)
            .children(bubble)
    }
}

/// The bubble's window, over the other apps, hidden between two drags: opening it takes longer
/// than a frame.
#[derive(Clone, Copy)]
pub struct Follower(WindowHandle<Carried>);

impl Follower {
    pub async fn open(companion: AnyWindowHandle, cx: &mut AsyncApp) -> Option<Self> {
        let opening = companion
            .update(cx, |_, window, cx| {
                let options = options(window, cx);
                cx.open_window(options, |window, cx| {
                    let [width, height] = WINDOW.map(px);
                    let preview = DragPreview::attach(window, size(width, height));
                    cx.new(|_| Carried {
                        window: Some(preview),
                        ..Carried::new(None, Point::default())
                    })
                })
            })
            .ok()?;
        opening.await.ok().map(Self)
    }

    /// Pictures `clip`. The system's drag shows the window.
    pub fn carry(self, clip: Clip, cx: &mut AsyncApp) -> Option<DragPreview> {
        self.picture(Some(clip), cx)
    }

    pub fn put_away(self, cx: &mut AsyncApp) {
        if let Some(preview) = self.picture(None, cx) {
            preview.hide();
        }
    }

    fn picture(self, clip: Option<Clip>, cx: &mut AsyncApp) -> Option<DragPreview> {
        let update = self.0.update(cx, |carried, _, cx| {
            carried.clip = clip;
            cx.notify();
            carried.window
        });
        update.ok()?
    }
}

fn options(companion: &Window, cx: &App) -> WindowOptions {
    WindowOptions {
        titlebar: None,
        focus: false,
        show: false,
        kind: WindowKind::PopUp,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        display_id: companion.display(cx).map(|display| display.id()),
        window_background: WindowBackgroundAppearance::Transparent,
        inactive_frame_interval: None,
        low_power_frame_interval: None,
        ..Default::default()
    }
}
