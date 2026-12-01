//! Window layout shared by the editor and the single-document host.

use gpui::{point, px, Pixels, Point};

/// The header row's height: traffic lights and the top bar.
pub const HEADER_H: f32 = 48.;
/// A header action button's height and the gap between them.
pub const HEADER_ACTIONS_H: f32 = 32.;
pub const HEADER_ACTIONS_GAP: f32 = 2.;
/// The narrowest the page gets, and the window's minimum width.
pub const DOC_MIN_W: f32 = 480.;
/// The radius of a selected row's pill.
pub const ROW_R: f32 = 9.;

/// Where the traffic lights sit: the middle of the header row, 20pt in.
pub fn lights_at() -> Point<Pixels> { point(px(20.), px(HEADER_H / 2. - 7.)) }
