//! Exact geometry for the recursive reference, in plain integers.

use cabochon_lapidary::{Emu, Point, Rect, Transform, scene::*};
use unicode_segmentation::UnicodeSegmentation;

/// Coordinates in scene units.
type Spot = (i64, i64);
/// Half-open extent as left, top, right and bottom.
pub(crate) type Extent = [i64; 4];

/// Test half-open membership without the production rectangle.
pub(crate) fn encloses([left, top, right, bottom]: Extent, p: Point) -> bool {
    let (x, y) = (p.x.to_emu(), p.y.to_emu());
    (left..right).contains(&x) && (top..bottom).contains(&y)
}

/// Two rows of an exact affine map: x, y and constant.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Matrix([[i64; 3]; 2]);

impl Matrix {
    /// Read the integral part of generated coefficients.
    pub(crate) fn read(map: Transform) -> Self {
        let whole = |bits: i32| i64::from(bits >> 16);
        Self([
            [
                whole(map.xx.to_bits()),
                whole(map.xy.to_bits()),
                map.tx.to_emu(),
            ],
            [
                whole(map.yx.to_bits()),
                whole(map.yy.to_bits()),
                map.ty.to_emu(),
            ],
        ])
    }

    /// Map one position.
    pub(crate) fn map(&self, (x, y): Spot) -> Spot {
        let [across, down] = self.0.map(|[a, b, c]| a * x + b * y + c);
        (across, down)
    }

    /// Place a child inside this coordinate system by mapping its basis.
    pub(crate) fn place(&self, child: &Self) -> Self {
        let origin = self.map(child.map((0, 0)));
        let right = self.map(child.map((1, 0)));
        let below = self.map(child.map((0, 1)));
        Self([
            [right.0 - origin.0, below.0 - origin.0, origin.0],
            [right.1 - origin.1, below.1 - origin.1, origin.1],
        ])
    }
}

/// Convert a point to plain integers.
pub(crate) const fn spot(p: Point) -> Spot { (p.x.to_emu(), p.y.to_emu()) }

/// Convert mapped integers back to a point inside the scene domain.
pub(crate) fn point((x, y): Spot) -> Option<Point> {
    Some(Point {
        x: Emu::from_emu(x).ok()?,
        y: Emu::from_emu(y).ok()?,
    })
}

/// Smallest box around mapped positions, without an exclusive margin.
pub(crate) fn hull(spots: impl IntoIterator<Item = Spot>) -> Option<Extent> {
    spots.into_iter().fold(None, |extent, (x, y)| {
        let [left, top, right, bottom] = extent.unwrap_or([x, y, x, y]);
        Some([left.min(x), top.min(y), right.max(x), bottom.max(y)])
    })
}

/// The four corners of a box.
pub(crate) const fn corners([left, top, right, bottom]: Extent) -> [Spot; 4] {
    [(left, top), (right, top), (right, bottom), (left, bottom)]
}

/// Combine optional extents of siblings.
pub(crate) fn union(a: Option<Extent>, b: Option<Extent>) -> Option<Extent> {
    hull(a.into_iter().chain(b).flat_map(corners))
}

/// Read a rectangle's limits.
pub(crate) const fn extent(rect: Rect) -> Extent {
    let (low, high) = (spot(rect.min()), spot(rect.max()));
    [low.0, low.1, high.0, high.1]
}

/// Pad the control hull by the stroke and include every lattice point in it.
pub(crate) fn shape_bounds(shape: &Shape, matrix: &Matrix) -> Option<Extent> {
    let controls = shape
        .path
        .segments
        .iter()
        .flat_map(|segment| match *segment {
            Segment::Move(p) | Segment::Line(p) => vec![p],
            Segment::Quadratic(p, q) => vec![p, q],
            Segment::Cubic(p, q, r) => vec![p, q, r],
            Segment::Close => Vec::new(),
        });
    // Half the width times the larger of the mitre limit and 1.5, rounded up.
    let margin = shape.paint.stroke.map_or(0, |stroke| {
        let limit = i64::from(stroke.mitre_limit.to_bits()).max(3 * 32_768);
        -(-stroke.width.to_emu() * limit).div_euclid(2 * 65_536)
    });
    let [left, top, right, bottom] = hull(controls.map(spot))?;
    let padded = [left - margin, top - margin, right + margin, bottom + margin];
    let [a, b, c, d] = hull(corners(padded).map(|p| matrix.map(p)))?;
    Some([a, b, c + 1, d + 1])
}

/// One em per grapheme above the baseline, as the test layout defines it.
pub(crate) fn text_bounds(text: &TextNode, matrix: &Matrix) -> Option<Extent> {
    let size = text.run.font.size.to_emu();
    let count = i64::try_from(text.run.text.graphemes(true).count()).ok()?;
    let (x, y) = spot(text.origin);
    let cells = (count > 0).then_some([x, y - size, x + count * size, y])?;
    hull(corners(cells).map(|p| matrix.map(p)))
}

/// Split at each move or close, as an implicit closing edge follows both.
pub(crate) fn contours(path: &Path, matrix: &Matrix) -> Option<Vec<Vec<Point>>> {
    let mut paths: Vec<Vec<Point>> = Vec::new();
    for segment in &path.segments {
        match *segment {
            Segment::Move(p) => paths.push(vec![point(matrix.map(spot(p)))?]),
            Segment::Line(p) => paths.last_mut()?.push(point(matrix.map(spot(p)))?),
            Segment::Close => {}
            Segment::Quadratic(..) | Segment::Cubic(..) => return None,
        }
    }
    Some(paths)
}
