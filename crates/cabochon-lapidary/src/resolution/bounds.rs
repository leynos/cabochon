//! Conservative local ink hulls, including caps and mitre extensions.

use crate::{
    GeometryOutOfRange,
    Point,
    Rect,
    Transform,
    scene::{Segment, Shape, Stroke},
};

/// Extend an aggregate by a possibly empty descendant.
pub(super) fn union(a: Option<Rect>, b: Option<Rect>) -> Result<Option<Rect>, GeometryOutOfRange> {
    let (Some(left), Some(right)) = (a, b) else {
        return Ok(a.or(b));
    };
    let min = Point {
        x: left.min().x.min(right.min().x),
        y: left.min().y.min(right.min().y),
    };
    let max = Point {
        x: left.max().x.max(right.max().x),
        y: left.max().y.max(right.max().y),
    };
    Rect::new(min, max).map(Some)
}

/// Translate a baseline-relative ink box in local space before transforming it.
pub(super) fn text(
    map: Transform,
    origin: Point,
    ink: Option<Rect>,
) -> Result<Option<Rect>, GeometryOutOfRange> {
    let shift = Transform {
        tx: origin.x,
        ty: origin.y,
        ..Transform::IDENTITY
    };
    ink.map(|r| map.ink_bounds(shift.transform_bounds(r)?))
        .transpose()
}

/// Round half-width times max(mitre limit, 1.5) outwards.
fn outset(stroke: Stroke) -> Result<i64, GeometryOutOfRange> {
    let factor = i128::from(stroke.mitre_limit.to_bits().max(98_304));
    i64::try_from((factor * i128::from(stroke.width.to_emu()) + 131_071) >> 17)
        .map_err(|_| GeometryOutOfRange)
}

/// The convex hull of all controls contains both the curve and its chords.
pub(super) fn shape(map: Transform, shape: &Shape) -> Result<Option<Rect>, GeometryOutOfRange> {
    let mut hull = None;
    for segment in &shape.path.segments {
        let mut add = |p: Point| -> Result<(), GeometryOutOfRange> {
            let cell = Rect::new(p, p.offset(1)?)?;
            hull = union(hull, Some(cell))?;
            Ok(())
        };
        match *segment {
            Segment::Move(p) | Segment::Line(p) => add(p)?,
            Segment::Quadratic(p, q) => {
                add(p)?;
                add(q)?;
            }
            Segment::Cubic(p, q, r) => {
                add(p)?;
                add(q)?;
                add(r)?;
            }
            Segment::Close => {}
        }
    }
    let margin = shape
        .paint
        .stroke
        .map(outset)
        .transpose()?
        .unwrap_or_default();
    hull.map(|r| {
        let padded = Rect::new(r.min().offset(-margin)?, r.max().offset(margin)?)?;
        map.transform_bounds(padded)
    })
    .transpose()
}
