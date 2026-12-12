//! Convert physical device rectangles into AccessKit's coordinate type.
use cabochon_lapidary::PixelRect;

/// Screen coordinates fit the exact integer range of a double. Clamp
/// off-screen content at signed 32-bit platform window limits.
pub(super) fn bounds(area: PixelRect) -> accesskit::Rect {
    let edge =
        |v: i64| f64::from(i32::try_from(v).unwrap_or(if v < 0 { i32::MIN } else { i32::MAX }));
    accesskit::Rect {
        x0: edge(area.left),
        y0: edge(area.top),
        x1: edge(area.right),
        y1: edge(area.bottom),
    }
}
