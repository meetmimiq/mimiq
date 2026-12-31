//! A newer version, over the compact companion: a bubble offers it, fills up while it installs
//! under the eyes of the companion, then, once the new version has taken the place of this one,
//! empties into what's new in it.

use std::ffi::OsStr;

use gpui::{Context, Div, FontWeight, SharedString, Window, canvas, div, prelude::*, px};
use sound::{Sound, play};
use state::{Presence, Stage, Updates, Version};
use ui::{Colors, IconName, Spring, icon};

use super::eye_shapes::EyeShape;
use super::rig::{BUBBLE_FROM, BUBBLE_LEAVE, BUBBLE_RISE};
use super::{
    BUBBLE_ABOVE, BUBBLE_TEXT_SIZE, Companion, HOVER_EYES, Mode, lerp, motion, place_bubble,
};

const GONE: f32 = 0.01;
const FULL: f32 = 0.995;
const HEIGHTS: [f32; 3] = [34., 28., 28.];
/// Before the words, and after them when nothing follows.
const PADDING: f32 = 12.;
/// "Updating…" has more room around it.
const UPDATING_PADDING: f32 = 20.;
const GAP: f32 = 10.;
const BUTTON_HEIGHT: f32 = 24.;
const BUTTON_PADDING: f32 = 10.;
/// The button that puts the update off, and the room on its left and right.
const PUT_OFF: f32 = 22.;
const PUT_OFF_ICON: f32 = 10.;
const PUT_OFF_ROOM: [f32; 2] = [3., 5.];
const ARROW: f32 = 11.;
const ARROW_GAP: f32 = 5.;
const UPDATE: &str = "Update";

// It shows the bubble with its eyes, then follows how full it is.
const LOOK_AT_OFFER: [f32; 2] = [-0.25, -0.75];
const LOOK_AT_OFFER_FOR: f32 = 1300.;
const LOOK_AT_ENDS: [f32; 2] = [-0.6, 0.5];
const LOOK_UP: f32 = -0.8;
/// When it is not there to stay, how long it stays out to offer the update, in seconds.
const OFFERED_FOR: f64 = 8.;
/// Launched by the update, the bubble is still full this long, in seconds: as it was left.
const FULL_FOR: f64 = 0.45;
const NEWS_FOR: f64 = 9.;
const SMILE_FOR: f32 = 1550.;
const PROUD_SQUASH: [f32; 2] = [0.9, -1.2];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Said {
    Ready,
    Updating,
    News,
}

impl Said {
    const ALL: [Self; 3] = [Self::Ready, Self::Updating, Self::News];

    fn words(self, version: &str) -> SharedString {
        match self {
            Self::Ready => format!("{version} is ready").into(),
            Self::Updating => "Updating…".into(),
            Self::News => format!("What’s new in {version}").into(),
        }
    }

    /// Its size, around its words and the button's as wide as `text` says.
    fn size(self, version: &str, text: impl Fn(SharedString) -> f32) -> [f32; 2] {
        let words = text(self.words(version));
        let width = match self {
            Self::Ready => {
                let button = text(UPDATE.into()) + 2. * BUTTON_PADDING;
                PADDING + words + GAP + button + PUT_OFF_ROOM[0] + PUT_OFF + PUT_OFF_ROOM[1]
            }
            Self::Updating => words + 2. * UPDATING_PADDING,
            Self::News => words + ARROW_GAP + ARROW + 2. * PADDING,
        };
        [width.ceil(), HEIGHTS[self as usize]]
    }
}

/// What a version just updated to brings, until it has been told.
struct News {
    version: Version,
    /// When its bubble was first seen, still full, and when it began to empty.
    seen_at: Option<f64>,
    told_at: Option<f64>,
}

pub struct Offer {
    /// What the bubble says, or said last.
    said: Said,
    version: SharedString,
    /// From 0 to 1 as it appears.
    shown: Spring,
    size: [Spring; 2],
    /// The opacity of each of the words it can say.
    words: [Spring; 3],
    /// How far the white goes, from the left, and how far it has emptied, from 0 to 1.
    fill: Spring,
    drain: Spring,
    news: Option<News>,
    /// When it was offered since the launch.
    offered_at: Option<f64>,
}

impl Offer {
    pub fn new() -> Self {
        let spring = |config| Spring::new(0., config);
        Self {
            said: Said::Ready,
            version: SharedString::default(),
            shown: spring(motion::POP),
            size: [spring(motion::STRETCH), spring(motion::STRETCH)],
            words: Said::ALL.map(|_| spring(motion::QUICK)),
            fill: spring(motion::FILL),
            drain: spring(motion::DRAIN),
            news: None,
            offered_at: None,
        }
    }

    pub fn springs(&mut self) -> impl Iterator<Item = &mut Spring> {
        [&mut self.shown, &mut self.fill, &mut self.drain]
            .into_iter()
            .chain(&mut self.size)
            .chain(&mut self.words)
    }

    pub fn is_shown(&self) -> bool {
        self.shown.target() > 0.
    }

    /// How much room it takes above the head, for the bubbles that rise over it.
    pub fn height(&self) -> f32 {
        (self.size[1].value() + BUBBLE_ABOVE) * self.shown.value().clamp(0., 1.)
    }

    fn is_full(&self) -> bool {
        self.fill.value() >= FULL
    }

    /// Appears saying it, or turns into it.
    fn say(&mut self, said: Said, size: [f32; 2]) {
        let appears = !self.is_shown();
        if appears {
            self.shown.to_with(1., motion::POP);
        } else if said == self.said {
            return;
        }
        let config = match said {
            Said::News => motion::SETTLE,
            _ => motion::STRETCH,
        };
        for (spring, size) in self.size.iter_mut().zip(size) {
            if appears {
                spring.jump(size);
            } else {
                spring.to_with(size, config);
            }
        }
        for (spring, other) in self.words.iter_mut().zip(Said::ALL) {
            let opacity = f32::from(other == said);
            // The white uncovers what's new: there is nothing to fade.
            if appears || said == Said::News {
                spring.jump(opacity);
            } else {
                spring.to(opacity);
            }
        }
        match said {
            Said::Ready => self.fill.jump(0.),
            // Seen again, it is as full as it should be by now.
            Said::Updating if appears => self.fill.jump(self.fill.target()),
            Said::Updating => {}
            Said::News => self.drain.to(1.),
        }
        if said != Said::News {
            self.drain.jump(0.);
        }
        self.said = said;
    }

    fn hide(&mut self) {
        self.shown.to_with(0., motion::QUICK);
    }

    /// The bubble as it is now: its words, and over them the white with "Updating…" on it.
    fn render(&self, words: Div, colors: &Colors) -> Div {
        let [width, height] = [self.size[0].value(), self.size[1].value()];
        let filled = [self.drain.value(), self.fill.value()];
        let white = filled_pill(
            [width, height],
            filled,
            Said::Updating.words(&self.version),
            colors,
        );
        div()
            .w(px(width))
            .h(px(height))
            .rounded_full()
            .bg(colors.bubble)
            .border_1()
            .border_color(colors.bubble_border)
            .text_size(px(BUBBLE_TEXT_SIZE))
            .font_weight(FontWeight::MEDIUM)
            .whitespace_nowrap()
            .child(words)
            // Over the border too.
            .children(white.map(|white| white.mt(px(-1.)).ml(px(-1.))))
    }
}

/// The white part of a pill of that size that fills up, `from` and `to` a share of its width, with
/// what the pill says on it.
pub(crate) fn filled_pill(
    [width, height]: [f32; 2],
    [from, to]: [f32; 2],
    words: SharedString,
    colors: &Colors,
) -> Option<Div> {
    let from = from.clamp(0., 1.) * width;
    let to = to.clamp(0., 1.) * width;
    (to > from).then(|| {
        div()
            .absolute()
            .top_0()
            .left(px(from))
            .w(px(to - from))
            .h(px(height))
            .overflow_hidden()
            .child(
                layer(width, height)
                    .left(px(-from))
                    .justify_center()
                    .rounded_full()
                    .bg(colors.knob)
                    .text_color(colors.control_on_text)
                    .child(words),
            )
    })
}

/// What the bubble holds, as large as it is, its border included.
fn layer(width: f32, height: f32) -> Div {
    div()
        .absolute()
        .top_0()
        .w(px(width))
        .h(px(height))
        .flex()
        .items_center()
}

impl Companion {
    /// Launched by an update: it is there as the last version left it, watching the bubble full.
    pub(super) fn enter_updated(&mut self, version: Version) {
        let offer = &mut self.rig.offer;
        offer.news = Some(News {
            version,
            seen_at: None,
            told_at: None,
        });
        offer.fill.jump(1.);
        let look = [LOOK_AT_ENDS[1], LOOK_UP];
        self.rig.look_override = Some(look);
        self.rig.look_toward(look, [0., 0.]);
        for spring in self.rig.turn.iter_mut().chain(&mut self.rig.look) {
            spring.jump(spring.target());
        }
    }

    /// The update was chosen in the tray icon's menu, or in the settings: it comes out for it, wherever it hides.
    pub fn update(&mut self, cx: &mut Context<Self>) {
        if self.away() {
            self.come_out(cx);
        }
        self.start_update(cx);
    }

    fn start_update(&mut self, cx: &mut Context<Self>) {
        self.wake();
        play(Sound::Choose);
        Updates::global(cx).update(cx, |updates, cx| updates.start(cx));
    }

    fn put_off_update(&mut self, cx: &mut Context<Self>) {
        play(Sound::Tick);
        // News again once it is back.
        self.rig.offer.offered_at = None;
        Updates::global(cx).update(cx, |updates, cx| updates.put_off(cx));
    }

    fn open_news(&mut self) {
        let Some(news) = self.rig.offer.news.take() else {
            return;
        };
        self.react();
        if platform::open(OsStr::new(&news.version.notes())) {
            Self::marvel(&mut self.timeline);
        }
    }

    pub(super) fn update_failed(&mut self) {
        if !self.away() {
            self.refuse("Update failed");
        }
    }

    /// Whether an update keeps it busy: it doesn't fall asleep meanwhile.
    pub(super) fn busy_updating(&self) -> bool {
        let offer = &self.rig.offer;
        self.over_offer || (offer.is_shown() && offer.said != Said::Ready)
    }

    /// Shows the bubble for what there is to say of an update, if anything, and lets the new
    /// version in once it is installed.
    pub(super) fn follow_update(&mut self, window: &Window, cx: &mut Context<Self>) {
        let now = self.timeline.now();
        let updates = Updates::global(cx);
        let (stage, version, put_off) = {
            let updates = updates.read(cx);
            (updates.stage(), updates.version(), updates.is_put_off())
        };
        match stage {
            Stage::Updating(done) => self.rig.offer.fill.to(done),
            Stage::Installed => self.rig.offer.fill.to(1.),
            _ => {}
        }

        let out = self.mode == Mode::Idle && !self.away();
        let news = self.rig.offer.news.as_ref().map(|news| news.version);
        let said = if !out {
            None
        } else if news.is_some() {
            self.tell_news(now)
        } else {
            match stage {
                Stage::Updating(_) | Stage::Installed | Stage::Leaving => Some(Said::Updating),
                Stage::Ready if !put_off && self.may_offer(now) => Some(Said::Ready),
                _ => None,
            }
        };
        let was_shown = self.rig.offer.is_shown();
        let Some((said, version)) = said.zip(news.or(version)) else {
            if was_shown {
                self.hide_offer();
            }
            return;
        };

        let version = version.to_string();
        let size = said.size(&version, |text| text_width(text, window));
        self.rig.offer.version = version.into();
        self.rig.offer.say(said, size);
        if !was_shown {
            // Near the top or the left of the screen, it steps aside for the bubble to fit.
            let side = self.rig.geometry.companion;
            self.make_room(
                [size[0].max(side), side + BUBBLE_ABOVE + size[1]],
                window.scale_factor(),
            );
            match said {
                Said::Ready => self.show_offer(now),
                // Already there as this version launched.
                Said::Updating if news.is_some() => {
                    self.rig.offer.shown.jump(1.);
                    for spring in &mut self.rig.shift {
                        spring.jump(0.);
                    }
                }
                _ => {}
            }
        }
        if said == Said::Updating {
            let done = self.rig.offer.fill.value().clamp(0., 1.);
            if !self.timeline.busy() {
                self.rig.look_override =
                    Some([lerp(LOOK_AT_ENDS[0], LOOK_AT_ENDS[1], done), LOOK_UP]);
            }
            let left_alone = !self.pressed && !self.dragging && self.flight.is_none();
            if stage == Stage::Installed && self.rig.offer.is_full() && left_alone {
                updates.update(cx, |updates, cx| updates.restart(cx));
            }
        }
    }

    /// Whether the newer version may be offered now: when nothing else goes on. Out for a copy
    /// only, it does it once, for a while; never seen, the tray icon's menu does it instead.
    fn may_offer(&self, now: f64) -> bool {
        let offer = &self.rig.offer;
        let offered = offer.is_shown() && offer.said == Said::Ready;
        let in_time = match self.presence {
            Presence::Always => true,
            Presence::OnCopy => {
                self.over_offer
                    || offer
                        .offered_at
                        .is_none_or(|at| offered && now - at < OFFERED_FOR)
            }
            Presence::Never => false,
        };
        in_time && !self.asleep() && (offered || (self.free() && self.rig.bubble.is_hidden()))
    }

    fn show_offer(&mut self, now: f64) {
        // It may be back after a nap: only the first time is news.
        if self.rig.offer.offered_at.replace(now).is_some() {
            return;
        }
        play(Sound::Notice);
        self.rig.look_override = Some(LOOK_AT_OFFER);
        self.rig.eye_scale.to_with(HOVER_EYES, motion::POP);
        self.timeline.cue(LOOK_AT_OFFER_FOR, |rig| {
            rig.look_override = None;
            rig.eye_scale.to_with(1., motion::POP);
        });
    }

    /// The full bubble empties into what's new, then leaves after a while.
    fn tell_news(&mut self, now: f64) -> Option<Said> {
        let over = self.over_offer;
        let news = self.rig.offer.news.as_mut()?;
        let seen_at = *news.seen_at.get_or_insert(now);
        if now - seen_at < FULL_FOR {
            return Some(Said::Updating);
        }
        match news.told_at {
            None => {
                news.told_at = Some(now);
                self.be_proud();
            }
            Some(at) if now - at > NEWS_FOR && !over => {
                self.rig.offer.news = None;
                return None;
            }
            Some(_) => {}
        }
        Some(Said::News)
    }

    fn be_proud(&mut self) {
        self.react();
        play(Sound::Star);
        let rig = &mut self.rig;
        rig.body.scale_x.kick(PROUD_SQUASH[0]);
        rig.body.scale_y.kick(PROUD_SQUASH[1]);
        for eye in &mut rig.eyes {
            eye.set_shape(EyeShape::Arch, motion::POP);
        }
        self.timeline.cue(SMILE_FOR, |rig| {
            for eye in &mut rig.eyes {
                eye.set_shape(EyeShape::Circle, motion::MORPH);
            }
        });
    }

    fn hide_offer(&mut self) {
        self.rig.offer.hide();
        if !self.timeline.busy() && !self.asleep() && !self.away() {
            self.rig.look_override = None;
        }
        // The open panel has its own room, and gives it back as it closes.
        if self.mode == Mode::Idle && !self.dragging {
            let home = self.home_shift();
            for (spring, home) in self.rig.shift.iter_mut().zip(home) {
                spring.to_with(home, motion::GLIDE);
            }
        }
    }

    /// The bubble. Where it is, the window takes clicks.
    pub(super) fn offer_bubble(
        &self,
        above_head: [f32; 2],
        fade: f32,
        pixels: f32,
        colors: &Colors,
        cx: &Context<Self>,
    ) -> Option<Div> {
        let at = self.offer_at.clone();
        at.set(None);
        let offer = &self.rig.offer;
        let shown = offer.shown.value();
        let opacity = shown.clamp(0., 1.) * fade;
        if opacity < GONE {
            return None;
        }
        // As the words' bubble: it pops up from below, and leaves upwards at its size.
        let (below, scale) = if offer.is_shown() {
            (BUBBLE_RISE * (1. - shown), lerp(BUBBLE_FROM, 1., shown))
        } else {
            (BUBBLE_LEAVE * (1. - shown).clamp(0., 1.), 1.)
        };
        let words = self.offer_words(colors, cx);
        let measure = canvas(move |bounds, _, _| at.set(Some(bounds)), |_, _, _, _| {})
            .absolute()
            .size_full();
        Some(
            place_bubble(
                offer
                    .render(words, colors)
                    .when(offer.is_shown(), |bubble| bubble.child(measure)),
                [above_head[0], above_head[1] - below],
                scale,
                pixels,
            )
            .opacity(opacity),
        )
    }

    /// What it says on the dark, with its buttons while it can be clicked.
    fn offer_words(&self, colors: &Colors, cx: &Context<Self>) -> Div {
        let offer = &self.rig.offer;
        let [width, height] = [offer.size[0].value(), offer.size[1].value()];
        let live = |said| offer.is_shown() && offer.said == said;
        let words = Said::ALL.into_iter().filter_map(|said| {
            let opacity = offer.words[said as usize].value().clamp(0., 1.);
            if opacity < GONE {
                return None;
            }
            let text = said.words(&offer.version);
            let layer = layer(width, height).left_0().opacity(opacity);
            Some(match said {
                Said::Ready => layer
                    .pl(px(PADDING))
                    .child(text)
                    .child(update_button(live(said), colors, cx))
                    .child(put_off_button(live(said), colors, cx))
                    .into_any_element(),
                Said::Updating => layer.justify_center().child(text).into_any_element(),
                Said::News => layer
                    .id(NEWS)
                    .group(NEWS)
                    .pl(px(PADDING))
                    .gap(px(ARROW_GAP))
                    .child(text)
                    .child(
                        icon(IconName::ArrowUpRight, colors.text_muted)
                            .size(px(ARROW))
                            .group_hover(NEWS, |arrow| arrow.text_color(colors.text)),
                    )
                    .when(live(said), |news| {
                        news.on_click(cx.listener(|this, _, _, _| this.open_news()))
                    })
                    .into_any_element(),
            })
        });
        // Over the border too, as the white: the words don't move as it goes over them.
        layer(width, height)
            .top(px(-1.))
            .left(px(-1.))
            .overflow_hidden()
            .children(words)
    }
}

const NEWS: &str = "whats-new";

fn update_button(live: bool, colors: &Colors, cx: &Context<Companion>) -> impl IntoElement {
    let hover = colors.knob;
    div()
        .id("update")
        .flex_none()
        .ml(px(GAP))
        .h(px(BUTTON_HEIGHT))
        .px(px(BUTTON_PADDING))
        .flex()
        .items_center()
        .rounded_full()
        .bg(colors.control_on)
        .text_color(colors.control_on_text)
        .hover(move |button| button.bg(hover))
        .child(UPDATE)
        .when(live, |button| {
            button.on_click(cx.listener(|this, _, _, cx| this.start_update(cx)))
        })
}

fn put_off_button(live: bool, colors: &Colors, cx: &Context<Companion>) -> impl IntoElement {
    let hover = colors.chip_hover;
    div()
        .id("put-off-update")
        .flex_none()
        .ml(px(PUT_OFF_ROOM[0]))
        .size(px(PUT_OFF))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .hover(move |button| button.bg(hover))
        .child(icon(IconName::Xmark, colors.text_muted).size(px(PUT_OFF_ICON)))
        .when(live, |button| {
            button.on_click(cx.listener(|this, _, _, cx| this.put_off_update(cx)))
        })
}

fn text_width(text: SharedString, window: &Window) -> f32 {
    let mut style = window.text_style();
    style.font_family = ui::Theme::dark().font_family.into();
    style.font_weight = FontWeight::MEDIUM;
    let run = style.to_run(text.len());
    let line = window
        .text_system()
        .shape_line(text, px(BUBBLE_TEXT_SIZE), &[run], None);
    f32::from(line.width())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Five pixels a letter.
    fn size(said: Said) -> [f32; 2] {
        said.size("1.1", |text| text.chars().count() as f32 * 5.)
    }

    fn run(offer: &mut Offer, seconds: f32) {
        for _ in 0..(seconds * 240.) as usize {
            for spring in offer.springs() {
                spring.step(1. / 240.);
            }
        }
    }

    #[test]
    fn it_narrows_to_fill_up_then_widens_for_the_news() {
        let [ready, updating, news] = Said::ALL.map(size);
        assert!(updating[0] < news[0] && news[0] < ready[0]);
        assert!(updating[1] < ready[1] && updating[1] == news[1]);
    }

    #[test]
    fn says_the_version() {
        assert_eq!(Said::Ready.words("1.1"), "1.1 is ready");
        assert_eq!(Said::News.words("0.1.2"), "What’s new in 0.1.2");
    }

    #[test]
    fn it_empties_into_the_news_once_full() {
        let mut offer = Offer::new();
        assert!(!offer.is_shown() && offer.height() == 0.);
        offer.say(Said::Ready, size(Said::Ready));
        assert_eq!(offer.size[0].value(), size(Said::Ready)[0]);
        run(&mut offer, 1.);
        assert!((offer.height() - HEIGHTS[0] - BUBBLE_ABOVE).abs() < 0.1);

        offer.say(Said::Updating, size(Said::Updating));
        assert!(offer.size[0].value() > size(Said::Updating)[0]);
        offer.fill.to(0.9);
        run(&mut offer, 3.);
        assert!(!offer.is_full());
        // The panel was opened meanwhile.
        offer.hide();
        offer.fill.to(0.95);
        offer.say(Said::Updating, size(Said::Updating));
        assert_eq!(offer.fill.value(), 0.95);
        offer.fill.to(1.);
        run(&mut offer, 3.);
        assert!(offer.is_full() && offer.drain.value() == 0.);

        offer.say(Said::News, size(Said::News));
        run(&mut offer, 3.);
        assert!(offer.drain.value() > FULL);
        assert_eq!(offer.words.map(|spring| spring.value()), [0., 0., 1.]);

        offer.hide();
        run(&mut offer, 1.);
        assert!(offer.height() < 0.1);
        // Another one starts empty.
        offer.say(Said::Ready, size(Said::Ready));
        assert_eq!([offer.fill.value(), offer.drain.value()], [0., 0.]);
    }
}
