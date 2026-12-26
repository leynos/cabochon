//! Translate checked paths and preserve the local stroke under affine maps.

use cabochon_lapidary::{
    DeviceMapping,
    Point,
    ResolvedItem,
    scene::{Colour, FillRule, LineCap, LineJoin, Segment, Shape},
};
use vello_cpu::{
    RenderContext,
    kurbo::{Affine, BezPath, Cap, Join, Rect, Stroke},
    peniko::{Color as Ink, Fill},
};

use crate::{
    RenderError,
    float_boundary::{device, matrix, ratio, reference},
};

/// Project a physical coordinate, retaining Lapidary's quantization policy.
fn pixel(
    mapping: DeviceMapping,
    item: &ResolvedItem,
    point: Point,
) -> Result<(f64, f64), RenderError> {
    mapping
        .to_backend_units(point)
        .map(device)
        .map_err(|_| RenderError::GeometryOutOfRange {
            node: item.path.clone(),
        })
}

/// Apply all ancestor clips in device space before setting local coordinates.
pub(super) fn begin(
    ctx: &mut RenderContext,
    item: &ResolvedItem,
    mapping: DeviceMapping,
) -> Result<(), RenderError> {
    ctx.reset_transform();
    ctx.reset_paint_transform();
    ctx.set_fill_rule(Fill::NonZero);
    let project = |p| pixel(mapping, item, p);
    ctx.push_clip_rect(&Rect::from_points(
        project(item.clip.page.min())?,
        project(item.clip.page.max())?,
    ));
    for [a, b, c, d] in &item.clip.polygons {
        let mut path = BezPath::new();
        path.move_to(project(*a)?);
        for vertex in [b, c, d] {
            path.line_to(project(*vertex)?);
        }
        path.close_path();
        ctx.push_clip_path(&path);
    }
    let transform = item.transform;
    let origin = project(Point {
        x: transform.tx,
        y: transform.ty,
    })?;
    ctx.set_transform(Affine::new(matrix(transform, mapping.scale, origin)));
    Ok(())
}

/// Leave quantization to the rasterizer after normalizing all channels.
pub(super) fn ink(value: Colour) -> Ink {
    Ink::new([value.red, value.green, value.blue, value.alpha].map(crate::float_boundary::channel))
}

/// Preserve the original curve segments for device antialiasing.
fn contour(segments: &[Segment]) -> BezPath {
    let mut path = BezPath::new();
    let point = |p: Point| (reference(p.x), reference(p.y));
    for segment in segments {
        match *segment {
            Segment::Move(p) => path.move_to(point(p)),
            Segment::Line(p) => path.line_to(point(p)),
            Segment::Quadratic(a, b) => path.quad_to(point(a), point(b)),
            Segment::Cubic(a, b, c) => path.curve_to(point(a), point(b), point(c)),
            Segment::Close => path.close_path(),
        }
    }
    path
}

/// Paint fill before outline, including the scene's join and cap semantics.
pub(super) fn draw(ctx: &mut RenderContext, shape: &Shape) {
    let path = contour(&shape.path.segments);
    if let Some(fill) = shape.paint.fill {
        ctx.set_fill_rule(match shape.path.rule {
            FillRule::NonZero => Fill::NonZero,
            FillRule::EvenOdd => Fill::EvenOdd,
        });
        ctx.set_paint(ink(fill));
        ctx.fill_path(&path);
    }
    if let Some(stroke) = &shape.paint.stroke {
        let cap = match stroke.cap {
            LineCap::Butt => Cap::Butt,
            LineCap::Round => Cap::Round,
            LineCap::Square => Cap::Square,
        };
        let join = match stroke.join {
            LineJoin::Mitre => Join::Miter,
            LineJoin::Round => Join::Round,
            LineJoin::Bevel => Join::Bevel,
        };
        ctx.set_stroke(
            Stroke::new(reference(stroke.width))
                .with_caps(cap)
                .with_join(join)
                .with_miter_limit(ratio(stroke.mitre_limit)),
        );
        ctx.set_paint(ink(stroke.colour));
        ctx.stroke_path(&path);
    }
}
