use gpui::SpringConfig;

pub use ui::motion::{GLIDE, HOVER, QUICK, SLIDE};

pub(super) const fn spring(stiffness: f32, damping: f32) -> SpringConfig {
    SpringConfig::new(stiffness, damping, 1.)
}

pub const BODY: SpringConfig = spring(380., 24.);
pub const JELLY: SpringConfig = spring(520., 14.);
pub const GULP: SpringConfig = spring(900., 40.);
pub const PANEL: SpringConfig = spring(240., 24.);
pub const SHRINK: SpringConfig = spring(650., 51.);
pub const TRAVEL: SpringConfig = spring(200., 21.);
pub const EYES: SpringConfig = spring(320., 22.);
pub const MORPH: SpringConfig = spring(360., 26.);
pub const FORM: SpringConfig = spring(300., 20.);
pub const BLINK: SpringConfig = spring(1400., 52.);
pub const LOOK: SpringConfig = spring(110., 17.);
pub const POP: SpringConfig = spring(600., 20.);
pub const HATCH: SpringConfig = spring(600., 28.);
pub const SPIN: SpringConfig = spring(220., 19.);
pub const TWIRL: SpringConfig = spring(120., 15.);
pub const SHAKE: SpringConfig = spring(900., 14.);
pub const FALL: SpringConfig = spring(30., 0.);
pub const DRIP: SpringConfig = spring(15., 0.);
pub const SPLAT: SpringConfig = spring(2200., 60.);
pub const STRETCH: SpringConfig = spring(330., 30.);
pub const SETTLE: SpringConfig = spring(200., 24.);
pub const FILL: SpringConfig = spring(42., 13.);
pub const DRAIN: SpringConfig = spring(90., 19.);
pub const RACE: SpringConfig = spring(8., 5.);
pub const SLOW: SpringConfig = spring(60., 14.);
