//! Winding from exact rational crossings, without a cross-product test.

use cabochon_lapidary::Point;

/// Count signed edges to the right of a point on its scanline. Each edge
/// meets the scanline at an exact rational x, so compare its ceiling with the
/// integral query. For example, a clockwise square yields one inside.
pub(crate) fn winding(vertices: &[Point], p: Point) -> i64 {
    let mut count = 0;
    for (&a, &b) in vertices.iter().zip(vertices.iter().cycle().skip(1)) {
        let (low, high, sign) = if a.y <= b.y { (a, b, 1) } else { (b, a, -1) };
        if p.y < low.y || p.y >= high.y {
            continue;
        }
        let dy = i128::from(high.y.to_emu() - low.y.to_emu());
        let delta = i128::from(p.y.to_emu() - low.y.to_emu())
            * i128::from(high.x.to_emu() - low.x.to_emu());
        let ceil = i128::from(low.x.to_emu()) - (-delta).div_euclid(dy);
        if ceil > i128::from(p.x.to_emu()) {
            count += sign;
        }
    }
    count
}
