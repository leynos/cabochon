//! Keep page-relative clips outside the item's local affine transform.

use cabochon_lapidary::{
    Emu,
    Point,
    Rect,
    ResolvedItem,
    scene::{Colour, FillRule, LineCap, LineJoin, Segment, Shape},
};
use krilla::{
    color::rgb,
    geom::{PathBuilder, Rect as BoxRect, Transform},
    num::NormalizedF32,
    paint::{self, Fill, Stroke},
    surface::Surface,
};

use crate::float_boundary::{channel, coefficient, points};

/// Map a page box into the top-left coordinate space used by Krilla.
pub(super) fn area(rect: Rect, base: Point) -> Option<BoxRect> {
    BoxRect::from_ltrb(
        points(rect.min().x, base.x)?,
        points(rect.min().y, base.y)?,
        points(rect.max().x, base.x)?,
        points(rect.max().y, base.y)?,
    )
}

/// Apply the nested quadrilateral clips in page space.
pub(super) fn begin(s: &mut Surface<'_>, item: &ResolvedItem, base: Point) -> Option<()> {
    let clips = clipping(item, base)?;
    let t = item.transform;
    let map = Transform::from_row(
        coefficient(t.xx)?,
        coefficient(t.yx)?,
        coefficient(t.xy)?,
        coefficient(t.yy)?,
        points(t.tx, base.x)?,
        points(t.ty, base.y)?,
    );
    for clip in clips {
        s.push_clip_path(&clip, &paint::FillRule::NonZero);
    }
    s.push_transform(&map);
    Some(())
}

/// Local lengths and points use a zero origin.
pub(super) fn length(value: Emu) -> Option<f32> { points(value, Point::ORIGIN.x) }

/// Round the 16-bit channels to the nearest supported sRGB sample.
fn colour(ink: Colour) -> rgb::Color {
    let byte = |n: u16| u8::try_from((u32::from(n) + 128).div_euclid(257)).unwrap_or(u8::MAX);
    rgb::Color::new(byte(ink.red), byte(ink.green), byte(ink.blue))
}

/// Replace both paints before each operation to avoid inheriting an outline.
pub(super) fn fill(ink: Colour, rule: FillRule) -> Option<Fill> {
    Some(Fill {
        paint: colour(ink).into(),
        opacity: NormalizedF32::new(channel(ink.alpha))?,
        rule: match rule {
            FillRule::EvenOdd => paint::FillRule::EvenOdd,
            FillRule::NonZero => paint::FillRule::NonZero,
        },
    })
}

/// Preserve local stroke geometry under non-uniform scaling.
fn stroke(line: &cabochon_lapidary::scene::Stroke) -> Option<Stroke> {
    Some(Stroke {
        paint: colour(line.colour).into(),
        width: length(line.width)?,
        miter_limit: coefficient(line.mitre_limit)?,
        opacity: NormalizedF32::new(channel(line.colour.alpha))?,
        dash: None,
        line_cap: match line.cap {
            LineCap::Butt => paint::LineCap::Butt,
            LineCap::Square => paint::LineCap::Square,
            LineCap::Round => paint::LineCap::Round,
        },
        line_join: match line.join {
            LineJoin::Mitre => paint::LineJoin::Miter,
            LineJoin::Round => paint::LineJoin::Round,
            LineJoin::Bevel => paint::LineJoin::Bevel,
        },
    })
}

/// Retain authored curves instead of replaying flattened hit contours.
pub(super) fn draw(s: &mut Surface<'_>, shape: &Shape) -> Option<()> {
    let path = outline(shape)?;
    s.set_fill(match shape.paint.fill {
        Some(ink) => Some(fill(ink, shape.path.rule)?),
        None => None,
    });
    s.set_stroke(match &shape.paint.stroke {
        Some(line) => Some(stroke(line)?),
        None => None,
    });
    s.draw_path(&path);
    Some(())
}

/// Finish all fallible path construction before pushing graphics state.
fn clipping(item: &ResolvedItem, base: Point) -> Option<Vec<krilla::geom::Path>> {
    let mut page = PathBuilder::new();
    page.push_rect(area(item.clip.page, base)?);
    let mut clips = vec![page.finish()?];
    for [a, b, c, d] in &item.clip.polygons {
        let mut clip = PathBuilder::new();
        clip.move_to(points(a.x, base.x)?, points(a.y, base.y)?);
        for p in [b, c, d] {
            clip.line_to(points(p.x, base.x)?, points(p.y, base.y)?);
        }
        clip.close();
        clips.push(clip.finish()?);
    }
    Some(clips)
}

/// Translate the authored segments without changing winding or closure.
fn outline(shape: &Shape) -> Option<krilla::geom::Path> {
    let mut path = PathBuilder::new();
    for segment in &shape.path.segments {
        append(&mut path, *segment)?;
    }
    path.finish()
}

/// Convert one segment atomically before advancing the path cursor.
fn append(path: &mut PathBuilder, segment: Segment) -> Option<()> {
    match segment {
        Segment::Move(p) => path.move_to(length(p.x)?, length(p.y)?),
        Segment::Line(p) => path.line_to(length(p.x)?, length(p.y)?),
        Segment::Quadratic(a, b) => quadratic(path, a, b)?,
        Segment::Cubic(a, b, c) => cubic(path, a, b, c)?,
        Segment::Close => path.close(),
    }
    Some(())
}

/// Convert both quadratic control and end points before mutating the path.
fn quadratic(path: &mut PathBuilder, a: Point, b: Point) -> Option<()> {
    path.quad_to(length(a.x)?, length(a.y)?, length(b.x)?, length(b.y)?);
    Some(())
}

/// Cubics have a second control point that must round independently.
fn cubic(path: &mut PathBuilder, a: Point, b: Point, c: Point) -> Option<()> {
    path.cubic_to(
        length(a.x)?,
        length(a.y)?,
        length(b.x)?,
        length(b.y)?,
        length(c.x)?,
        length(c.y)?,
    );
    Some(())
}
