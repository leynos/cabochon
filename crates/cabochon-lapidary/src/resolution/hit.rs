//! Map clips and flatten hit curves with a shared work budget.

use super::ResolveError;
use crate::{
    Emu,
    GeometryOutOfRange,
    Point,
    Rect,
    Transform,
    kernel::winding,
    scene::{FillRule, Path, Segment},
};

/// Page rectangle intersected with every mapped ancestor polygon.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Clip {
    /// Physical page.
    pub page: Rect,
    /// Four mapped corners per restriction in outer-to-inner order.
    pub polygons: Vec<[Point; 4]>,
}

impl Clip {
    /// Test a physical point against every restriction, e.g. before dispatch.
    #[must_use]
    pub fn contains(&self, p: Point) -> bool {
        self.page.contains(p) && self.polygons.iter().all(|corners| winding(corners, p) != 0)
    }

    /// Preserve rotated edges instead of replacing the clip with its box.
    pub(super) fn restrict(
        &mut self,
        map: Transform,
        rect: Rect,
    ) -> Result<(), GeometryOutOfRange> {
        let a = rect.min();
        let b = rect.max();
        self.polygons.push([
            map.clip_corner(a, rect)?,
            map.clip_corner(Point { x: b.x, y: a.y }, rect)?,
            map.clip_corner(b, rect)?,
            map.clip_corner(Point { x: a.x, y: b.y }, rect)?,
        ]);
        Ok(())
    }
}

/// Closed contours, including implicitly closed open subpaths.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Contours {
    /// Physical vertices, without a repeated closing vertex.
    pub paths: Vec<Vec<Point>>,
    /// Classification across all contours.
    pub rule: FillRule,
}

impl Contours {
    /// Classify a point, including holes and multiply wound regions.
    #[must_use]
    pub fn contains(&self, p: Point) -> bool {
        let value: i128 = self.paths.iter().map(|path| winding(path, p)).sum();
        match self.rule {
            FillRule::NonZero => value != 0,
            FillRule::EvenOdd => value & 1 != 0,
        }
    }
}

/// Each split preserves the common endpoint of its two halves.
fn midpoint(a: Point, b: Point) -> Result<Point, GeometryOutOfRange> {
    let half = |x: Emu, y: Emu| Emu::from_emu((x.to_emu() + y.to_emu()) >> 1);
    Ok(Point {
        x: half(a.x, b.x)?,
        y: half(a.y, b.y)?,
    })
}

/// Compare controls with the exact one-third and two-third chord positions.
fn near(a: Point, b: Point, c: Point) -> bool {
    let ok = |x: Emu, y: Emu, z: Emu| (3 * y.to_emu() - 2 * x.to_emu() - z.to_emu()).abs() <= 48;
    ok(a.x, b.x, c.x) && ok(a.y, b.y, c.y)
}

/// A contour under construction, charging even straight edges.
struct Builder<'a> {
    /// Current open contour.
    vertices: Vec<Point>,
    /// Shared per-resolution vertex budget.
    remaining: &'a mut usize,
}

impl Builder<'_> {
    /// Check the budget before allocating another vertex.
    fn push(&mut self, p: Point) -> Result<(), ResolveError> {
        *self.remaining = self.remaining.checked_sub(1).ok_or(ResolveError::Limit)?;
        self.vertices.push(p);
        Ok(())
    }

    /// Start at the last resolved point in this contour.
    fn last(&self) -> Result<Point, ResolveError> {
        self.vertices
            .last()
            .copied()
            .ok_or(ResolveError::Invalid(super::SceneError::InvalidPath))
    }

    /// Integer de Casteljau subdivision for cubic curves.
    fn cubic(&mut self, [a, b, c, d]: [Point; 4], depth: u8) -> Result<(), ResolveError> {
        if near(a, b, d) && near(d, c, a) {
            return self.push(d);
        }
        let next = depth.checked_sub(1).ok_or(ResolveError::Limit)?;
        let ab = midpoint(a, b)?;
        let bc = midpoint(b, c)?;
        let cd = midpoint(c, d)?;
        let left = midpoint(ab, bc)?;
        let right = midpoint(bc, cd)?;
        let centre = midpoint(left, right)?;
        self.cubic([a, ab, left, centre], next)?;
        self.cubic([centre, right, cd, d], next)
    }

    /// Quadratics use the halfway point of the endpoint chord.
    fn quadratic(&mut self, [a, b, c]: [Point; 3], depth: u8) -> Result<(), ResolveError> {
        let centre = midpoint(a, c)?;
        if (centre.x.to_emu() - b.x.to_emu()).abs() <= 16
            && (centre.y.to_emu() - b.y.to_emu()).abs() <= 16
        {
            return self.push(c);
        }
        let next = depth.checked_sub(1).ok_or(ResolveError::Limit)?;
        let ab = midpoint(a, b)?;
        let bc = midpoint(b, c)?;
        let middle = midpoint(ab, bc)?;
        self.quadratic([a, ab, middle], next)?;
        self.quadratic([middle, bc, c], next)
    }

    /// Commit a contour once, omitting empty boundaries.
    fn finish(&mut self, paths: &mut Vec<Vec<Point>>) {
        if !self.vertices.is_empty() {
            paths.push(std::mem::take(&mut self.vertices));
        }
    }
}

/// Validation has already checked the local path grammar.
pub(super) fn flatten(
    path: &Path,
    map: Transform,
    budget: &mut usize,
) -> Result<Contours, ResolveError> {
    let mut paths = Vec::new();
    let mut builder = Builder {
        vertices: Vec::new(),
        remaining: budget,
    };
    for &segment in &path.segments {
        match segment {
            Segment::Move(p) => {
                builder.finish(&mut paths);
                builder.push(map.apply(p)?)?;
            }
            Segment::Line(p) => builder.push(map.apply(p)?)?,
            Segment::Close => builder.finish(&mut paths),
            Segment::Quadratic(b, c) => {
                builder.quadratic([builder.last()?, map.apply(b)?, map.apply(c)?], 24)?;
            }
            Segment::Cubic(b, c, d) => builder.cubic(
                [builder.last()?, map.apply(b)?, map.apply(c)?, map.apply(d)?],
                24,
            )?,
        }
    }
    builder.finish(&mut paths);
    Ok(Contours {
        paths,
        rule: path.rule,
    })
}
