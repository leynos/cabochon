//! Conservative images of lattice rectangles under fixed-point transforms.

use vstd::prelude::*;

#[cfg(verus_keep_ghost)]
use super::lattice::LIMIT;
use super::lattice::{Emu, Point, Rect, narrowed};

verus! {

/// One output axis: two 16.16 coefficients and an exact translation.
#[derive(Clone, Copy)]
pub struct Row {
    /// Contribution of the horizontal input.
    pub a: i32,
    /// Contribution of the vertical input.
    pub b: i32,
    /// Translation of the output.
    pub shift: Emu,
}

impl Row {
    /// The unrounded image, scaled by 2^16.
    pub open spec fn exact(self, x: int, y: int) -> int {
        self.a * x + self.b * y + 65536 * self.shift.count()
    }

    /// Floor once, after summing both fractional products.
    pub fn image(self, x: Emu, y: Emu) -> (floor: i128)
        ensures
            floor * 65536 <= self.exact(x.count(), y.count()) < (floor + 1) * 65536,
            -0x1_0000_0000_0000_0000 <= floor <= 0x1_0000_0000_0000_0000,
    {
        let (across, down) = (x.to_emu(), y.to_emu());
        proof {
            product_bound(self.a as int, across as int);
            product_bound(self.b as int, down as int);
        }
        let sum = i128::from(self.a) * i128::from(across) + i128::from(self.b) * i128::from(down);
        let scaled = sum >> 16;
        proof { shift_floors(sum, scaled); }
        scaled + i128::from(self.shift.to_emu())
    }
}

proof fn product_bound(c: int, v: int)
    requires
        -0x8000_0000 <= c <= 0x7fff_ffff,
        -LIMIT <= v <= LIMIT,
    ensures
        -0x4000_0000_0000_0000_0000 <= c * v <= 0x4000_0000_0000_0000_0000,
{
    assert(-0x4000_0000_0000_0000_0000 <= c * v <= 0x4000_0000_0000_0000_0000) by (nonlinear_arith)
        requires
            -0x8000_0000 <= c <= 0x7fff_ffff,
            -0x8000_0000_0000 <= v <= 0x8000_0000_0000;
}

/// The arithmetic shift rounds towards negative infinity.
proof fn shift_floors(p: i128, q: i128)
    requires
        -0x8000_0000_0000_0000_0000 <= p <= 0x8000_0000_0000_0000_0000,
        q == p >> 16,
    ensures
        q * 65536 <= p < (q + 1) * 65536,
        -0x8000_0000_0000_0000 <= q <= 0x8000_0000_0000_0000,
{
    assert(q * 65536 <= p < (q + 1) * 65536 && -0x8000_0000_0000_0000 <= q <= 0x8000_0000_0000_0000)
        by (bit_vector)
        requires
            -0x8000_0000_0000_0000_0000i128 <= p <= 0x8000_0000_0000_0000_0000i128,
            q == p >> 16i32;
}

/// A linear contribution attains its extremes at the endpoints, even when
/// reflection exchanges their order.
proof fn endpoints(c: int, low: int, v: int, high: int)
    requires low <= v <= high,
    ensures (c * low <= c * v <= c * high) || (c * high <= c * v <= c * low),
{
    assert((c * low <= c * v <= c * high) || (c * high <= c * v <= c * low))
        by (nonlinear_arith)
        requires low <= v <= high;
}

/// Bounds at the four included corners hold for every included point.
proof fn corners_enclose(row: Row, xs: (int, int), ys: (int, int), x: int, y: int, low: int, end: int)
    requires
        xs.0 <= x <= xs.1,
        ys.0 <= y <= ys.1,
        low <= row.exact(xs.0, ys.0) < end,
        low <= row.exact(xs.0, ys.1) < end,
        low <= row.exact(xs.1, ys.0) < end,
        low <= row.exact(xs.1, ys.1) < end,
    ensures low <= row.exact(x, y) < end,
{
    endpoints(row.a as int, xs.0, x, xs.1);
    endpoints(row.b as int, ys.0, y, ys.1);
}

/// Smaller of two wide coordinates.
const fn least(a: i128, b: i128) -> (c: i128)
    ensures c <= a, c <= b, c == a || c == b,
{
    if a < b { a } else { b }
}

/// Larger of two wide coordinates.
const fn greatest(a: i128, b: i128) -> (c: i128)
    ensures a <= c, b <= c, c == a || c == b,
{
    if a > b { a } else { b }
}

/// Some included point has a floored image that cannot be enclosed.
pub open spec fn escapes(row: Row, rect: Rect) -> bool {
    exists|p: Point| #[trigger] rect.has(p) && {
        ||| row.exact(p.x.count(), p.y.count()) < -LIMIT * 65536
        ||| row.exact(p.x.count(), p.y.count()) >= LIMIT * 65536
    }
}

/// Bound one output axis by its images at the four included corners.
fn row_bounds(row: Row, rect: Rect) -> (result: Option<(Emu, Emu)>)
    ensures
        match result {
            Some((low, end)) => {
                &&& low.count() < end.count()
                &&& forall|x: int, y: int|
                    rect.low().x.count() <= x < rect.high().x.count()
                        && rect.low().y.count() <= y < rect.high().y.count()
                        ==> low.count() * 65536 <= #[trigger] row.exact(x, y)
                            < end.count() * 65536
            },
            None => escapes(row, rect),
        },
{
    let (first, end) = (rect.min(), rect.max());
    let _ = (first.x.to_emu(), first.y.to_emu());
    let right = Emu::checked(end.x.to_emu() - 1)?;
    let bottom = Emu::checked(end.y.to_emu() - 1)?;
    let near = row.image(first.x, first.y);
    let below = row.image(first.x, bottom);
    let across = row.image(right, first.y);
    let far = row.image(right, bottom);
    let low = least(least(near, below), least(across, far));
    let high = greatest(greatest(near, below), greatest(across, far));
    proof {
        assert(rect.has(first));
        assert(rect.has(Point { x: first.x, y: bottom }));
        assert(rect.has(Point { x: right, y: first.y }));
        assert(rect.has(Point { x: right, y: bottom }));
        let xs = (first.x.count(), right.count());
        let ys = (first.y.count(), bottom.count());
        assert forall|x: int, y: int|
            xs.0 <= x <= xs.1 && ys.0 <= y <= ys.1
            implies low * 65536 <= #[trigger] row.exact(x, y) < (high + 1) * 65536 by {
            corners_enclose(row, xs, ys, x, y, low * 65536, (high + 1) * 65536);
        }
    }
    let start = narrowed(low)?;
    let limit = narrowed(high + 1)?;
    Some((start, limit))
}

/// Enclose the exact image of every included point, or report that an image
/// leaves the scene domain.
pub fn image_bounds(across: Row, down: Row, rect: Rect) -> (result: Option<Rect>)
    ensures
        match result {
            Some(bounds) => forall|p: Point| #[trigger] rect.has(p) ==> {
                &&& bounds.low().x.count() * 65536 <= across.exact(p.x.count(), p.y.count())
                    < bounds.high().x.count() * 65536
                &&& bounds.low().y.count() * 65536 <= down.exact(p.x.count(), p.y.count())
                    < bounds.high().y.count() * 65536
            },
            None => escapes(across, rect) || escapes(down, rect),
        },
{
    let (left, right) = row_bounds(across, rect)?;
    let (top, bottom) = row_bounds(down, rect)?;
    Rect::checked(Point { x: left, y: top }, Point { x: right, y: bottom })
}

}
