//! The springs every view shares, named by what they do (mass 1). A view's own motion, like the
//! companion's body, keeps its own springs.

use gpui::SpringConfig;

/// What leaves, fades or closes: quick, without a bounce.
pub const QUICK: SpringConfig = SpringConfig::new(700., 50., 1.);
/// What the pointer brings in: quicker than `QUICK`, which takes it away.
pub const HOVER: SpringConfig = SpringConfig::new(1100., 52., 1.);
/// What slides or settles into its place: a tab's list, a page, items making room, the chosen
/// segment. It goes a hair past it.
pub const SLIDE: SpringConfig = SpringConfig::new(400., 31., 1.);
/// What follows a position without going past it: scrolling, a window moving, a slider's fill.
pub const GLIDE: SpringConfig = SpringConfig::new(270., 32., 1.);
