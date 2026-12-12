//! Exact half-open ray crossings for a closed contour on the EMU lattice.

use crate::Point;

/// A horizontal edge contributes zero. Opposite crossings use opposite
/// inequalities so a vertex on the scanline belongs to exactly one end.
fn crossing(a: Point, b: Point, p: Point) -> i128 {
    let cross = |u: Point, v: Point| {
        let dx = i128::from(v.x.to_emu() - u.x.to_emu());
        let dy = i128::from(v.y.to_emu() - u.y.to_emu());
        dx * i128::from(p.y.to_emu() - u.y.to_emu()) - dy * i128::from(p.x.to_emu() - u.x.to_emu())
    };
    if a.y <= p.y && p.y < b.y {
        return i128::from(cross(a, b) > 0);
    }
    if b.y <= p.y && p.y < a.y {
        return -i128::from(cross(b, a) > 0);
    }
    0
}

/// Signed crossings, including the implicit closing edge. Even repeated
/// circuits cannot overflow because the magnitude is bounded by slice length.
pub(crate) fn winding(vertices: &[Point], p: Point) -> i128 {
    let Some(mut previous) = vertices.last().copied() else {
        return 0;
    };

    let mut total = 0;
    for &current in vertices {
        total += crossing(previous, current, p);
        previous = current;
    }
    total
}
