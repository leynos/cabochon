//! Exact half-open ray crossings for closed contours on the EMU lattice.

use vstd::prelude::*;

use super::lattice::{Emu, Point};
#[cfg(verus_keep_ghost)]
use super::lattice::{LIMIT, Rect};

verus! {

/// Twice the signed area of the triangle from edge `a`-`b` to `p`.
pub open spec fn area(a: Point, b: Point, p: Point) -> int {
    (b.x.count() - a.x.count()) * (p.y.count() - a.y.count())
        - (p.x.count() - a.x.count()) * (b.y.count() - a.y.count())
}

/// Signed half-open crossing of the ray towards positive x.
pub open spec fn crosses(a: Point, b: Point, p: Point) -> int {
    if a.y.count() <= p.y.count() < b.y.count() && area(a, b, p) > 0 {
        1
    } else if b.y.count() <= p.y.count() < a.y.count() && area(a, b, p) < 0 {
        -1
    } else {
        0
    }
}

/// Predecessor on the closed contour, joining the first vertex to the last.
pub open spec fn before(contour: Seq<Point>, i: int) -> Point {
    if i == 0 { contour.last() } else { contour[i - 1] }
}

/// Crossings of the first `n` edges, starting with the closing edge.
pub open spec fn turns(contour: Seq<Point>, p: Point, n: nat) -> int
    decreases n,
{
    if n == 0 {
        0
    } else {
        turns(contour, p, (n - 1) as nat)
            + crosses(before(contour, n - 1), contour[n - 1], p)
    }
}

/// Winding number of a closed contour of any length.
pub open spec fn winds(contour: Seq<Point>, p: Point) -> int {
    turns(contour, p, contour.len())
}

/// Difference of two coordinates in the scene domain.
fn gap(a: Emu, b: Emu) -> (d: i128)
    ensures
        d == a.count() - b.count(),
        -2 * LIMIT <= d <= 2 * LIMIT,
{
    i128::from(a.to_emu()) - i128::from(b.to_emu())
}

/// Evaluate the determinant without intermediate rounding.
fn signed_area(a: Point, b: Point, p: Point) -> (det: i128)
    ensures det == area(a, b, p),
{
    let (dx, dy) = (gap(b.x, a.x), gap(b.y, a.y));
    let (px, py) = (gap(p.x, a.x), gap(p.y, a.y));
    proof {
        wide_product(dx as int, py as int);
        wide_product(px as int, dy as int);
    }
    dx * py - px * dy
}

proof fn wide_product(u: int, v: int)
    requires
        -0x1_0000_0000_0000 <= u <= 0x1_0000_0000_0000,
        -0x1_0000_0000_0000 <= v <= 0x1_0000_0000_0000,
    ensures
        -0x1_0000_0000_0000_0000_0000_0000 <= u * v <= 0x1_0000_0000_0000_0000_0000_0000,
{
    assert(-0x1_0000_0000_0000_0000_0000_0000 <= u * v <= 0x1_0000_0000_0000_0000_0000_0000)
        by (nonlinear_arith)
        requires
            -0x1_0000_0000_0000 <= u <= 0x1_0000_0000_0000,
            -0x1_0000_0000_0000 <= v <= 0x1_0000_0000_0000;
}

/// Test whether a scanline meets an edge, including only its first end.
const fn reaches(at: Emu, first: Emu, last: Emu) -> (met: bool)
    ensures met == (first.count() <= at.count() < last.count()),
{
    first.to_emu() <= at.to_emu() && at.to_emu() < last.to_emu()
}

/// A horizontal edge contributes zero. Opposite crossings use opposite
/// inequalities so a vertex on the scanline belongs to exactly one end.
fn crossing(a: Point, b: Point, p: Point) -> (sign: i128)
    ensures sign == crosses(a, b, p),
{
    if reaches(p.y, a.y, b.y) && signed_area(a, b, p) > 0 {
        1
    } else if reaches(p.y, b.y, a.y) && signed_area(a, b, p) < 0 {
        -1
    } else {
        0
    }
}

/// Signed crossings, including the implicit closing edge. An empty contour
/// has no interior.
pub fn winding(contour: &[Point], p: Point) -> (total: i128)
    ensures
        total == winds(contour@, p),
        2 * total <= contour@.len(),
        -2 * total <= contour@.len(),
{
    let Some(last) = contour.last() else {
        return 0;
    };
    let ghost count = contour.len();
    let mut previous = *last;
    let mut total: i128 = 0;
    let mut i: usize = 0;
    while let Some(vertex) = contour.get(i)
        invariant
            contour@.len() > 0,
            count == contour@.len(),
            0 <= i <= count,
            previous == before(contour@, i as int),
            total == turns(contour@, p, i as nat),
            -i <= total <= i,
        ensures
            i == contour@.len(),
        decreases contour@.len() - i,
    {
        total += crossing(previous, *vertex, p);
        previous = *vertex;
        i += 1;
    }
    proof { balanced(contour@, p, contour@.len()); }
    total
}

spec fn below(v: Point, p: Point) -> int {
    if v.y.count() <= p.y.count() { 1 } else { 0 }
}

/// Edges that cross the scanline upwards or downwards, on either side of `p`.
spec fn passes(contour: Seq<Point>, p: Point, n: nat, rising: int) -> int
    decreases n,
{
    if n == 0 {
        0
    } else {
        passes(contour, p, (n - 1) as nat, rising)
            + if below(before(contour, n - 1), p) - below(contour[n - 1], p) == rising {
                1int
            } else {
                0
            }
    }
}

/// A closed contour crosses a scanline equally often in both directions, so
/// at most half of its edges share a sign.
proof fn balanced(contour: Seq<Point>, p: Point, n: nat)
    requires n <= contour.len(), contour.len() > 0,
    ensures
        passes(contour, p, n, 1) - passes(contour, p, n, -1)
            == below(contour.last(), p) - below(before(contour, n as int), p),
        passes(contour, p, n, 1) >= 0,
        passes(contour, p, n, -1) >= 0,
        passes(contour, p, n, 1) + passes(contour, p, n, -1) <= n,
        -passes(contour, p, n, -1) <= turns(contour, p, n) <= passes(contour, p, n, 1),
    decreases n,
{
    if n > 0 {
        balanced(contour, p, (n - 1) as nat);
    }
}

/// An edge wholly right of `p` contributes the change of side. An edge that
/// does not extend past `p` contributes nothing.
proof fn extreme_edge(a: Point, b: Point, p: Point)
    ensures
        a.x.count() > p.x.count() && b.x.count() > p.x.count()
            ==> crosses(a, b, p) == below(a, p) - below(b, p),
        a.x.count() <= p.x.count() && b.x.count() <= p.x.count() ==> crosses(a, b, p) == 0,
{
    let (near, far) = (a.x.count() - p.x.count(), b.x.count() - p.x.count());
    let (down, up) = (b.y.count() - p.y.count(), p.y.count() - a.y.count());
    assert(area(a, b, p) == near * down + far * up) by (nonlinear_arith)
        requires
            area(a, b, p) == (far - near) * up - (0 - near) * (down + up);
    assert(near > 0 && far > 0 && up >= 0 && down > 0 ==> near * down + far * up > 0)
        by (nonlinear_arith);
    assert(near > 0 && far > 0 && up < 0 && down <= 0 ==> near * down + far * up < 0)
        by (nonlinear_arith);
    assert(near <= 0 && far <= 0 && up >= 0 && down > 0 ==> near * down + far * up <= 0)
        by (nonlinear_arith);
    assert(near <= 0 && far <= 0 && up < 0 && down <= 0 ==> near * down + far * up >= 0)
        by (nonlinear_arith);
}

/// The point lies strictly outside the half-open vertex bounds on one side.
pub open spec fn beyond(contour: Seq<Point>, p: Point) -> bool {
    ||| forall|i: int| 0 <= i < contour.len() ==> (#[trigger] contour[i]).x.count() > p.x.count()
    ||| forall|i: int| 0 <= i < contour.len() ==> (#[trigger] contour[i]).x.count() <= p.x.count()
    ||| forall|i: int| 0 <= i < contour.len() ==> (#[trigger] contour[i]).y.count() > p.y.count()
    ||| forall|i: int| 0 <= i < contour.len() ==> (#[trigger] contour[i]).y.count() <= p.y.count()
}

proof fn telescopes(contour: Seq<Point>, p: Point, n: nat)
    requires beyond(contour, p), n <= contour.len(), contour.len() > 0,
    ensures
        turns(contour, p, n) == 0
            || turns(contour, p, n) == below(contour.last(), p) - below(before(contour, n as int), p),
        (exists|i: int| 0 <= i < contour.len() && (#[trigger] contour[i]).x.count() <= p.x.count())
            ==> turns(contour, p, n) == 0,
        (forall|i: int| 0 <= i < contour.len() ==> (#[trigger] contour[i]).x.count() > p.x.count())
            ==> turns(contour, p, n)
                == below(contour.last(), p) - below(before(contour, n as int), p),
    decreases n,
{
    if n > 0 {
        telescopes(contour, p, (n - 1) as nat);
        extreme_edge(before(contour, n - 1), contour[n - 1], p);
    }
}

/// Skipping a contour whose bounds exclude the point is sound.
pub proof fn bounds_prefilter(contour: Seq<Point>, p: Point)
    requires beyond(contour, p),
    ensures winds(contour, p) == 0,
{
    if contour.len() > 0 {
        telescopes(contour, p, contour.len());
    }
}

/// An axis-aligned contour covers exactly the points of its rectangle.
pub proof fn rectangle_agrees(rect: Rect, a: Point, b: Point, c: Point, d: Point, p: Point)
    requires
        rect.low().x.count() < rect.high().x.count(),
        rect.low().y.count() < rect.high().y.count(),
        a == rect.low(),
        b == (Point { x: rect.high().x, y: rect.low().y }),
        c == rect.high(),
        d == (Point { x: rect.low().x, y: rect.high().y }),
    ensures winds(seq![a, b, c, d], p) == if rect.has(p) { 1int } else { 0int },
{
    let contour = seq![a, b, c, d];
    reveal_with_fuel(turns, 5);
    assert(contour.last() == d);
    extreme_edge(b, c, p);
    extreme_edge(d, a, p);
}

}
