mod arrange;
mod away;
mod browse;
mod carried;
mod celebrate;
mod christmas;
mod copy;
mod details;
mod drag;
mod drag_out;
mod drop_in;
mod excerpt;
mod eye;
mod eye_shapes;
mod figure;
mod filter;
mod form;
mod goo;
mod idle;
mod intro;
mod layout;
mod link;
mod menu;
pub(crate) mod mimic;
pub(crate) mod mini;
pub(crate) mod motion;
pub(crate) mod offer;
mod outfit;
mod panel;
mod pet;
mod pose;
mod rich;
mod rig;
mod sleep;
mod solid;
mod stack;
pub(crate) mod stage;
mod throw;
mod timeline;
mod unfold;
mod wrapped;
mod wrapped_card;
mod wrapped_scene;

use std::ffi::OsString;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use gpui::{
    App, Context, DragMoveEvent, Entity, ExternalPaths, FocusHandle, Focusable, KeyDownEvent,
    MouseButton, MouseDownEvent, Pixels, Point, ScrollHandle, SharedString, Subscription, Window,
    canvas, div, point, prelude::*, px,
};
use jiff::civil::Date;
use platform::{AppWindow, Overlay};
use sound::{Sound, play, play_with};
use state::{
    ClipId, Clips, ClipsEvent, ClipsView, CollectionId, Kind, Milestone, Presence, Settings,
    Source, Style, Tab, UpdateAsked, UpdateFailed, Updates, Wear,
};
use ui::{ActiveTheme, IconName, TextInput, TextInputEvent};

use arrange::{TabSlots, TabSorting};
use away::Away;
use browse::Browsing;
use carried::Follower;
use details::{Details, Extra};
use excerpt::Excerpts;
use eye_shapes::EyeShape;
use figure::Figure;
use form::Morph;
use idle::Idle;
use layout::Layout;
use menu::{Action, Item, Key, Menu, Target};
use mimic::{Mimic, Paint};
use outfit::Outfit;
use panel::{ANIMATED_ROWS, ROW_PITCH, Scrolled};
use pet::Petting;
use pose::{Pose, polygon};
use rig::{ClosedTab, Geometry, Rig};
use throw::Flight;
use timeline::{BLINK_HOLD_MS, BLINK_SHUT, Timeline};
use wrapped::Show;

// A long frame (a hitch, a breakpoint) must not make anything leap.
const MAX_FRAME: f32 = 0.05;
const BREATH_PERIOD: f32 = 3.2;
const SLEEP_BREATH_PERIOD: f32 = 4.4;
// Lets the previous app take the foreground before it gets Ctrl+V.
const PASTE_DELAY: Duration = Duration::from_millis(40);
pub(super) const COPIED_FOR: Duration = Duration::from_millis(1500);
const MENU_BELOW_TAB: f32 = 6.;
const FOLLOW_FOR: f64 = 2.5;
const FOLLOW_RANGE: f32 = 240.;
const HOVER_LIFT: f32 = -2.;
const HOVER_EYES: f32 = 1.08;
const OPEN_EYE_DELAYS: [f32; 2] = [75., 40.];
const OPEN_HEADER_AT: f32 = 165.;
const OPEN_SEARCH_AT: f32 = 205.;
const OPEN_ROWS_AT: f32 = 245.;
const GLANCE_AT_LIST_FOR: [f32; 2] = [160., 420.];
const CLOSE_BODY_AT: f32 = 70.;
const LANDED_WITHIN: f32 = 8.;
const LANDING_TIMEOUT: f32 = 600.;
const LANDING_SQUASH: [f32; 2] = [2.2, -3.2];
const LANDING_EYE_SQUASH: f32 = -3.5;
const FAVORITE_SPREAD: [f32; 2] = [3., 2.];
const FAVORITE_MERGE_AT: f32 = 130.;
const MERGED_WITHIN: f32 = 1.5;
const MERGE_TIMEOUT: f32 = 400.;
const BLOOM_AFTER: f32 = 40.;
const STAR_TURN: f32 = 72.;
const STAR_SCALE: [f32; 2] = [1.15, 1.1];
const SPLIT_AT: f32 = 900.;
const UNTURN_AT: f32 = 1440.;
const DROP_RISE: f32 = 12.;
const DROP_GAP: f32 = 2.5;
const DROP_GATHER_AT: f32 = 150.;
const DROP_SCALE: f32 = 1.16;
const DROP_STRETCH: [f32; 2] = [0.97, 1.05];
const DROP_FALL_AT: f32 = 280.;
const HEAVY_DROP_SCALE: f32 = 1.42;
const HEAVY_STRAIN: [f32; 2] = [1.07, 0.94];
const HEAVY_TREMBLES: [(f32, f32); 2] = [(60., 70.), (170., -60.)];
const TREMBLES_FROM: f32 = 0.2;
const HEAVY_HOLD: f32 = 280.;
const HEAVY_SPLAT: f32 = 1.7;
const HEAVY_PITCH: f32 = 0.82;
const SHUTTER_AFTER: f32 = 260.;
const SHUTTER_HOLD: f32 = 70.;
const DROP_FALL_PAST: f32 = 24.;
const DROP_FALL_TIMEOUT: f32 = 400.;
const DROP_TAIL: f32 = 0.6;
const SPLAT_SINK: f32 = 3.;
const SPLAT_SPREAD: f32 = 3.;
const SPLAT_SQUASH: [f32; 2] = [1.4, -2.];
const BURST_AFTER: f32 = 60.;
const SMILE_FOR: f32 = 920.;
const SMILE_IN_PANEL_FOR: f32 = 700.;
const MIMIC_FOR: f32 = 1500.;
const NEW_ROW_FROM: f32 = -0.55 * ROW_PITCH;
pub(super) const TAB_SLIDE: f32 = 8.;
pub(super) const TAB_BLUR: f32 = 3.;
const PAGE_LOOK: f32 = 1.4;
const PAGE_EYE_KICK: f32 = -3.;
const PAGE_GLANCE_MS: f32 = 380.;
const PAGE_BLINK_MS: f32 = 220.;
const PAGE_BLINK_STAGGER_MS: f32 = 40.;
const PAGE_GONE: f32 = 0.01;
const DROP_EYE_KICK: f32 = 3.;
const CRUMPLE_SQUASH: [f32; 2] = [1.2, 0.4];
const CRUMPLE_TILT: f32 = 12.;
const CRUMPLE_DROP_AT: f32 = 150.;
const CRUMPLE_LANDS_AT: f32 = 420.;
const CRUMPLE_LANDS_KICK: [f32; 2] = [-2.5, 5.];
const CRUMPLE_HOP: f32 = -60.;
const CRUMPLE_ENDS_AT: f32 = 560.;
const GAP_CLOSES_AT: f32 = 90.;
const DUPLICATE_SHAKE_AT: f32 = 130.;
const DUPLICATE_SHAKE: [f32; 2] = [150., 90.];
const DUPLICATE_LOOKS: [(f32, [f32; 2]); 2] = [(360., [-0.9, 0.25]), (610., [0., 0.15])];
const DUPLICATE_ENDS_AT: f32 = 1260.;
const SECRET_TURN: f32 = -6.;
const SECRET_PEEK_AT: f32 = 1300.;
const SECRET_OPEN_AT: f32 = 1540.;
const BUBBLE_ABOVE: f32 = 10.;
const BUBBLE_PADDING: [f32; 2] = [10., 5.];
const BUBBLE_TEXT_SIZE: f32 = 11.5;
const BUBBLE_TILE: f32 = 22.;
const BUBBLE_GAP: f32 = 7.;
fn search_placeholder(count: usize) -> String {
    match count {
        0 => "Search clips…".to_owned(),
        1 => "Search 1 clip…".to_owned(),
        count => format!("Search {} clips…", wrapped::grouped(count)),
    }
}

const BUBBLES_GONE_AT: f32 = 0.3;
const SETTLED: f32 = 0.001;
const COPIED_BUBBLE: f32 = 1100.;
const DUPLICATE_BUBBLE: f32 = 1300.;
const SECRET_BUBBLE: f32 = 1500.;
const PASTE_AFTER_LANDING: f32 = 30.;
const PASTE_HOP_AT: f32 = 110.;
const PASTE_ENDS_AT: f32 = 810.;
const PASTED_BUBBLE: f32 = 1100.;
const NOT_FOUND: &str = "File not found";
const OPENED_LOOK: [f32; 2] = [-0.2, -1.];
const OPENED_STRETCH_KICK: f32 = 1.5;
const OPENED_RISE_KICK: f32 = -60.;
const OPENED_EYE_KICK: f32 = 3.;
const OPENED_SMILE_AT: f32 = 380.;
const OPENED_ENDS_AT: f32 = 900.;
const READ_AHEAD: usize = 30;
const CONTENT_GONE: f32 = 0.01;
const SCROLLBAR_LINGER: f64 = 0.8;
/// Clicking the tray icon first takes the focus from the panel, which closes it.
const REOPEN_AFTER_BLUR: Duration = Duration::from_millis(400);

#[derive(Clone, Copy, Debug)]
struct Sorting {
    clip: ClipId,
    from: usize,
    to: usize,
}

impl Sorting {
    fn shift(sorting: Option<Self>, i: usize, layout: &Layout, column_pitch: f32) -> [f32; 2] {
        let Some(Self { from, to, .. }) = sorting else {
            return [0., 0.];
        };
        let goes_to = if i == from {
            to
        } else if from < i && i <= to {
            i - 1
        } else if to <= i && i < from {
            i + 1
        } else {
            i
        };
        let [x, y] = layout.spot(i, column_pitch);
        let [to_x, to_y] = layout.spot(goes_to, column_pitch);
        [to_x - x, to_y - y]
    }
}

struct Naming {
    input: Entity<TextInput>,
    renaming: Option<CollectionId>,
    _blur: Subscription,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Mode {
    Idle,
    Open,
}

pub struct Companion {
    clips: Entity<Clips>,
    rows_shown: Vec<ClipId>,
    excerpts: Excerpts,
    overlay: Overlay,
    list_focus: FocusHandle,
    mode: Mode,
    rig: Rig,
    timeline: Timeline,
    idle: Idle,
    hover: bool,
    pressed: bool,
    grab: Option<Point<Pixels>>,
    dragging: bool,
    newly_placed: bool,
    pace: [f32; 2],
    flight: Option<Flight>,
    petting: Petting,
    moved_for_room: [f32; 2],
    selected: usize,
    scroll_drag: Option<(Scrolled, f32, f32)>,
    scrollbar_used_at: f64,
    text_scrollbar_used_at: f64,
    search: Entity<TextInput>,
    tabs_scroll: ScrollHandle,
    naming: Option<Naming>,
    menu: Option<Menu>,
    menu_leaving: Option<Menu>,
    details: Option<Details>,
    wrapped: Option<Show>,
    sorting: Option<Sorting>,
    tab_sorting: Option<TabSorting>,
    tab_landing: Option<usize>,
    tab_slots: Rc<TabSlots>,
    dragged: Option<ClipId>,
    dragging_out: bool,
    follower: Option<Follower>,
    carrying_files: bool,
    files_held_since: Option<f64>,
    opened_for_files: Option<bool>,
    away: Away,
    full_screen_since: Option<f64>,
    presence: Presence,
    needed_at: f64,
    full_screen_checked_at: f64,
    browsing: Option<Browsing>,
    previous: Option<AppWindow>,
    cursor: Option<Point<Pixels>>,
    cursor_moved_at: f64,
    mouse_at_rest: Option<[i32; 2]>,
    breath: f32,
    active_at: f64,
    asleep_since: Option<f64>,
    wear: Wear,
    outfit: Option<Outfit>,
    outfit_of_day: Option<Outfit>,
    dressed_for: Option<Date>,
    calendar_seen_at: f64,
    milestone: Option<Milestone>,
    sleep_after: Option<f64>,
    view: ClipsView,
    /// Not on the companion's clock, which stops while it is hidden.
    blurred_at: Option<Instant>,
    last_frame: Instant,
    scale: f32,
    paste_key: Option<platform::PasteKey>,
    cancel_paste_order_at: std::rc::Rc<std::cell::Cell<Option<gpui::Bounds<Pixels>>>>,
    offer_at: std::rc::Rc<std::cell::Cell<Option<gpui::Bounds<Pixels>>>>,
    over_offer: bool,
}

impl Companion {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe_window_activation(window, |this, window, cx| {
            if this.mode != Mode::Open {
                return;
            }
            if !window.is_window_active() {
                this.blurred_at = Some(Instant::now());
                this.close();
            } else if this.opened_for_files.take().is_some() {
                window.focus(&this.search.focus_handle(cx), cx);
            }
        })
        .detach();
        let settings = Settings::global(cx);
        cx.observe(&settings, |this, settings, cx| {
            this.sleep_after = sleep_after(&settings, cx);
            let flat = flat(&settings, cx);
            if flat != this.rig.flat.target() {
                this.rig.flat.to(flat);
                this.wake();
            }
            let form = settings.read(cx).form();
            if form != this.rig.form.form() {
                this.rig.form.to(form);
                this.wake();
            }
            let wear = settings.read(cx).wear();
            if wear != this.wear {
                this.wear = wear;
                this.wake();
            }
            let presence = settings.read(cx).presence();
            if presence != this.presence {
                this.presence = presence;
                this.wake();
                this.return_if_clear(cx);
            }
            let view = settings.read(cx).clips_view();
            if view != this.view {
                let first = this.layout(cx).first_from(this.rig.scroll.target());
                this.view = view;
                this.relayout(first, cx);
            }
        })
        .detach();
        let clips = Clips::global(cx);
        cx.subscribe(&clips, |this, _, event, cx| this.on_clips(event, cx))
            .detach();
        let updates = Updates::global(cx);
        cx.subscribe(&updates, |this, _, _: &UpdateFailed, _| {
            this.update_failed()
        })
        .detach();
        cx.subscribe(&updates, |this, _, _: &UpdateAsked, cx| this.update(cx))
            .detach();
        let list_focus = cx.focus_handle();
        let search = cx.new(|cx| TextInput::new("", cx).typed_from(list_focus.clone()));
        cx.subscribe(&search, |this, _, _: &TextInputEvent, cx| {
            this.on_search(cx)
        })
        .detach();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(away::RETURN_CHECK).await;
                if this
                    .update(cx, |this, cx| {
                        this.return_if_clear(cx);
                        this.keep_drawing(cx);
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        let geometry = Geometry::new(&cx.theme().metrics);
        let mut companion = Self {
            clips,
            rows_shown: Vec::new(),
            excerpts: Excerpts::default(),
            overlay: Overlay::attach(window),
            list_focus,
            mode: Mode::Idle,
            rig: Rig::compact(geometry, ANIMATED_ROWS),
            timeline: Timeline::default(),
            idle: Idle::new(),
            hover: false,
            pressed: false,
            grab: None,
            dragging: false,
            newly_placed: false,
            pace: [0., 0.],
            flight: None,
            petting: Petting::default(),
            moved_for_room: [0., 0.],
            selected: 0,
            scroll_drag: None,
            scrollbar_used_at: f64::NEG_INFINITY,
            text_scrollbar_used_at: f64::NEG_INFINITY,
            search,
            tabs_scroll: ScrollHandle::new(),
            naming: None,
            menu: None,
            menu_leaving: None,
            details: None,
            wrapped: None,
            sorting: None,
            tab_sorting: None,
            tab_landing: None,
            tab_slots: Rc::default(),
            dragged: None,
            dragging_out: false,
            follower: None,
            carrying_files: false,
            files_held_since: None,
            opened_for_files: None,
            away: Away::Here,
            full_screen_since: None,
            presence: settings.read(cx).presence(),
            needed_at: 0.,
            full_screen_checked_at: f64::NEG_INFINITY,
            browsing: None,
            previous: None,
            cursor: None,
            cursor_moved_at: f64::NEG_INFINITY,
            mouse_at_rest: None,
            breath: 0.,
            active_at: 0.,
            asleep_since: None,
            wear: settings.read(cx).wear(),
            outfit: None,
            outfit_of_day: None,
            dressed_for: None,
            calendar_seen_at: f64::NEG_INFINITY,
            milestone: None,
            sleep_after: sleep_after(&settings, cx),
            view: settings.read(cx).clips_view(),
            blurred_at: None,
            last_frame: Instant::now(),
            scale: window.scale_factor(),
            paste_key: None,
            cancel_paste_order_at: Default::default(),
            offer_at: Default::default(),
            over_offer: false,
        };
        companion.rig.flat.jump(flat(&settings, cx));
        companion.rig.form = Morph::new(settings.read(cx).form());
        companion.listen_to_paste_key(cx);
        if let Some(place) = settings.read(cx).place() {
            companion.go_to(place.at);
        }
        match (updates.read(cx).updated(), companion.presence) {
            (Some(version), _) => companion.enter_updated(version),
            (None, Presence::Always) => companion.enter(),
            (None, Presence::OnCopy | Presence::Never) => companion.start_hidden(),
        }
        companion
    }

    fn anchor(&self) -> [f32; 2] {
        let [x, y] = self.rig.geometry.anchor;
        [x + self.rig.shift[0].value(), y + self.rig.shift[1].value()]
    }

    fn pose(&self) -> Pose {
        Pose::new(&self.rig, self.anchor(), self.breath.sin())
    }

    /// Were a single request lost, the companion would stay still for good.
    fn keep_drawing(&self, cx: &mut Context<Self>) {
        if self.away != Away::Gone && self.last_frame.elapsed() >= away::RETURN_CHECK {
            cx.notify();
        }
    }

    fn neutral(&mut self) {
        let lifted = self.hover && self.mode == Mode::Idle;
        let panel_eyes = self.panel_eyes();
        let here = !self.away();
        let rig = &mut self.rig;
        if here {
            rig.hiding.out.to_with(0., motion::BODY);
        }
        let geometry = rig.geometry;
        let (homes, radius) = match self.mode {
            Mode::Open => panel_eyes,
            Mode::Idle => (geometry.eyes, geometry.eye_radius),
        };
        for (eye, home) in rig.eyes.iter_mut().zip(homes) {
            eye.set_shape(EyeShape::Circle, motion::MORPH);
            eye.scale_x.to_with(1., motion::JELLY);
            eye.scale_y.to_with(1., motion::JELLY);
            eye.rotation.to_with(0., motion::MORPH);
            eye.blink.to_with(1., motion::BLINK);
            eye.go_to(home, motion::EYES);
            eye.radius.to_with(radius, motion::EYES);
        }
        rig.link_bar.to_with(0., motion::QUICK);
        rig.look_override = None;
        rig.spin.to_with(0., motion::QUICK);
        let body = &mut rig.body;
        body.rotation.to_with(0., motion::BODY);
        body.x.to_with(0., motion::BODY);
        body.y
            .to_with(if lifted { HOVER_LIFT } else { 0. }, motion::BODY);
        body.scale_x.to_with(1., motion::JELLY);
        body.scale_y.to_with(1., motion::JELLY);
        rig.eye_scale
            .to_with(if lifted { HOVER_EYES } else { 1. }, motion::POP);
    }

    fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.mode == Mode::Open {
            return;
        }
        if self.away() {
            self.come_out(cx);
            self.rig.hiding.come_in_open();
        }
        self.wake();
        self.search.update(cx, |search, cx| search.set_text("", cx));
        self.naming = None;
        self.rig.new_field.jump(0.);
        self.rig.tabs_offset.jump(0.);
        self.rig.hover.clear();
        self.menu = None;
        self.menu_leaving = None;
        self.details = None;
        self.rig.page.reset();
        self.wrapped = None;
        self.rig.wrapped.jump(0.);
        self.clips.update(cx, |clips, cx| clips.show_history(cx));
        self.timeline.interrupt();
        self.mode = Mode::Open;
        self.flight = None;
        self.petting = Petting::default();
        self.make_room(self.rig.geometry.panel, window.scale_factor());
        play(Sound::Open);
        self.hover = false;
        self.mouse_at_rest = platform::mouse_on_screen();
        self.selected = 0;
        self.rig.scroll.jump(0.);
        self.rig.held_header = None;
        self.overlay.set_activatable(true);
        self.focus_search(window, cx);
        if self.carrying_files {
            self.opened_for_files = Some(false);
        } else {
            self.overlay.activate();
        }

        let rig = &mut self.rig;
        let geometry = rig.geometry;
        rig.look_override = None;
        rig.tint.fade(motion::QUICK);
        rig.bubble.hide();
        rig.link_bar.to_with(0., motion::QUICK);
        for eye in &mut rig.eyes {
            eye.set_shape(EyeShape::Circle, motion::MORPH);
            eye.scale_x.to_with(1., motion::JELLY);
            eye.scale_y.to_with(1., motion::JELLY);
            eye.scale_y.kick(4.);
            eye.blink.to(1.);
        }
        let body = &mut rig.body;
        body.rotation.to_with(0., motion::BODY);
        body.x.to_with(0., motion::BODY);
        body.y.to_with(0., motion::BODY);
        body.scale_x.to_with(1., motion::JELLY);
        body.scale_x.kick(-1.);
        body.scale_y.to_with(1., motion::JELLY);
        body.scale_y.kick(2.5);
        body.width.to_with(geometry.panel[0], motion::PANEL);
        body.height.to_with(geometry.panel[1], motion::PANEL);
        body.radius.to_with(geometry.panel_radius, motion::PANEL);
        rig.eye_scale.to_with(1., motion::POP);

        for (i, delay) in OPEN_EYE_DELAYS.into_iter().enumerate() {
            self.timeline.cue(delay, move |rig| {
                let eye = &mut rig.eyes[i];
                eye.go_to(geometry.panel_eyes[i], motion::TRAVEL);
                eye.radius.to_with(geometry.panel_eye_radius, motion::EYES);
            });
        }
        self.timeline.cue(OPEN_HEADER_AT, |rig| rig.header.show());
        self.timeline.cue(OPEN_SEARCH_AT, |rig| rig.search.show());
        self.rig.bubble.hide();
        self.browsing = None;
        self.timeline.cue(OPEN_ROWS_AT, |rig| {
            for row in &mut rig.rows {
                row.show();
            }
            rig.footer.show();
        });
        let glance = OPEN_ROWS_AT + GLANCE_AT_LIST_FOR[0];
        self.timeline
            .cue(glance, |rig| rig.look_override = Some([0., 1.]));
        self.timeline.cue(glance + GLANCE_AT_LIST_FOR[1], |rig| {
            rig.look_override = None
        });
    }

    pub fn show(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open(window, cx);
    }

    pub fn toggle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.mode {
            Mode::Open => self.close(),
            Mode::Idle
                if self
                    .blurred_at
                    .is_some_and(|at| at.elapsed() < REOPEN_AFTER_BLUR) => {}
            Mode::Idle => self.open(window, cx),
        }
    }

    pub fn toggle_with_keyboard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.mode {
            Mode::Open => self.close_and_return(),
            Mode::Idle => self.open(window, cx),
        }
    }

    fn close(&mut self) {
        self.close_then(|_| {});
    }

    fn close_then(&mut self, after: impl FnOnce(&mut Timeline) + 'static) {
        if self.mode != Mode::Open {
            return;
        }
        self.fold();
        if self.closes_out_of_sight() {
            self.leave_with_panel(CLOSE_BODY_AT);
        } else {
            self.land(after);
        }
    }

    fn fold(&mut self) {
        self.naming = None;
        self.menu = None;
        self.menu_leaving = None;
        self.details = None;
        self.leave_wrapped();
        self.opened_for_files = None;
        self.timeline.interrupt();
        self.mode = Mode::Idle;
        play(Sound::Close);
        self.overlay.set_activatable(false);
        self.neutral();
        let home = self.home_shift();
        let rig = &mut self.rig;
        for (spring, home) in rig.shift.iter_mut().zip(home) {
            spring.to_with(home, motion::SHRINK);
        }
        for reveal in [&mut rig.header, &mut rig.search, &mut rig.footer]
            .into_iter()
            .chain(rig.rows.iter_mut())
        {
            reveal.hide();
        }
        let geometry = rig.geometry;
        self.timeline.cue(CLOSE_BODY_AT, move |rig| {
            let body = &mut rig.body;
            body.width.to_with(geometry.companion, motion::SHRINK);
            body.height.to_with(geometry.companion, motion::SHRINK);
            body.radius
                .to_with(geometry.companion_radius, motion::SHRINK);
            for (eye, home) in rig.eyes.iter_mut().zip(geometry.eyes) {
                eye.go_to(home, motion::SHRINK);
                eye.radius.to_with(geometry.eye_radius, motion::EYES);
                eye.scale_y.kick(-2.5);
            }
        });
    }

    fn land(&mut self, after: impl FnOnce(&mut Timeline) + 'static) {
        let geometry = self.rig.geometry;
        self.timeline.when(
            CLOSE_BODY_AT + LANDING_TIMEOUT,
            move |rig| rig.body.height.value() < geometry.companion + LANDED_WITHIN,
            move |rig, timeline| {
                rig.body.scale_y.kick(LANDING_SQUASH[1]);
                rig.body.scale_x.kick(LANDING_SQUASH[0]);
                for eye in &mut rig.eyes {
                    eye.scale_y.kick(LANDING_EYE_SQUASH);
                }
                after(timeline);
            },
        );
    }

    fn favorite(&mut self) {
        self.wake();
        self.timeline.interrupt();
        self.neutral();
        let open = self.mode == Mode::Open;
        let panel_eyes = self.panel_eyes();
        let rig = &mut self.rig;
        let geometry = rig.geometry;
        let (home, radius) = if open {
            panel_eyes
        } else {
            (geometry.eyes, geometry.eye_radius)
        };
        let centre = [
            (home[0][0] + home[1][0]) / 2.,
            if open {
                home[0][1]
            } else {
                -geometry.companion / 2. + 1.
            },
        ];
        let spread = FAVORITE_SPREAD[usize::from(open)];
        let star_scale = STAR_SCALE[usize::from(open)];

        rig.eyes[0].x.to_with(home[0][0] - spread, motion::EYES);
        rig.eyes[1].x.to_with(home[1][0] + spread, motion::EYES);
        for eye in &mut rig.eyes {
            eye.scale_y.to_with(0.86, motion::JELLY);
        }
        if !open {
            rig.body.scale_y.to_with(0.95, motion::JELLY);
            rig.body.scale_x.to_with(1.03, motion::JELLY);
        }
        self.timeline.cue(FAVORITE_MERGE_AT, move |rig| {
            play(Sound::Merge);
            for eye in &mut rig.eyes {
                eye.go_to(centre, motion::GULP);
                eye.scale_x.to_with(1.15, motion::GULP);
                eye.scale_y.to_with(0.9, motion::GULP);
            }
        });
        self.timeline.when(
            FAVORITE_MERGE_AT + MERGE_TIMEOUT,
            |rig| (rig.eyes[0].x.value() - rig.eyes[1].x.value()).abs() < MERGED_WITHIN,
            move |_, timeline| {
                timeline.cue(BLOOM_AFTER, move |rig| {
                    play(Sound::Star);
                    for eye in &mut rig.eyes {
                        eye.set_shape(EyeShape::Star, motion::POP);
                        eye.scale_x.to_with(1., motion::JELLY);
                        eye.scale_y.to_with(1., motion::JELLY);
                        eye.rotation.to_with(STAR_TURN, motion::SPIN);
                    }
                    rig.eye_scale.to_with(star_scale, motion::POP);
                    rig.eye_scale.kick(3.5);
                    if !open {
                        let body = &mut rig.body;
                        body.scale_y.to_with(1., motion::JELLY);
                        body.scale_y.kick(2.2);
                        body.scale_x.to_with(1., motion::JELLY);
                        body.scale_x.kick(-1.2);
                        body.y.kick(-120.);
                    }
                });
                timeline.cue(BLOOM_AFTER + SPLIT_AT, move |rig| {
                    play(Sound::Split);
                    rig.eye_scale.to_with(1., motion::POP);
                    for (eye, home) in rig.eyes.iter_mut().zip(home) {
                        eye.set_shape(EyeShape::Circle, motion::MORPH);
                        eye.go_to(home, motion::POP);
                        eye.radius.to_with(radius, motion::EYES);
                    }
                    if !open {
                        rig.body.scale_y.kick(1.5);
                    }
                });
                timeline.cue(BLOOM_AFTER + UNTURN_AT, |rig| {
                    for eye in &mut rig.eyes {
                        eye.rotation.jump(0.);
                    }
                });
            },
        );
    }

    fn on_clips(&mut self, event: &ClipsEvent, cx: &mut Context<Self>) {
        if let ClipsEvent::Milestone(milestone) = event {
            self.milestone = Some(*milestone);
        }
        if self.away() && !self.comes_out_for(event, cx) {
            return;
        }
        match event {
            ClipsEvent::Copied { clip, duplicate } => {
                let was_at = self.rows_shown.iter().position(|id| *id == clip.id);
                let clips = self.clips.read(cx);
                let in_history = !clips.filtered() && clips.tab() == Tab::History;
                if *duplicate {
                    self.refuse("Already in your history");
                } else {
                    if in_history {
                        self.slide_rows(was_at, cx);
                    }
                    self.copied(Mimic::of(clip.kind, &clip.content), mimic::weight(clip));
                }
            }
            ClipsEvent::Ignored => self.secret(),
            ClipsEvent::Milestone(_) => {}
        }
    }

    fn slide_rows(&mut self, was_at: Option<usize>, cx: &App) {
        self.selected = 0;
        if self.mode != Mode::Open {
            return;
        }
        self.rig.scroll.to(0.);
        self.rig.held_header = None;
        if self.view == ClipsView::Grid {
            let layout = self.layout(cx);
            let column_pitch = self.column_pitch();
            let last = layout.rows.len().saturating_sub(1);
            self.fit_sort_springs(layout.rows.len());
            for i in 1..=was_at.unwrap_or(last).min(last) {
                self.glide(i, layout.spot(i - 1, column_pitch), &layout);
            }
        } else {
            let moved = was_at.unwrap_or(ANIMATED_ROWS - 1).min(ANIMATED_ROWS - 1);
            for row in &mut self.rig.rows[1..=moved] {
                row.offset.jump(row.offset.value() - ROW_PITCH);
                row.show();
            }
        }
        let row = &mut self.rig.rows[0];
        row.reset(NEW_ROW_FROM);
        row.show();
    }

    fn layout(&self, cx: &App) -> Layout {
        layout(self.clips.read(cx), unix_millis(), self.view)
    }

    fn column_pitch(&self) -> f32 {
        panel::column_pitch(self.rig.geometry.panel[0])
    }

    fn fit_sort_springs(&mut self, rows: usize) {
        self.rig.sort.resize_with(rows, || {
            [0., 0.].map(|_| ui::Spring::new(0., motion::SLIDE))
        });
    }

    fn glide(&mut self, i: usize, from: [f32; 2], layout: &Layout) {
        let to = layout.spot(i, self.column_pitch());
        if let Some(springs) = self.rig.sort.get_mut(i) {
            for ((spring, from), to) in springs.iter_mut().zip(from).zip(to) {
                spring.jump(spring.value() + from - to);
            }
        }
    }

    pub(super) fn toggle_view(&mut self, cx: &mut Context<Self>) {
        let view = match self.view {
            ClipsView::List => ClipsView::Grid,
            ClipsView::Grid => ClipsView::List,
        };
        play(Sound::Tick);
        Settings::global(cx).update(cx, |settings, cx| settings.set_clips_view(view, cx));
    }

    fn relayout(&mut self, first: usize, cx: &mut Context<Self>) {
        self.sorting = None;
        for spring in self.rig.sort.iter_mut().flatten() {
            spring.jump(0.);
        }
        self.rig.held_header = None;
        self.rig.leaving.clip = None;
        self.rig.tab_fade.jump(0.);
        self.rig.tab_fade.to(1.);
        let top = self.layout(cx).reach(first);
        self.rig.scroll.jump(top.clamp(0., self.max_scroll(cx)));
        cx.notify();
    }

    fn tabs(&self, cx: &App) -> Vec<Tab> {
        let collections = self.clips.read(cx).collections();
        let (favorites, others): (Vec<_>, Vec<_>) = collections
            .iter()
            .map(|collection| collection.id)
            .partition(|id| *id == CollectionId::FAVORITES);
        favorites
            .into_iter()
            .map(Tab::Collection)
            .chain(std::iter::once(Tab::History))
            .chain(others.into_iter().map(Tab::Collection))
            .collect()
    }

    pub(super) fn show_tab(&mut self, tab: Tab, cx: &mut Context<Self>) {
        let from = self.clips.read(cx).tab();
        if tab == from {
            return;
        }
        self.clips.update(cx, |clips, cx| clips.set_tab(tab, cx));
        play(Sound::Tick);
        self.selected = 0;
        self.rig.scroll.jump(0.);
        self.slide_list(from, cx);
    }

    fn slide_list(&mut self, from: Tab, cx: &App) {
        let tabs = self.tabs(cx);
        let to = self.clips.read(cx).tab();
        let at = |tab| tabs.iter().position(|t| *t == tab).unwrap_or(tabs.len());
        let side = if at(to) > at(from) { 1. } else { -1. };
        self.rig.held_header = None;
        self.rig.tab_slide.jump(side * TAB_SLIDE);
        self.rig.tab_slide.to(0.);
        self.rig.tab_fade.jump(0.);
        self.rig.tab_fade.to(1.);
    }

    fn cycle_tab(&mut self, backwards: bool, cx: &mut Context<Self>) {
        let tabs = self.tabs(cx);
        let shown = self.clips.read(cx).tab();
        let at = tabs.iter().position(|tab| *tab == shown).unwrap_or(0);
        let next = if backwards {
            (at + tabs.len() - 1) % tabs.len()
        } else {
            (at + 1) % tabs.len()
        };
        self.show_tab(tabs[next], cx);
    }

    pub(super) fn start_naming(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.name(None, window, cx);
    }

    fn start_renaming(
        &mut self,
        collection: CollectionId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.name(Some(collection), window, cx);
    }

    fn name(
        &mut self,
        renaming: Option<CollectionId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = cx.new(|cx| TextInput::new("Name…", cx));
        if let Some(collection) = renaming
            && let Some(current) = self
                .clips
                .read(cx)
                .collections()
                .iter()
                .find(|c| c.id == collection)
                .map(|c| c.name.clone())
        {
            input.update(cx, |input, cx| input.set_text(&current, cx));
        }
        if renaming.is_none() {
            self.rig.new_field.to(1.);
            let end = f32::from(self.tabs_scroll.max_offset().x) + panel::NAMING_GROWTH;
            self.rig.tabs_offset.to(end);
        }
        let focus = input.focus_handle(cx);
        window.focus(&focus, cx);
        let blur = cx.on_blur(&focus, window, |this, window, cx| {
            this.finish_naming(true, window, cx)
        });
        self.naming = Some(Naming {
            input,
            renaming,
            _blur: blur,
        });
    }

    fn finish_naming(&mut self, keep: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(naming) = self.naming.take() else {
            return;
        };
        self.rig.new_field.to(0.);
        if keep {
            let name = naming.input.read(cx).text().to_owned();
            match naming.renaming {
                Some(collection) => {
                    let renamed = self.clips.update(cx, |clips, cx| {
                        clips.rename_collection(collection, &name, cx)
                    });
                    if !renamed && !name.trim().is_empty() {
                        play(Sound::No);
                    }
                }
                None => {
                    let from = self.clips.read(cx).tab();
                    let before = self.clips.read(cx).collections().len();
                    self.clips
                        .update(cx, |clips, cx| clips.create_collection(&name, cx));
                    let shown = self.clips.read(cx).tab();
                    if shown != from {
                        let made = self.clips.read(cx).collections().len() > before;
                        play(if made { Sound::Hatch } else { Sound::Tick });
                        if let (true, Tab::Collection(id)) = (made, shown) {
                            self.rig.hatching.show(id.number());
                        }
                        self.selected = 0;
                        self.rig.scroll.jump(0.);
                        self.slide_list(from, cx);
                    }
                }
            }
        }
        window.focus(&self.search.focus_handle(cx), cx);
    }

    fn delete_collection(&mut self, collection: CollectionId, cx: &mut Context<Self>) {
        let from = self.clips.read(cx).tab();
        let closed = self
            .clips
            .read(cx)
            .collections()
            .iter()
            .filter(|c| c.id != CollectionId::FAVORITES)
            .enumerate()
            .find(|(_, c)| c.id == collection)
            .map(|(index, c)| (index, SharedString::from(c.name.clone())));
        if let Some((index, name)) = closed
            && let Some(tab) = self.tab_index(collection, cx)
            && let Some(bounds) = self.tabs_scroll.bounds_for_item(tab)
        {
            self.rig.closing.show(ClosedTab {
                name,
                index,
                width: f32::from(bounds.size.width),
                active: from == Tab::Collection(collection),
            });
        }
        self.clips
            .update(cx, |clips, cx| clips.delete_collection(collection, cx));
        self.crumple();
        if self.clips.read(cx).tab() != from {
            self.selected = 0;
            self.rig.scroll.jump(0.);
            self.slide_list(from, cx);
        }
    }

    fn remove_clip(&mut self, id: ClipId, cx: &mut Context<Self>) {
        let Some(at) = self.rows_shown.iter().position(|shown| *shown == id) else {
            return;
        };
        let clip = self.clips.read(cx).shown()[at].clone();
        let before = self.layout(cx);
        let column_pitch = self.column_pitch();
        self.clips.update(cx, |clips, cx| clips.remove(id, cx));
        self.crumple();
        self.rig.leaving.show(clip, before.spot(at, column_pitch));
        let rows = self.clips.read(cx).shown().len();
        if at < self.selected {
            self.selected -= 1;
        }
        self.selected = self.selected.min(rows.saturating_sub(1));
        self.rig
            .scroll
            .to(self.rig.scroll.target().clamp(0., self.max_scroll(cx)));
        if self.view == ClipsView::Grid {
            let layout = self.layout(cx);
            self.fit_sort_springs(layout.rows.len());
            for i in at..layout.rows.len().min(before.rows.len() - 1) {
                self.glide(i, before.spot(i + 1, column_pitch), &layout);
            }
        } else if at < ANIMATED_ROWS - 1 {
            // Further down, the rows share one reveal: moving it would move rows above too.
            for row in &mut self.rig.rows[at..] {
                row.offset.jump(row.offset.value() + ROW_PITCH);
            }
            self.rig.held_header = Some(at);
            self.timeline.cue(GAP_CLOSES_AT, move |rig| {
                for row in &mut rig.rows[at..] {
                    row.show();
                }
            });
        }
    }

    pub(super) fn sort_over(&mut self, clip: ClipId, [x, y]: [f32; 2], over: bool, cx: &App) {
        self.dragged = Some(clip);
        let clips = self.clips.read(cx);
        let sortable = matches!(clips.tab(), Tab::Collection(_)) && !clips.filtered();
        let from = self.rows_shown.iter().position(|shown| *shown == clip);
        self.sorting = match from {
            Some(from) if sortable && over => {
                let last = self.rows_shown.len().saturating_sub(1);
                let layout = self.layout(cx);
                let line = ((y + self.rig.scroll.value()) / layout.pitch()).max(0.) as usize;
                let column =
                    ((x / self.column_pitch()).max(0.) as usize).min(layout.per_line() - 1);
                let at = line * layout.per_line() + column;
                Some(Sorting {
                    clip,
                    from,
                    to: at.min(last),
                })
            }
            _ => None,
        };
    }

    pub(super) fn drop_sorted(&mut self, cx: &mut Context<Self>) {
        let Some(sorting) = self.sorting.take() else {
            return;
        };
        if sorting.to == sorting.from {
            return;
        }
        self.clips.update(cx, |clips, cx| {
            clips.move_in_collection(sorting.clip, sorting.to, cx)
        });
        // Reordered, each row already is where it had moved to.
        for spring in self.rig.sort.iter_mut().flatten() {
            spring.jump(0.);
        }
        self.selected = sorting.to;
        play(Sound::Sort);
    }

    pub(super) fn open_menu(&mut self, target: Target, mut position: Point<Pixels>, cx: &App) {
        if let Target::Clip(id) = target
            && let Some(row) = self.rows_shown.iter().position(|shown| *shown == id)
        {
            self.selected = row;
        }
        if let Target::Collection(id) = target
            && let Some(tab) = self.tab_index(id, cx)
            && let Some(bounds) = self.tabs_scroll.bounds_for_item(tab)
        {
            let scrolled = bounds.bottom_left() + self.tabs_scroll.offset();
            position = scrolled + point(px(0.), px(MENU_BELOW_TAB));
        }
        let origin = self.pose().shape().bounds.origin;
        self.menu = Some(Menu {
            target,
            at: [
                f32::from(position.x - origin.x) - panel::BORDER,
                f32::from(position.y - origin.y) - panel::BORDER,
            ],
            confirming: false,
            items: Vec::new(),
            opened_at: Instant::now(),
            closed_at: None,
        });
    }

    pub(super) fn toggle_kinds_menu(&mut self) {
        // A press outside the menu closed it already, on its way down.
        let open = self.menu.as_ref().map(|menu| menu.target) == Some(Target::Kinds)
            || self.menu_leaving.as_ref().is_some_and(|menu| {
                menu.target == Target::Kinds
                    && menu.closed_at.is_some_and(|at| at.elapsed() < menu::CLOSE)
            });
        self.close_menu();
        if open {
            return;
        }
        self.menu = Some(Menu {
            target: Target::Kinds,
            at: panel::kinds_menu_at(self.rig.geometry.panel),
            confirming: false,
            items: Vec::new(),
            opened_at: Instant::now(),
            closed_at: None,
        });
    }

    fn tab_index(&self, id: CollectionId, cx: &App) -> Option<usize> {
        if id == CollectionId::FAVORITES {
            return Some(0);
        }
        let before = self.has_favorites(cx) as usize + 1;
        let closing = self.rig.closing.tab.as_ref().map(|closed| closed.index);
        self.clips
            .read(cx)
            .collections()
            .iter()
            .filter(|collection| collection.id != CollectionId::FAVORITES)
            .position(|collection| collection.id == id)
            .map(|at| before + at + closing.is_some_and(|closing| closing <= at) as usize)
    }

    fn has_favorites(&self, cx: &App) -> bool {
        self.clips
            .read(cx)
            .collections()
            .iter()
            .any(|collection| collection.id == CollectionId::FAVORITES)
    }

    pub(super) fn close_menu(&mut self) {
        if let Some(mut menu) = self.menu.take() {
            menu.closed_at = Some(Instant::now());
            self.menu_leaving = Some(menu);
        }
    }

    fn menu_items(&self, menu: &Menu, cx: &App) -> Vec<Item> {
        let clips = self.clips.read(cx);
        match menu.target {
            Target::Clip(id) => {
                let Some(clip) = clips.shown().iter().find(|clip| clip.id == id) else {
                    return Vec::new();
                };
                let stacked = self.rig.pile.has(id);
                let stack = if stacked {
                    "Remove from order"
                } else {
                    "Add to paste order"
                };
                let mut items = vec![
                    Item::new(IconName::ArrowDownToSquare, "Paste", Action::Paste(id))
                        .key(Key::PASTE),
                    Item::new(IconName::Copy, "Copy", Action::Copy(id)).key(Key::COPY),
                    Item::new(IconName::CircleInfo, "Details", Action::Details(id))
                        .key(Key::DETAILS),
                    Item::new(IconName::ListOl, stack, Action::Stack(id, !stacked)).key(Key::STACK),
                ];
                let tab = clips.tab();
                if tab != Tab::Collection(CollectionId::FAVORITES) {
                    let (icon, label) = if clip.favorite {
                        (IconName::StarFill, "Remove from Favorites")
                    } else {
                        (IconName::Star, "Add to Favorites")
                    };
                    let action = Action::Favorite(id, !clip.favorite);
                    items.push(Item::new(icon, label, action).key(Key::FAVORITE));
                }
                let from = match tab {
                    Tab::History => "History",
                    Tab::Collection(shown) => clips
                        .collections()
                        .iter()
                        .find(|collection| collection.id == shown)
                        .map_or("this collection", |collection| collection.name.as_str()),
                };
                let remove = Item::danger(
                    IconName::TrashBin,
                    format!("Remove from {from}"),
                    Action::Remove(id),
                );
                items.push(remove.key(Key::REMOVE));
                items
            }
            Target::Kinds => filter::KINDS
                .into_iter()
                .map(|kind| {
                    let label = filter::kind_label(kind);
                    if clips.kind() == Some(kind) {
                        Item::new(IconName::Check, label, Action::Kind(None))
                    } else {
                        Item::new(filter::kind_icon(kind), label, Action::Kind(Some(kind)))
                    }
                })
                .collect(),
            Target::Collection(id) => vec![
                Item::new(IconName::Pencil, "Rename", Action::Rename(id)),
                Item::danger(
                    IconName::TrashBin,
                    if menu.confirming {
                        "Click again to delete"
                    } else {
                        "Delete collection"
                    },
                    Action::Delete(id),
                ),
            ],
        }
    }

    pub(super) fn run(&mut self, action: Action, window: &mut Window, cx: &mut Context<Self>) {
        if let (Action::Delete(_), Some(menu)) = (action, &mut self.menu)
            && !menu.confirming
        {
            menu.confirming = true;
            return;
        }
        self.close_menu();
        match action {
            Action::Paste(id) => self.paste_clip(id, cx),
            Action::Copy(id) => self.copy_clip(id, cx),
            Action::Details(id) => self.open_details(id, cx),
            Action::Stack(id, on) => self.stack(id, on, cx),
            Action::Favorite(id, favorite) => self.set_favorite(id, favorite, cx),
            Action::Remove(id) => self.remove_clip(id, cx),
            Action::Rename(collection) => self.start_renaming(collection, window, cx),
            Action::Delete(collection) => self.delete_collection(collection, cx),
            Action::Kind(kind) => self.filter_by_kind(kind, cx),
        }
    }

    fn open_details(&mut self, id: ClipId, cx: &mut Context<Self>) {
        let clips = self.clips.read(cx);
        let Some(i) = clips.shown().iter().position(|clip| clip.id == id) else {
            return;
        };
        let clip = clips.shown()[i].clone();
        let excerpt = self.excerpts.of(clips.query(), &clip);
        let from = panel::spot(&self.rig, &self.layout(cx), i, self.column_pitch());
        let png = (clip.kind == Kind::Image)
            .then(|| clips.image(id))
            .flatten();
        let previewed = clip.kind == Kind::Link && Kind::has_preview(&clip.content);
        let page = previewed
            .then(|| {
                self.clips
                    .update(cx, |clips, cx| clips.saved_link_page(&clip.content, cx))
            })
            .flatten();
        if previewed && page.is_none() {
            let found = self
                .clips
                .update(cx, |clips, cx| clips.find_link_page(&clip.content, cx));
            cx.spawn(async move |this, cx| {
                let page = found.await;
                let _ = this.update(cx, |this, _| {
                    if let Some(details) = &mut this.details
                        && details.clip.id == id
                    {
                        details.set_link_page(page);
                    }
                });
            })
            .detach();
        }
        let mut details = Details::new(clip, png, page, from, excerpt);
        let clips = self.clips.read(cx);
        details.take_file_texts(clips);
        details.take_rich_text(clips);
        let found_row = details.found_row(clips.query());
        let mut files: Vec<_> = details.files.iter().map(|file| file.path.clone()).collect();
        if let Some(row) = found_row {
            files[..=row].rotate_right(1);
        }
        self.clips
            .update(cx, |clips, cx| clips.read_files(files, cx));
        let found = details.found_text().is_some();
        self.rig.read_text.jump(if found { 1. } else { 0. });
        let mut scrolled = [0., 0.];
        if let Some(row) = found_row {
            details.open_row(row, cx);
            let view = details::scroll(Some(&details), self.rig.geometry.panel[1], cx).view;
            scrolled = details.scrolled_to_row(row, view, scrolled, cx);
        }
        self.rig.text_scroll.jump(scrolled[0]);
        self.rig.details_scroll.jump(scrolled[1]);
        let alone = details.files.len() == 1;
        if self
            .details
            .replace(details)
            .is_some_and(|other| other.clip.id != id)
        {
            self.rig.page.fold();
        }
        if let Some(i) = if alone { Some(0) } else { found_row } {
            self.read_file_image(i, cx);
        }
        self.rig.hover.clear();
        self.rig.page.open();
        self.turn_page(self.look_at_row(from), Sound::Expand);
    }

    fn read_file_image(&mut self, i: usize, cx: &mut Context<Self>) {
        let Some(details) = &self.details else {
            return;
        };
        let Some(path) = details.unread_image(i) else {
            return;
        };
        let id = details.clip.id;
        let read = self.clips.read(cx).large_image(path.to_owned(), cx);
        cx.spawn(async move |this, cx| {
            let Some(image) = read.await else {
                return;
            };
            let _ = this.update(cx, |this, _| {
                if let Some(details) = &mut this.details
                    && details.clip.id == id
                {
                    details.set_file_image(i, image);
                }
            });
        })
        .detach();
    }

    pub(super) fn toggle_file(&mut self, i: usize, cx: &mut Context<Self>) {
        let view = self.scroll_geometry(Scrolled::Details, cx).view;
        let scrolled = [&self.rig.text_scroll, &self.rig.details_scroll].map(ui::Spring::target);
        let Some(details) = &mut self.details else {
            return;
        };
        if details.toggle_row(i, cx) {
            let [list, page] = details.scrolled_to_row(i, view, scrolled, cx);
            self.rig.text_scroll.to(list);
            self.rig.details_scroll.to(page);
            self.read_file_image(i, cx);
        }
    }

    pub(super) fn toggle_read_text(&mut self) {
        let unfolded = &mut self.rig.read_text;
        if unfolded.target() > 0. {
            unfolded.to_with(0., motion::QUICK);
        } else {
            unfolded.to_with(1., motion::SLIDE);
        }
    }

    fn follow_folding(&mut self, cx: &App) {
        let details = self.details.as_ref();
        let Some(left) = details.and_then(|details| details.left_to_unfold(&self.rig.read_text))
        else {
            return;
        };
        let now = self.scroll_geometry(Scrolled::Details, cx);
        let unfolded = panel::Scroll {
            content: now.content + left,
            ..now
        };
        let scrolled = &mut self.rig.details_scroll;
        scrolled.to(scrolled.target().min(unfolded.max()));
        scrolled.limit(now.max());
    }

    pub(super) fn close_details(&mut self) {
        if let Some(details) = &mut self.details
            && !details.closing
        {
            details.closing = true;
            let from = details.from;
            self.rig.page.close();
            self.turn_page(self.look_at_row(from), Sound::Collapse);
        }
    }

    pub(super) fn run_extra(&mut self, id: ClipId, extra: Extra, cx: &mut Context<Self>) {
        enum Shell {
            Open(OsString),
            Show(Vec<PathBuf>),
        }
        let shown = self
            .clips
            .read(cx)
            .shown()
            .iter()
            .find(|clip| clip.id == id);
        let Some(clip) = self
            .details
            .as_ref()
            .map(|details| &details.clip)
            .filter(|clip| clip.id == id)
            .or(shown)
            .cloned()
        else {
            return;
        };
        if extra == Extra::CopyText {
            let text = self.details.as_ref().and_then(Details::read_text);
            if let Some(text) = text.map(str::to_owned) {
                self.copy_image_text(id, text, cx);
            }
            return;
        }
        let picked = self.details.as_ref().and_then(Details::picked_file);
        let shell = match (extra, clip.kind) {
            (Extra::Open, Kind::Link) => Some(Shell::Open(Kind::address(&clip.content).into())),
            (Extra::Open, Kind::Image) => self
                .clips
                .read(cx)
                .image_file(&clip)
                .map(|path| Shell::Open(path.into())),
            (Extra::Open, Kind::Files) => picked.map(|path| Shell::Open(path.into())),
            (Extra::ShowInFolder, _) => Some(Shell::Show(match picked {
                Some(path) => vec![path.to_owned()],
                None => Kind::paths(&clip.content).map(PathBuf::from).collect(),
            })),
            (Extra::OpenPage, _) => clip.source_page.map(|page| Shell::Open(page.into())),
            _ => None,
        };
        let Some(shell) = shell else {
            return;
        };
        cx.spawn(async move |this, cx| {
            // Out of any update: the shell may handle the app's messages while it opens.
            let done = match &shell {
                Shell::Open(target) => platform::open(target),
                Shell::Show(paths) => {
                    platform::reveal(&paths.iter().map(PathBuf::as_path).collect::<Vec<_>>())
                }
            };
            if done {
                let _ = this.update(cx, |this, cx| {
                    this.close_then(Self::marvel);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn details_open(&self) -> bool {
        self.details
            .as_ref()
            .is_some_and(|details| !details.closing)
    }

    fn look_at_row(&self, spot: [f32; 2]) -> [f32; 2] {
        let geometry = &self.rig.geometry;
        let [width, height] = geometry.panel;
        let [[left_x, left_y], [right_x, right_y]] = geometry.panel_eyes;
        let [x, y, row_width, row_height] = panel::origin(self.view, spot, geometry.panel).bounds;
        let dx = x + row_width / 2. - (width + (left_x + right_x) / 2.);
        let dy = y + row_height / 2. - (height + (left_y + right_y) / 2.);
        let distance = dx.hypot(dy).max(1.);
        [dx / distance * PAGE_LOOK, dy / distance * PAGE_LOOK]
    }

    fn turn_page(&mut self, look: [f32; 2], sound: Sound) {
        self.wake();
        play(sound);
        self.timeline.interrupt();
        self.rig.look_override = Some(look);
        for eye in &mut self.rig.eyes {
            eye.scale_y.kick(PAGE_EYE_KICK);
        }
        self.timeline
            .cue(PAGE_GLANCE_MS, |rig| rig.look_override = None);
        self.blink(0, PAGE_BLINK_MS);
        self.blink(1, PAGE_BLINK_MS + PAGE_BLINK_STAGGER_MS);
    }

    pub(super) fn drop_clip(
        &mut self,
        collection: CollectionId,
        clip: ClipId,
        cx: &mut Context<Self>,
    ) {
        let added = self.clips.update(cx, |clips, cx| {
            clips.add_to_collection(collection, clip, cx)
        });
        if added {
            self.added_to(collection);
        }
    }

    fn added_to(&mut self, collection: CollectionId) {
        self.rig.plus_one.show(collection.number());
        self.rig.swell.show(collection.number());
        play(Sound::Collect);
        if collection == CollectionId::FAVORITES {
            self.favorite();
        } else {
            self.wake();
            self.rig.eye_scale.kick(DROP_EYE_KICK);
        }
    }

    fn toggle_favorite(&mut self, cx: &mut Context<Self>) {
        let Some(clip) = self.clips.read(cx).shown().get(self.selected) else {
            return;
        };
        let (id, favorite) = (clip.id, !clip.favorite);
        self.set_favorite(id, favorite, cx);
    }

    fn set_favorite(&mut self, id: ClipId, favorite: bool, cx: &mut Context<Self>) {
        self.clips
            .update(cx, |clips, cx| clips.set_favorite(id, favorite, cx));
        let rows = self.clips.read(cx).shown().len();
        self.selected = self.selected.min(rows.saturating_sub(1));
        if favorite {
            self.rig.plus_one.show(CollectionId::FAVORITES.number());
            self.favorite();
        }
    }

    fn max_scroll(&self, cx: &App) -> f32 {
        self.scroll_geometry(Scrolled::List, cx).max()
    }

    fn scroll_tabs_by(&mut self, delta: f32) {
        self.close_menu();
        let max = f32::from(self.tabs_scroll.max_offset().x);
        let target = self.rig.tabs_offset.target().min(max) + delta;
        self.rig.tabs_offset.to(target.clamp(0., max));
    }

    fn scroll_geometry(&self, scrolled: Scrolled, cx: &App) -> panel::Scroll {
        let panel_height = self.rig.geometry.panel[1];
        match scrolled {
            Scrolled::List => panel::list_scroll(panel_height, self.layout(cx).height()),
            Scrolled::Details => details::scroll(self.details.as_ref(), panel_height, cx),
            Scrolled::Text => {
                let scrolled = self.rig.details_scroll.value();
                details::text_scroll(self.details.as_ref(), scrolled, cx)
            }
        }
    }

    fn scroll_spring(&mut self, scrolled: Scrolled) -> &mut ui::Spring {
        match scrolled {
            Scrolled::List => &mut self.rig.scroll,
            Scrolled::Details => &mut self.rig.details_scroll,
            Scrolled::Text => &mut self.rig.text_scroll,
        }
    }

    pub(super) fn scroll_text(&mut self, delta: f32, cx: &mut Context<Self>) {
        let max = self.scroll_geometry(Scrolled::Text, cx).max();
        let target = self.rig.text_scroll.target();
        let next = (target + delta).clamp(0., max);
        if next != target {
            self.rig.text_scroll.to(next);
            cx.stop_propagation();
        }
    }

    pub(super) fn scroll_by(&mut self, scrolled: Scrolled, delta: f32, cx: &App) {
        self.close_menu();
        let max = self.scroll_geometry(scrolled, cx).max();
        let spring = self.scroll_spring(scrolled);
        let target = spring.target() + delta;
        spring.to(target.clamp(0., max));
    }

    pub(super) fn grab_scrollbar(&mut self, scrolled: Scrolled, y: f32, cx: &App) {
        let scroll = self.scroll_geometry(scrolled, cx);
        let view_top = f32::from(self.pose().shape().bounds.origin.y) + panel::BORDER + scroll.top;
        let Some((top, length)) = scroll.thumb(self.scroll_spring(scrolled).target()) else {
            return;
        };
        let at = y - view_top;
        if !(top..top + length).contains(&at) {
            self.scroll_by(
                scrolled,
                (at - (top + length / 2.)) * scroll.per_thumb_pixel(),
                cx,
            );
        }
        // The drag follows the polled cursor, so it starts from there too.
        let from_y = self.cursor.map_or(y, |cursor| f32::from(cursor.y));
        self.scroll_drag = Some((scrolled, from_y, self.scroll_spring(scrolled).target()));
    }

    fn drag_scrollbar(&mut self, cx: &App) {
        let Some((scrolled, from_y, from_scroll)) = self.scroll_drag else {
            return;
        };
        match self.cursor {
            Some(cursor) if platform::primary_button_down() => {
                let scroll = self.scroll_geometry(scrolled, cx);
                let target =
                    from_scroll + (f32::from(cursor.y) - from_y) * scroll.per_thumb_pixel();
                self.scroll_spring(scrolled)
                    .jump(target.clamp(0., scroll.max()));
            }
            _ => self.scroll_drag = None,
        }
    }

    fn read_scrolled(&mut self, cx: &mut Context<Self>) {
        if self.mode == Mode::Open {
            let height = panel::list_height(self.rig.geometry.panel[1]);
            let lines = Layout {
                view: self.view,
                ..Layout::default()
            };
            let rows = ((self.rig.scroll.target() + height) / lines.pitch()) as usize
                * lines.per_line()
                + READ_AHEAD;
            self.clips
                .update(cx, |clips, cx| clips.read_up_to(rows, cx));
        } else if self.browsing.is_none() && self.rig.header.opacity.value() < CONTENT_GONE {
            self.clips.update(cx, |clips, _| clips.read_less());
        }
    }

    fn focus_search(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.search.focus_handle(cx), cx);
    }

    fn focus_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.rows_shown.is_empty() {
            window.focus(&self.list_focus, cx);
            self.scroll_to_selected(cx);
        }
    }

    fn scroll_to_selected(&mut self, cx: &App) {
        let layout = self.layout(cx);
        let Some(&top) = layout.rows.get(self.selected) else {
            return;
        };
        let height = panel::list_height(self.rig.geometry.panel[1]);
        let target = self
            .rig
            .scroll
            .target()
            .min(layout.reach(self.selected))
            .max(top + layout.item_height() - height);
        self.rig.scroll.to(target.clamp(0., self.max_scroll(cx)));
    }

    fn react(&mut self) {
        self.wake();
        if self.mode != Mode::Open {
            self.timeline.interrupt();
        }
        self.stop_browsing();
        self.petting = Petting::default();
        self.neutral();
        self.rig.tint.fade(motion::QUICK);
    }

    fn copied(&mut self, mimic: Mimic, weight: f32) {
        self.react();
        let pitch = lerp(1., HEAVY_PITCH, weight);
        if self.mode == Mode::Open {
            for (eye, shape) in self.rig.eyes.iter_mut().zip(mimic.eyes()) {
                eye.set_shape(shape, motion::MORPH);
            }
            mimic.paint(&mut self.rig.tint, SMILE_IN_PANEL_FOR);
            self.rig.eye_scale.kick(5.);
            play_with(Sound::Copy, pitch, 1.);
            if mimic == Mimic::Image {
                Self::shutter(&mut self.timeline, SHUTTER_AFTER);
            }
            if mimic == Mimic::Link {
                link::link(&mut self.timeline, 0., SMILE_IN_PANEL_FOR);
            }
            self.timeline.cue(SMILE_IN_PANEL_FOR, |rig| {
                for eye in &mut rig.eyes {
                    eye.set_shape(EyeShape::Circle, motion::MORPH);
                }
            });
            return;
        }
        Self::swallow(&mut self.rig, &mut self.timeline, mimic, weight);
    }

    fn swallow(rig: &mut Rig, timeline: &mut Timeline, mimic: Mimic, weight: f32) {
        let pitch = lerp(1., HEAVY_PITCH, weight);
        let geometry = rig.geometry;
        let floor = geometry.eyes[0][1];
        let middle = (geometry.eyes[0][0] + geometry.eyes[1][0]) / 2.;
        let radius = geometry.eye_radius;
        let drop_scale = lerp(DROP_SCALE, HEAVY_DROP_SCALE, weight);
        let splat = lerp(1., HEAVY_SPLAT, weight);
        let strain = [0, 1].map(|axis| lerp(DROP_STRETCH[axis], HEAVY_STRAIN[axis], weight));
        let fall_at = DROP_FALL_AT + HEAVY_HOLD * weight;
        let smile_for = if mimic.smiles() { SMILE_FOR } else { MIMIC_FOR };
        rig.bubble.hide();
        rig.look_override = Some([0., 0.]);
        for (eye, side) in rig.eyes.iter_mut().zip([-1., 1.]) {
            eye.go_to([middle + side * DROP_GAP, floor - DROP_RISE], motion::EYES);
            eye.scale_x.to_with(0.9, motion::JELLY);
            eye.scale_y.to_with(1.12, motion::JELLY);
        }
        rig.eye_scale.to_with(1.12, motion::POP);
        rig.body.scale_x.to_with(DROP_STRETCH[0], motion::JELLY);
        rig.body.scale_y.to_with(DROP_STRETCH[1], motion::JELLY);
        timeline.cue(DROP_GATHER_AT, move |rig| {
            for eye in &mut rig.eyes {
                eye.scale_x.to_with(1.12, motion::GULP);
                eye.scale_y.to_with(0.88, motion::GULP);
            }
            rig.eye_scale.to_with(drop_scale, motion::GULP);
            rig.body.scale_x.to_with(strain[0], motion::JELLY);
            rig.body.scale_y.to_with(strain[1], motion::JELLY);
        });
        if weight >= TREMBLES_FROM {
            for (at, kick) in HEAVY_TREMBLES {
                if DROP_GATHER_AT + at < fall_at {
                    timeline.cue(DROP_GATHER_AT + at, move |rig| {
                        rig.body.x.to_with(0., motion::SHAKE);
                        rig.body.x.kick(kick * weight);
                    });
                }
            }
        }
        timeline.cue(fall_at, move |rig| {
            rig.body.x.to_with(0., motion::BODY);
            let [tail, head] = &mut rig.eyes;
            tail.x.to_with(middle, motion::GULP);
            tail.y.to_with(floor + DROP_FALL_PAST, motion::DRIP);
            tail.radius.to_with(radius * DROP_TAIL, motion::EYES);
            tail.scale_x.to_with(1., motion::EYES);
            tail.scale_y.to_with(1., motion::EYES);
            head.x.to_with(middle, motion::GULP);
            head.y.to_with(floor + DROP_FALL_PAST, motion::FALL);
            head.scale_x.to_with(0.85, motion::EYES);
            head.scale_y.to_with(1.22, motion::EYES);
            rig.eye_scale.to_with(1., motion::EYES);
            rig.body.scale_y.to_with(1., motion::JELLY);
            rig.body.scale_x.to_with(1., motion::JELLY);
        });
        timeline.when(
            fall_at + DROP_FALL_TIMEOUT,
            move |rig| {
                let y = &rig.eyes[1].y;
                y.target() > floor && y.value() >= floor
            },
            move |rig, timeline| {
                play_with(Sound::Copy, pitch, 1.);
                rig.body.scale_x.kick(SPLAT_SQUASH[0] * splat);
                rig.body.scale_y.kick(SPLAT_SQUASH[1] * splat);
                let [tail, head] = &mut rig.eyes;
                head.y.jump(head.y.value());
                for (eye, side) in [(tail, -1.), (head, 1.)] {
                    eye.go_to(
                        [middle + side * SPLAT_SPREAD, floor + SPLAT_SINK],
                        motion::SPLAT,
                    );
                    eye.radius.to_with(radius, motion::SPLAT);
                    eye.scale_x.to_with(1.3, motion::SPLAT);
                    eye.scale_y.to_with(0.62, motion::SPLAT);
                }
                timeline.cue(BURST_AFTER, move |rig| {
                    rig.body.scale_y.to_with(1., motion::JELLY);
                    rig.body.scale_y.kick(1.2);
                    rig.body.scale_x.to_with(1., motion::JELLY);
                    rig.body.scale_x.kick(-0.8);
                    let eyes = rig.eyes.iter_mut().zip(geometry.eyes);
                    for ((eye, home), shape) in eyes.zip(mimic.eyes()) {
                        eye.go_to(home, motion::POP);
                        eye.scale_x.to_with(1., motion::JELLY);
                        eye.scale_y.to_with(1., motion::JELLY);
                        eye.scale_y.kick(3.);
                        eye.set_shape(shape, motion::POP);
                    }
                    mimic.paint(&mut rig.tint, smile_for);
                    rig.look_override = None;
                    rig.bubble.show("Copied", COPIED_BUBBLE);
                });
                if mimic == Mimic::Image {
                    Self::shutter(timeline, BURST_AFTER + SHUTTER_AFTER);
                }
                if mimic == Mimic::Link {
                    link::link(timeline, BURST_AFTER, BURST_AFTER + smile_for);
                }
                timeline.cue(BURST_AFTER + smile_for, |rig| {
                    for eye in &mut rig.eyes {
                        eye.set_shape(EyeShape::Circle, motion::MORPH);
                    }
                });
            },
        );
    }

    fn shutter(timeline: &mut Timeline, at: f32) {
        timeline.cue(at, |rig| {
            play(Sound::Shutter);
            rig.tint.flash(Paint::Inverted);
            for eye in &mut rig.eyes {
                eye.blink.to_with(BLINK_SHUT, motion::SPLAT);
            }
        });
        timeline.cue(at + SHUTTER_HOLD, |rig| {
            for eye in &mut rig.eyes {
                eye.blink.to_with(1., motion::POP);
            }
        });
    }

    fn crumple(&mut self) {
        self.react();
        play(Sound::Delete);
        let rig = &mut self.rig;
        for (eye, tilt) in rig.eyes.iter_mut().zip([-CRUMPLE_TILT, CRUMPLE_TILT]) {
            eye.scale_x.to_with(CRUMPLE_SQUASH[0], motion::GULP);
            eye.scale_y.to_with(CRUMPLE_SQUASH[1], motion::GULP);
            eye.rotation.to_with(tilt, motion::GULP);
        }
        self.timeline.cue(CRUMPLE_DROP_AT, |rig| {
            for eye in &mut rig.eyes {
                eye.scale_x.to_with(1., motion::JELLY);
                eye.scale_y.to_with(1., motion::JELLY);
                eye.scale_y.kick(2.5);
                eye.rotation.to_with(0., motion::JELLY);
            }
            rig.look_override = Some([0., 1.]);
        });
        self.timeline.cue(CRUMPLE_LANDS_AT, |rig| {
            for eye in &mut rig.eyes {
                eye.scale_x.kick(CRUMPLE_LANDS_KICK[0]);
                eye.scale_y.kick(CRUMPLE_LANDS_KICK[1]);
                eye.y.kick(CRUMPLE_HOP);
            }
        });
        self.timeline
            .cue(CRUMPLE_ENDS_AT, |rig| rig.look_override = None);
    }

    fn refuse(&mut self, bubble: &'static str) {
        self.react();
        let open = self.mode == Mode::Open;
        Self::shake_head(
            &mut self.rig,
            &mut self.timeline,
            (!open).then_some(bubble),
            DUPLICATE_SHAKE[usize::from(open)],
        );
    }

    fn shake_head(
        rig: &mut Rig,
        timeline: &mut Timeline,
        bubble: Option<&'static str>,
        shake: f32,
    ) {
        for eye in &mut rig.eyes {
            eye.set_shape(EyeShape::Sleepy, motion::MORPH);
        }
        rig.look_override = Some([0.9, 0.25]);
        if let Some(bubble) = bubble {
            rig.bubble.show(bubble, DUPLICATE_BUBBLE);
        }
        timeline.cue(DUPLICATE_SHAKE_AT, move |rig| {
            play(Sound::No);
            rig.body.x.to_with(0., motion::SHAKE);
            rig.body.x.kick(shake);
        });
        for (at, look) in DUPLICATE_LOOKS {
            timeline.cue(at, move |rig| rig.look_override = Some(look));
        }
        timeline.cue(DUPLICATE_ENDS_AT, |rig| {
            for eye in &mut rig.eyes {
                eye.set_shape(EyeShape::Circle, motion::MORPH);
            }
            rig.look_override = None;
            rig.body.x.to_with(0., motion::BODY);
        });
    }

    fn secret(&mut self) {
        self.react();
        let open = self.mode == Mode::Open;
        play(Sound::Hush);
        let rig = &mut self.rig;
        for eye in &mut rig.eyes {
            eye.set_shape(EyeShape::Closed, motion::GULP);
            eye.scale_x.to_with(1.08, motion::MORPH);
        }
        rig.look_override = Some([-1., 0.2]);
        if !open {
            rig.body.rotation.to_with(SECRET_TURN, motion::BODY);
            rig.body.x.to_with(-2., motion::BODY);
            rig.body.scale_y.kick(-2.);
            rig.bubble.show("Ignored · sensitive data", SECRET_BUBBLE);
        }
        self.timeline.cue(SECRET_PEEK_AT, |rig| {
            play(Sound::Peek);
            rig.body.rotation.to_with(0., motion::BODY);
            rig.body.x.to_with(0., motion::BODY);
            rig.eyes[1].set_shape(EyeShape::Circle, motion::MORPH);
            rig.look_override = Some([-0.4, 0.]);
        });
        self.timeline.cue(SECRET_OPEN_AT, |rig| {
            rig.eyes[0].set_shape(EyeShape::Circle, motion::MORPH);
            for eye in &mut rig.eyes {
                eye.scale_x.to_with(1., motion::MORPH);
            }
            rig.eye_scale.kick(3.);
            rig.look_override = None;
        });
    }

    fn hop(timeline: &mut Timeline, bubble: &'static str) {
        timeline.cue(PASTE_AFTER_LANDING, |rig| {
            rig.body.scale_y.to_with(0.9, motion::GULP);
            rig.body.scale_x.to_with(1.07, motion::GULP);
            for eye in &mut rig.eyes {
                eye.scale_y.to_with(0.75, motion::GULP);
            }
        });
        timeline.cue(PASTE_AFTER_LANDING + PASTE_HOP_AT, move |rig| {
            play(Sound::Paste);
            let body = &mut rig.body;
            body.scale_y.to_with(1., motion::JELLY);
            body.scale_y.kick(2.);
            body.scale_x.to_with(1., motion::JELLY);
            body.scale_x.kick(-1.5);
            body.y.to_with(0., motion::BODY);
            body.y.kick(-170.);
            body.rotation.to_with(0., motion::BODY);
            body.rotation.kick(-60.);
            for eye in &mut rig.eyes {
                eye.scale_y.to_with(1., motion::JELLY);
            }
            rig.eyes[0].set_shape(EyeShape::Arch, motion::MORPH);
            rig.look_override = Some([-0.8, -0.8]);
            rig.bubble.show(bubble, PASTED_BUBBLE);
        });
        timeline.cue(PASTE_AFTER_LANDING + PASTE_HOP_AT + PASTE_ENDS_AT, |rig| {
            rig.eyes[0].set_shape(EyeShape::Circle, motion::MORPH);
            rig.look_override = None;
        });
    }

    fn marvel(timeline: &mut Timeline) {
        timeline.cue(PASTE_AFTER_LANDING, |rig| {
            play(Sound::Marvel);
            let body = &mut rig.body;
            body.scale_y.to_with(1., motion::JELLY);
            body.scale_y.kick(OPENED_STRETCH_KICK);
            body.scale_x.to_with(1., motion::JELLY);
            body.scale_x.kick(-OPENED_STRETCH_KICK);
            body.y.to_with(0., motion::BODY);
            body.y.kick(OPENED_RISE_KICK);
            for eye in &mut rig.eyes {
                for scale in [&mut eye.scale_x, &mut eye.scale_y] {
                    scale.to_with(1., motion::JELLY);
                    scale.kick(OPENED_EYE_KICK);
                }
            }
            rig.look_override = Some(OPENED_LOOK);
            rig.bubble.show("Opened", PASTED_BUBBLE);
        });
        timeline.cue(PASTE_AFTER_LANDING + OPENED_SMILE_AT, |rig| {
            for eye in &mut rig.eyes {
                eye.set_shape(EyeShape::Arch, motion::MORPH);
            }
            rig.look_override = None;
        });
        timeline.cue(PASTE_AFTER_LANDING + OPENED_ENDS_AT, |rig| {
            for eye in &mut rig.eyes {
                eye.set_shape(EyeShape::Circle, motion::MORPH);
            }
        });
    }

    fn close_and_return(&mut self) {
        self.close();
        if let Some(previous) = self.previous {
            previous.activate();
        }
    }

    pub(super) fn paste_clip(&mut self, id: ClipId, cx: &mut Context<Self>) {
        if let Some(row) = self.rows_shown.iter().position(|shown| *shown == id) {
            self.paste(row, cx);
        }
    }

    fn paste(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(id) = self.rows_shown.get(index).copied() else {
            return;
        };
        let written = self.clips.update(cx, |clips, cx| {
            let written = clips.write_to_clipboard(id, cx);
            if written {
                clips.count_paste(id);
            }
            written
        });
        if !written {
            self.refuse_paste();
            return;
        }
        if self.mode == Mode::Open {
            self.close_then(|timeline| Self::hop(timeline, "Pasted"));
        } else {
            self.react();
            Self::hop(&mut self.timeline, "Pasted");
        }
        let Some(target) = self.previous else {
            return;
        };
        target.activate();
        cx.spawn(async move |_, cx| {
            cx.background_executor().timer(PASTE_DELAY).await;
            platform::send_paste();
        })
        .detach();
    }

    fn refuse_paste(&mut self) {
        if self.mode != Mode::Open {
            self.refuse(NOT_FOUND);
            return;
        }
        // Even if it is never to show: nothing else tells why nothing was pasted.
        self.fold();
        self.land(|timeline| {
            timeline.when(
                0.,
                |_| true,
                |rig, timeline| {
                    Self::shake_head(rig, timeline, Some(NOT_FOUND), DUPLICATE_SHAKE[0]);
                },
            );
        });
        if let Some(previous) = self.previous {
            previous.activate();
        }
    }

    fn press(&mut self, at: Point<Pixels>) {
        if self.mode != Mode::Idle {
            return;
        }
        self.wake();
        self.stop_petting();
        self.pressed = true;
        self.grab = Some(at);
        if self.flight.take().is_some() {
            self.catch();
            return;
        }
        play(Sound::Press);
        self.rig.wardrobe.christmas.cheer();
        let body = &mut self.rig.body;
        body.scale_x.to_with(1.07, motion::GULP);
        body.scale_y.to_with(0.9, motion::GULP);
        for eye in &mut self.rig.eyes {
            eye.scale_y.to_with(0.82, motion::GULP);
        }
    }

    fn release(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.pressed = false;
        self.grab = None;
        if self.dragging {
            self.let_go();
            return;
        }
        if self.hover {
            match self.browsing.take() {
                Some(browsing) => self.paste(browsing.row, cx),
                None => self.open(window, cx),
            }
            return;
        }
        let body = &mut self.rig.body;
        body.scale_x.to_with(1., motion::JELLY);
        body.scale_y.to_with(1., motion::JELLY);
        for eye in &mut self.rig.eyes {
            eye.scale_y.to_with(1., motion::JELLY);
        }
    }

    fn set_hover(&mut self, hover: bool) {
        if hover == self.hover || (hover && self.mode != Mode::Idle) {
            return;
        }
        self.hover = hover;
        if !self.timeline.busy()
            && self.mode == Mode::Idle
            && !self.asleep()
            && !self.carrying_files
            && !self.pressed
        {
            if hover {
                play(Sound::Hover);
            }
            let rig = &mut self.rig;
            rig.body
                .y
                .to_with(if hover { HOVER_LIFT } else { 0. }, motion::BODY);
            rig.eye_scale
                .to_with(if hover { HOVER_EYES } else { 1. }, motion::POP);
        }
    }

    fn free(&self) -> bool {
        self.mode == Mode::Idle
            && !self.away()
            && !self.timeline.busy()
            && !self.pressed
            && !self.dragging
            && !self.carrying_files
            && !self.petted()
            && self.flight.is_none()
            && self.browsing.is_none()
    }

    fn blink(&mut self, eye: usize, delay: f32) {
        self.timeline.blink(eye, delay);
    }

    fn track(&mut self, pose: &Pose, dt: f32, window: &mut Window, cx: &mut Context<Self>) {
        let now = self.timeline.now();
        self.note_app_in_front();
        let cursor = self.overlay.cursor(window.scale_factor());
        if cursor != self.cursor {
            self.cursor = cursor;
            self.cursor_moved_at = now;
        }
        self.mouse_at_rest
            .take_if(|at| platform::mouse_on_screen() != Some(*at));
        self.watch_full_screen(now);
        self.follow_update(window, cx);
        if self.away() {
            self.overlay.set_click_through(true);
            self.settle_away();
            if let Some(look) = self.rig.look_override {
                self.rig.look_toward(look, [0., 0.]);
            }
            return;
        }
        let hit = cursor.is_some_and(|cursor| pose.contains(cursor));
        let over = |at: &std::cell::Cell<Option<gpui::Bounds<Pixels>>>| {
            cursor.is_some_and(|cursor| at.get().is_some_and(|bounds| bounds.contains(&cursor)))
        };
        let on_cancel = over(&self.cancel_paste_order_at);
        self.over_offer = over(&self.offer_at);
        self.overlay
            .set_click_through(!hit && !on_cancel && !self.over_offer && !self.dragging);
        self.drag_out_if_left(hit, window, cx);
        self.hold_files(hit, window, cx);
        self.set_hover((hit || self.petted() || self.pressed) && self.flight.is_none());
        let scale = window.scale_factor();
        if self.pressed {
            self.drag(cursor, scale, dt);
        }
        self.fly(scale, dt);
        self.settle_room(scale);
        self.save_place(scale, cx);
        if self.pressed && !platform::primary_button_down() {
            self.release(window, cx);
        }
        self.drag_scrollbar(cx);
        self.read_scrolled(cx);
        if !cx.has_active_drag() {
            self.sorting = None;
        }
        self.arrange_tabs(dt, cx);
        self.fit_sort_springs(self.rows_shown.len());
        let layout = match self.sorting {
            Some(_) => self.layout(cx),
            None => Layout::default(),
        };
        let column_pitch = self.column_pitch();
        for (i, springs) in self.rig.sort.iter_mut().enumerate() {
            let shift = Sorting::shift(self.sorting, i, &layout, column_pitch);
            for (spring, shift) in springs.iter_mut().zip(shift) {
                spring.to(shift);
            }
        }
        let over = |scrolled| {
            self.mode == Mode::Open
                && cursor.is_some_and(|cursor| {
                    let scroll = self.scroll_geometry(scrolled, cx);
                    panel::over_scrollbar(pose.shape().bounds, cursor, scroll)
                })
        };
        let dragged =
            |scrolled| matches!(self.scroll_drag, Some((dragged, ..)) if dragged == scrolled);
        let (page, text) = if self.details_open() {
            (Scrolled::Details, over(Scrolled::Text))
        } else {
            (Scrolled::List, false)
        };
        if over(page)
            || dragged(Scrolled::List)
            || dragged(Scrolled::Details)
            || !self.rig.scroll.is_at_rest()
            || !self.rig.details_scroll.is_at_rest()
        {
            self.scrollbar_used_at = now;
        }
        if text || dragged(Scrolled::Text) || !self.rig.text_scroll.is_at_rest() {
            self.text_scrollbar_used_at = now;
        }
        for (spring, used_at) in [
            (&mut self.rig.scrollbar, self.scrollbar_used_at),
            (&mut self.rig.text_scrollbar, self.text_scrollbar_used_at),
        ] {
            spring.to(if now - used_at < SCROLLBAR_LINGER {
                1.
            } else {
                0.
            });
        }
        self.linger_browsing(now);
        self.pet(cursor, now);
        self.doze(now);
        self.dress(now);
        self.celebrate_when_free();
        self.leave_when_done(now);

        if let Some(double) = self.idle.blink(now)
            && !self.timeline.busy()
            && !self.pressed
            && !self.petted()
            && !self.asleep()
        {
            self.blink(0, 0.);
            self.blink(1, 10.);
            if double {
                self.blink(0, 240.);
                self.blink(1, 250.);
            }
        }

        let alone = self.mode == Mode::Idle
            && now - self.cursor_moved_at > FOLLOW_FOR
            && self.rig.look_override.is_none()
            && self.flight.is_none()
            && self.browsing.is_none()
            && !self.timeline.busy()
            && !self.hover
            && !self.pressed
            && !self.carrying_files
            && !self.asleep();
        let behind = self.idle.look_behind(now, alone);
        if behind != 0. {
            self.rig.spin.to_with(behind, motion::TWIRL);
        } else {
            self.rig.spin.to(0.);
        }

        let toward = if let Some(look) = self.rig.look_override {
            look
        } else if let Some(cursor) = cursor.filter(|_| now - self.cursor_moved_at < FOLLOW_FOR) {
            self.rig.gaze(self.anchor(), cursor, FOLLOW_RANGE)
        } else {
            self.idle.saccade(now)
        };
        let in_panel = if self.wrapped_open() {
            [wrapped::STAGE_LOOK; 2]
        } else {
            [2.4, 2.2]
        };
        self.rig.look_toward(toward, in_panel);
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.mode != Mode::Open {
            return;
        }
        let modifiers = event.keystroke.modifiers;
        // AltGr is Ctrl+Alt on Windows, and it types.
        let command = (modifiers.control && !modifiers.alt) || modifiers.platform;
        // Windows types a space with Ctrl too.
        if command && event.keystroke.key == "space" {
            cx.stop_propagation();
            return;
        }
        if self.wrapped_open() {
            self.wrapped_key(event, cx);
            return;
        }
        if let Some(menu) = &self.menu {
            let name = event.keystroke.key.as_str();
            let pressed = |item: &&Item| item.key.is_some_and(|key| key.is(name, command));
            let action = menu.items.iter().find(pressed).map(|item| item.action);
            if name == "escape" {
                self.menu = None;
                cx.stop_propagation();
            } else if let Some(action) = action {
                if !event.is_held {
                    self.run(action, window, cx);
                }
                cx.stop_propagation();
            }
            return;
        }
        if self.details_open() {
            let shown = self.details.as_ref().map(|details| details.clip.id);
            match (event.keystroke.key.as_str(), shown) {
                ("escape", _) => self.close_details(),
                ("space", _) if !event.is_held => self.close_details(),
                ("enter", Some(id)) => self.paste_clip(id, cx),
                ("c", Some(id)) if command => self.copy_clip(id, cx),
                _ => {}
            }
            cx.stop_propagation();
            return;
        }
        if self.naming.is_some() {
            match event.keystroke.key.as_str() {
                "enter" => self.finish_naming(true, window, cx),
                "escape" => self.finish_naming(false, window, cx),
                _ => return,
            }
            cx.stop_propagation();
            return;
        }
        let searching = !self.clips.read(cx).query().is_empty();
        let from_one_app = self.clips.read(cx).source().is_some();
        let of_one_kind = self.clips.read(cx).kind().is_some();
        let in_list = self.list_focus.is_focused(window);
        match event.keystroke.key.as_str() {
            key @ ("down" | "up" | "right" | "left")
                if matches!(key, "down" | "up")
                    || (self.view == ClipsView::Grid && (in_list || !searching)) =>
            {
                // A key puts out the clip lit by the mouse, until it moves again.
                let lit = self.rig.hover.row.take();
                let from = lit.or_else(|| in_list.then_some(self.selected));
                match self.layout(cx).arrow(from, key) {
                    Some(to) => {
                        self.selected = to;
                        self.focus_list(window, cx);
                    }
                    None if !event.is_held => self.focus_search(window, cx),
                    None => {}
                }
            }
            key if in_list && edits_search(key, command, searching) => {
                self.focus_search(window, cx);
                let keystroke = event.keystroke.clone();
                window.defer(cx, |window, cx| {
                    window.dispatch_keystroke(keystroke, cx);
                });
            }
            "enter" => self.paste(if in_list { self.selected } else { 0 }, cx),
            "space" if in_list => {
                if let Some(&id) = self.rows_shown.get(self.selected)
                    && !event.is_held
                {
                    self.scroll_to_selected(cx);
                    self.open_details(id, cx);
                }
            }
            "escape" if searching => {
                self.search.update(cx, |search, cx| search.set_text("", cx));
                self.focus_search(window, cx);
            }
            "escape" | "backspace" if of_one_kind => self.filter_by_kind(None, cx),
            "escape" | "backspace" if from_one_app => self.clear_source(cx),
            "escape" => self.close_and_return(),
            "c" if command && in_list => {
                if let Some(&id) = self.rows_shown.get(self.selected) {
                    self.copy_clip(id, cx);
                }
            }
            "d" if command && in_list => self.toggle_favorite(cx),
            "delete" if in_list => {
                if let Some(&id) = self.rows_shown.get(self.selected)
                    && !event.is_held
                {
                    self.remove_clip(id, cx);
                }
            }
            "tab" => self.cycle_tab(modifiers.shift, cx),
            _ => return,
        }
        // Else the search field gets it as a character.
        cx.stop_propagation();
    }

    fn on_search(&mut self, cx: &mut Context<Self>) {
        let query = self.search.read(cx).text().to_owned();
        self.clips
            .update(cx, |clips, cx| clips.set_query(query, cx));
        self.selected = 0;
        self.rig.scroll.jump(0.);
    }
}

fn edits_search(key: &str, command: bool, searching: bool) -> bool {
    match key {
        "backspace" | "left" | "right" | "home" | "end" => searching,
        "a" | "x" => command && searching,
        "v" => command,
        _ => false,
    }
}

fn unix_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as i64)
}

fn layout(clips: &Clips, now: i64, view: ClipsView) -> Layout {
    let layout = match clips.tab() {
        Tab::History => Layout::new(clips.shown(), now, view),
        Tab::Collection(_) => Layout::plain(clips.shown().len(), view),
    };
    Layout {
        unread: clips.rows() - clips.shown().len(),
        ..layout
    }
}

fn sleep_after(settings: &Entity<Settings>, cx: &App) -> Option<f64> {
    settings.read(cx).sleep_after().map(f64::from)
}

fn flat(settings: &Entity<Settings>, cx: &App) -> f32 {
    f32::from(settings.read(cx).style() == Style::Flat)
}

fn lerp(from: f32, to: f32, t: f32) -> f32 {
    from + (to - from) * t
}

fn noise(i: usize, salt: usize) -> f32 {
    ((i as f32 * 12.9898 + salt as f32 * 78.233).sin() * 43_758.547)
        .fract()
        .abs()
}

fn bubble_pill(text: SharedString, clip: Option<&state::Clip>, colors: &ui::Colors) -> gpui::Div {
    let [padding_x, padding_y] = BUBBLE_PADDING;
    let tile = clip.map(|clip| panel::clip_tile(clip, colors).size(px(BUBBLE_TILE)));
    let pictured = tile.is_some();
    div()
        .px(px(padding_x))
        .py(px(padding_y))
        .rounded_full()
        .when(pictured, |bubble| {
            bubble
                .pr(px(padding_y))
                .rounded(px(panel::TILE_RADIUS + padding_y))
        })
        .flex()
        .items_center()
        .gap(px(BUBBLE_GAP))
        .bg(colors.bubble)
        .border_1()
        .border_color(colors.bubble_border)
        .text_size(px(BUBBLE_TEXT_SIZE))
        .font_weight(gpui::FontWeight::MEDIUM)
        .whitespace_nowrap()
        .child(text)
        .children(tile)
}

/// Laid out on whole device pixels to stay crisp: the compositor moves it by what is left.
fn place_bubble(bubble: gpui::Div, at: [f32; 2], scale: f32, pixels: f32) -> gpui::Div {
    let on_grid = at.map(|side| (side * pixels).round() / pixels);
    let [x, y] = [on_grid[0] - at[0], on_grid[1] - at[1]];
    let still = (scale - 1.).abs() < SETTLED && x.abs() < SETTLED && y.abs() < SETTLED;
    bubble
        .absolute()
        .right(px(on_grid[0]))
        .bottom(px(on_grid[1]))
        .when(!still, |bubble| {
            bubble
                .layer_translate(point(px(x), px(y)))
                .layer_scale(scale.max(SETTLED))
                .layer_scale_origin(point(1., 1.))
        })
}

impl Render for Companion {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = Instant::now();
        let dt = (now - self.last_frame).as_secs_f32().min(MAX_FRAME);
        self.last_frame = now;
        self.scale = window.scale_factor();
        let sleep = self.rig.sleep.value();
        let period = BREATH_PERIOD + (SLEEP_BREATH_PERIOD - BREATH_PERIOD) * sleep;
        self.breath = (self.breath + dt * std::f32::consts::TAU / period) % std::f32::consts::TAU;
        let pose = self.pose();
        self.track(&pose, dt, window, cx);
        self.timeline.advance(dt, &mut self.rig);
        let family = cx.theme().font_family;
        self.advance_wrapped(dt, window, family);
        self.rig.step(dt);
        if let Some(details) = &mut self.details {
            details.step(dt);
        }
        self.follow_folding(cx);
        if self.away != Away::Gone {
            window.request_animation_frame();
        }
        if let Some(menu) = &self.menu {
            let items = self.menu_items(menu, cx);
            if let Some(menu) = &mut self.menu {
                menu.items = items;
            }
        }
        if self
            .menu_leaving
            .as_ref()
            .and_then(|menu| menu.closed_at)
            .is_some_and(|closed_at| closed_at.elapsed() >= menu::CLOSE)
        {
            self.menu_leaving = None;
        }
        if self
            .details
            .as_ref()
            .is_some_and(|details| details.closing && self.rig.page.is_folded())
        {
            self.details = None;
            self.rig.page.fold();
        }
        if self
            .wrapped
            .as_ref()
            .is_some_and(|show| show.closing && self.rig.wrapped.value() < PAGE_GONE)
        {
            self.wrapped = None;
        }
        let tabs_end = f32::from(self.tabs_scroll.max_offset().x);
        if self.rig.hatching.budding() && self.rig.tabs_offset.target() < tabs_end {
            self.rig.tabs_offset.to(tabs_end);
        }

        // Not in an observer: a click opens the panel while drawing, when GPUI calls none.
        let placeholder = search_placeholder(self.clips.read(cx).count());
        self.search
            .update(cx, |search, cx| search.set_placeholder(placeholder, cx));

        let theme = *cx.theme();
        let colors = theme.colors;
        let clips = self.clips.read(cx);
        if let Some(details) = &mut self.details {
            details.follow(clips);
        }
        let now = unix_millis();
        self.rows_shown = clips.shown().iter().map(|clip| clip.id).collect();
        // GPUI doesn't end the hover of a row that is no longer drawn.
        if let Some(row) = self.rig.hover.row
            && !panel::in_view(&self.rig, &layout(clips, now, self.view), row)
        {
            self.rig.hover.row = None;
        }
        let pose = self.pose();
        let shape = pose.shape();
        let look = [self.rig.look[0].value(), self.rig.look[1].value()];
        let mut offsets = link::offsets(&self.rig, look);
        let rise = (rig::PANEL_EYE_TOP - self.rig.geometry.panel_radius) * self.rig.page.turned();
        for offset in &mut offsets {
            offset[1] -= rise;
        }
        let figure = Rc::new(Figure::new(
            &self.rig,
            pose,
            offsets,
            colors.body_halo,
            &colors,
        ));
        let mask = self.cut_by_screen(window);
        let eyes = canvas(|_, _, _| (), {
            let (figure, mask) = (figure.clone(), mask);
            move |_, _, window, _| {
                window.with_content_mask(mask, |window| figure.paint_eyes(window));
            }
        })
        .absolute()
        .size_full();
        let body = canvas(
            |_, _, _| (),
            move |_, _, window, _| {
                window.with_content_mask(mask, |window| figure.paint_body(window));
            },
        )
        .absolute()
        .size_full();

        let anchor = self.anchor();
        let pieces = self.rig.confetti.pieces();
        let confetti = (!pieces.is_empty()).then(|| {
            canvas(
                |_, _, _| (),
                move |_, _, window, _| {
                    for (corners, color) in pieces {
                        let corners =
                            corners.map(|[x, y]| point(px(anchor[0] + x), px(anchor[1] + y)));
                        if let Some(path) = polygon(&corners) {
                            window.paint_path(path, color);
                        }
                    }
                },
            )
            .absolute()
            .size_full()
        });

        let showing_content =
            self.mode == Mode::Open || self.rig.header.opacity.value() > CONTENT_GONE;
        let surface = div()
            .id("companion")
            .absolute()
            .left(shape.bounds.origin.x)
            .top(shape.bounds.origin.y)
            .w(shape.bounds.size.width)
            .h(shape.bounds.size.height)
            .rounded(shape.radius)
            .overflow_hidden()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, _, _| this.press(event.position)),
            )
            .on_scroll(cx.listener(|this, event, _, cx| this.browse(event, cx)))
            .on_drag_move(cx.listener(|this, _: &DragMoveEvent<ExternalPaths>, _, _| {
                this.carrying_files = !this.dragging_out;
            }))
            .on_drop(
                cx.listener(|this, paths: &ExternalPaths, _, cx| this.drop_files(None, paths, cx)),
            )
            .when(showing_content, |surface| {
                surface.child(panel::render(
                    &self.rig,
                    panel::Content {
                        tab: clips.tab(),
                        collections: clips.collections(),
                        tabs_scroll: &self.tabs_scroll,
                        naming: self.naming.as_ref().map(|naming| panel::Naming {
                            input: &naming.input,
                            renaming: naming.renaming,
                        }),
                        menus: [self.menu_leaving.as_ref(), self.menu.as_ref()],
                        details: self.details.as_ref(),
                        wrapped: self.wrapped.as_ref(),
                        clips: clips.shown(),
                        layout: &layout(clips, now, self.view),
                        selected: self.list_focus.is_focused(window).then_some(self.selected),
                        mouse_moved: self.mouse_at_rest.is_none(),
                        sorted: self.sorting.map(|sorting| sorting.from),
                        lifted_tab: self
                            .tab_sorting
                            .map(|sorting| sorting.from)
                            .or(self.tab_landing),
                        arranging_tabs: self.tab_sorting.is_some(),
                        tab_slots: &self.tab_slots,
                        query: clips.query(),
                        excerpts: &self.excerpts,
                        source: clips.source().map(Source::name),
                        source_icon: clips.source_icon(),
                        kind: clips.kind(),
                        search: &self.search,
                        list_focus: &self.list_focus,
                        now,
                    },
                    cx,
                ))
            });

        let viewport = window.viewport_size();
        let margin = [
            f32::from(viewport.width) - self.anchor()[0],
            f32::from(viewport.height) - self.anchor()[1],
        ];
        let above_head = [
            margin[0],
            margin[1] + self.rig.body.height.value() + BUBBLE_ABOVE - self.rig.body.y.value(),
        ];
        let compact = (1. - self.rig.panelness() / BUBBLES_GONE_AT).clamp(0., 1.);
        let pixels = window.scale_factor();
        let pile = self.paste_order_bubble(above_head, compact, pixels, &colors, cx);
        let above_pile = [above_head[0], above_head[1] + self.rig.pile.height()];
        let offer = self.offer_bubble(above_pile, compact, pixels, &colors, cx);
        let bubble = &self.rig.bubble;
        let bubble_opacity = bubble.opacity.value().clamp(0., 1.) * compact;
        let bubble = (bubble_opacity > 0.01).then(|| {
            place_bubble(
                bubble_pill(bubble.text.clone(), bubble.clip.as_ref(), &colors),
                [
                    above_pile[0],
                    above_pile[1] + self.rig.offer.height() - bubble.y.value(),
                ],
                bubble.scale.value(),
                pixels,
            )
            .opacity(bubble_opacity)
        });

        div()
            .on_key_down(cx.listener(Self::on_key))
            .on_any_mouse_down(cx.listener(|this, _, window, cx| {
                // What was pressed hasn't taken the focus.
                if !window.default_prevented() && !this.details_open() {
                    this.focus_search(window, cx);
                }
            }))
            .size_full()
            .relative()
            .font_family(theme.font_family)
            .text_color(colors.text)
            .child(body)
            .child(surface)
            .child(eyes)
            .children(confetti)
            .children(pile)
            .children(offer)
            .children(bubble)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_that_edit_the_search_leave_the_list() {
        assert!(edits_search("backspace", false, true));
        assert!(!edits_search("backspace", false, false));
        assert!(edits_search("v", true, false) && !edits_search("v", false, true));
        assert!(!edits_search("c", true, true) && !edits_search("delete", false, true));
    }
}
