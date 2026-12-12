//! Convert SVG coordinates once, using round-to-nearest even at the EMU boundary.

use cabochon_lapidary::{
    Emu,
    Point,
    scene::{FillRule, Path, Segment, Size},
};
use usvg::tiny_skia_path::PathSegment;

/// Convert a non-negative bounded icon coordinate.
#[expect(
    clippy::float_arithmetic,
    clippy::cast_possible_truncation,
    reason = "The viewport is at most 4096 pixels and rounded before conversion to integer EMU"
)]
fn physical(value: f32) -> Option<Emu> {
    if !(0.0..=4096.0).contains(&value) {
        return None;
    }
    Emu::from_emu((f64::from(value) * 9525.0).round_ties_even() as i64).ok()
}

/// Reject a collapsed or oversized viewport.
pub(super) fn viewport(size: usvg::Size) -> Option<Size> {
    let width = physical(size.width())?;
    let height = physical(size.height())?;
    (width > Emu::ZERO && height > Emu::ZERO).then_some(Size { width, height })
}

/// A convex hull inside the viewport bounds every Bézier point too.
pub(super) fn path(path: &usvg::Path, size: Size) -> Option<Path> {
    let point = |mut p: usvg::tiny_skia_path::Point| {
        path.abs_transform().map_point(&mut p);
        let x = physical(p.x)?;
        let y = physical(p.y)?;
        (x <= size.width && y <= size.height).then_some(Point { x, y })
    };
    let rule = match path.fill()?.rule() {
        usvg::FillRule::NonZero => FillRule::NonZero,
        usvg::FillRule::EvenOdd => FillRule::EvenOdd,
    };
    let convert = |segment| {
        Some(match segment {
            PathSegment::MoveTo(p) => Segment::Move(point(p)?),
            PathSegment::LineTo(p) => Segment::Line(point(p)?),
            PathSegment::QuadTo(a, b) => Segment::Quadratic(point(a)?, point(b)?),
            PathSegment::CubicTo(a, b, c) => Segment::Cubic(point(a)?, point(b)?, point(c)?),
            PathSegment::Close => Segment::Close,
        })
    };
    let segments = path
        .data()
        .segments()
        .map(convert)
        .collect::<Option<Vec<_>>>()?;
    Some(Path { rule, segments })
}
