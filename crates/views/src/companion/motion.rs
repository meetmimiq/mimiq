//! Spring presets of the companion, one per role (mass 1), after the ones every view shares.

use gpui::SpringConfig;

pub use ui::motion::{GLIDE, HOVER, QUICK, SLIDE};

pub(super) const fn spring(stiffness: f32, damping: f32) -> SpringConfig {
    SpringConfig::new(stiffness, damping, 1.)
}

pub const BODY: SpringConfig = spring(380., 24.);
pub const JELLY: SpringConfig = spring(520., 14.);
pub const GULP: SpringConfig = spring(900., 40.);
pub const PANEL: SpringConfig = spring(240., 24.);
// Critically damped: the body shrinks back without overshooting its compact size.
pub const SHRINK: SpringConfig = spring(650., 51.);
pub const TRAVEL: SpringConfig = spring(200., 21.);
pub const EYES: SpringConfig = spring(320., 22.);
pub const MORPH: SpringConfig = spring(360., 26.);
/// The body taking another shape.
pub const FORM: SpringConfig = spring(300., 20.);
pub const BLINK: SpringConfig = spring(1400., 52.);
pub const LOOK: SpringConfig = spring(110., 17.);
pub const POP: SpringConfig = spring(600., 20.);
/// A new tab opening, a dragged clip's label coming out: as quick as `POP`, they go a few
/// hundredths past their size.
pub const HATCH: SpringConfig = spring(600., 28.);
pub const SPIN: SpringConfig = spring(220., 19.);
/// Turning round, a little past where it stops.
pub const TWIRL: SpringConfig = spring(120., 15.);
pub const SHAKE: SpringConfig = spring(900., 14.);
/// Undamped and soft, aimed past where it lands: a fall that keeps speeding up.
pub const FALL: SpringConfig = spring(30., 0.);
/// Falls slower than `FALL`: a drop's tail, lagging behind it.
pub const DRIP: SpringConfig = spring(15., 0.);
/// The instant flattening of an impact.
pub const SPLAT: SpringConfig = spring(2200., 60.);
/// The update's bubble taking another size, and settling on its last one.
pub const STRETCH: SpringConfig = spring(330., 30.);
pub const SETTLE: SpringConfig = spring(200., 24.);
/// The update's bubble filling up, and emptying.
pub const FILL: SpringConfig = spring(42., 13.);
pub const DRAIN: SpringConfig = spring(90., 19.);
/// Lights that race, and slow down.
pub const RACE: SpringConfig = spring(8., 5.);
/// Dozing off.
pub const SLOW: SpringConfig = spring(60., 14.);
