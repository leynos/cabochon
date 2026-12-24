//! Exact device positions, outward snapping and bounded renderer units.

use vstd::prelude::*;

#[cfg(verus_keep_ghost)]
use super::lattice::LIMIT;
use super::lattice::{Emu, Point, Rect};

verus! {

/// One reference pixel contains 9,525 EMU and each scale step is 1/120.
pub const PIXEL: i64 = 1_143_000;

/// Split before multiplication so each product fits a signed machine word.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Position {
    /// Floor in physical pixels.
    pub whole: i64,
    /// Non-negative remainder in units of 1/1,143,000 pixel.
    pub fraction: i64,
}

/// Displacement from the origin in units of 1/1,143,000 pixel.
pub open spec fn projected(value: Emu, origin: Emu, steps: u32) -> int {
    (value.count() - origin.count()) * steps
}

/// Floor and remainder in whole pixels.
const fn split(value: i64) -> (parts: (i64, i64))
    ensures
        parts.0 * PIXEL + parts.1 == value,
        0 <= parts.1 < PIXEL,
{
    let (Some(whole), Some(rest)) = (value.checked_div_euclid(PIXEL), value.checked_rem_euclid(PIXEL))
    else {
        assert(false);
        return (0, 0);
    };
    (whole, rest)
}

impl Position {
    /// The largest displacement (2^48) times the largest scale, divided by
    /// the denominator, occupies fewer than 61 magnitude bits.
    pub fn project(value: Emu, origin: Emu, steps: u32) -> (position: Self)
        ensures
            position.whole * PIXEL + position.fraction == projected(value, origin, steps),
            0 <= position.fraction < PIXEL,
            -0x1000_0000_0000_0000 < position.whole < 0x1000_0000_0000_0000,
    {
        let delta = value.to_emu() - origin.to_emu();
        let factor = i64::from(steps);
        let (pixels, rest) = split(delta);
        assert(-0x1000_0000 < pixels < 0x0fff_ffff);
        assert(0 <= rest * factor <= PIXEL * factor) by (nonlinear_arith)
            requires 0 <= rest < PIXEL, 0 <= factor;
        assert(-0x0fff_ffff * 0x1_0000_0000 <= pixels * factor <= 0x0fff_fffe * 0x1_0000_0000)
            by (nonlinear_arith)
            requires -0x0fff_ffff <= pixels <= 0x0fff_fffe, 0 <= factor <= 0xffff_ffff;
        let (carry, fraction) = split(rest * factor);
        assert(0 <= carry <= factor) by (nonlinear_arith)
            requires
                carry * PIXEL + fraction == rest * factor,
                0 <= fraction < PIXEL,
                0 <= rest * factor <= PIXEL * factor,
                PIXEL == 1_143_000;
        assert((pixels * factor + carry) * PIXEL + fraction == delta * factor) by (nonlinear_arith)
            requires
                pixels * PIXEL + rest == delta,
                carry * PIXEL + fraction == rest * factor;
        Self { whole: pixels * factor + carry, fraction }
    }

    /// Preserve exact edges and round any remaining fraction upwards.
    const fn ceiling(self) -> (edge: i64)
        requires self.whole < i64::MAX,
        ensures edge == if self.fraction == 0 { self.whole as int } else { self.whole + 1 },
    {
        if self.fraction == 0 { self.whole } else { self.whole + 1 }
    }
}

/// Half-open device coverage in physical pixels.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PixelRect {
    /// Included left edge.
    pub left: i64,
    /// Included top edge.
    pub top: i64,
    /// Excluded right edge.
    pub right: i64,
    /// Excluded bottom edge.
    pub bottom: i64,
}

/// Move an edge outwards, saturating at the machine limits.
const fn retreat(edge: i64) -> (moved: i64)
    ensures moved == if edge == i64::MIN { edge as int } else { edge - 1 },
{
    if edge == i64::MIN { edge } else { edge - 1 }
}

/// Move an edge outwards, saturating at the machine limits.
const fn advance(edge: i64) -> (moved: i64)
    ensures moved == if edge == i64::MAX { edge as int } else { edge + 1 },
{
    if edge == i64::MAX { edge } else { edge + 1 }
}

impl PixelRect {
    /// Include one antialiasing pixel per edge. Manually supplied limits
    /// saturate. All [`DeviceMapping::snap_out`](crate::DeviceMapping::snap_out)
    /// results have headroom.
    ///
    /// # Returns
    ///
    /// The rectangle with each edge moved outwards by one pixel.
    #[must_use]
    pub const fn dilated_by_one(self) -> (wider: Self)
        ensures
            self.left > i64::MIN ==> wider.left == self.left - 1,
            self.top > i64::MIN ==> wider.top == self.top - 1,
            self.right < i64::MAX ==> wider.right == self.right + 1,
            self.bottom < i64::MAX ==> wider.bottom == self.bottom + 1,
    {
        Self {
            left: retreat(self.left),
            top: retreat(self.top),
            right: advance(self.right),
            bottom: advance(self.bottom),
        }
    }

    /// The device pixel lies in this rectangle.
    pub open spec fn has(self, x: int, y: int) -> bool {
        self.left <= x < self.right && self.top <= y < self.bottom
    }
}

/// A pixel meets an exact interval widened by whole pixels at both ends.
pub open spec fn meets(low: int, high: int, pixel: int, margin: int) -> bool {
    (pixel + 1 + margin) * PIXEL > low && (pixel - margin) * PIXEL < high
}

/// The pixel meets the projected rectangle, widened by `margin` pixels.
pub open spec fn touches(rect: Rect, origin: Point, steps: u32, x: int, y: int, margin: int) -> bool {
    meets(projected(rect.low().x, origin.x, steps), projected(rect.high().x, origin.x, steps), x, margin)
        && meets(projected(rect.low().y, origin.y, steps), projected(rect.high().y, origin.y, steps), y, margin)
}

/// The last pixel boundary at or before an exact position.
pub open spec fn is_floor(edge: int, exact: int) -> bool {
    edge * PIXEL <= exact < (edge + 1) * PIXEL
}

/// The first pixel boundary at or after an exact position.
pub open spec fn is_ceiling(edge: int, exact: int) -> bool {
    (edge - 1) * PIXEL < exact <= edge * PIXEL
}

/// Each edge is the nearest boundary that does not cut the projection.
pub open spec fn encloses(rect: Rect, origin: Point, steps: u32, pixels: PixelRect) -> bool {
    &&& is_floor(pixels.left as int, projected(rect.low().x, origin.x, steps))
    &&& is_floor(pixels.top as int, projected(rect.low().y, origin.y, steps))
    &&& is_ceiling(pixels.right as int, projected(rect.high().x, origin.x, steps))
    &&& is_ceiling(pixels.bottom as int, projected(rect.high().y, origin.y, steps))
}

/// Floor minimum edges and ceil maximum edges, without a margin.
pub fn snapped(rect: Rect, origin: Point, steps: u32) -> (pixels: PixelRect)
    ensures
        encloses(rect, origin, steps, pixels),
        -0x2000_0000_0000_0000 < pixels.left,
        -0x2000_0000_0000_0000 < pixels.top,
        pixels.right < 0x2000_0000_0000_0000,
        pixels.bottom < 0x2000_0000_0000_0000,
        forall|x: int, y: int| #[trigger] touches(rect, origin, steps, x, y, 0) ==> pixels.has(x, y),
{
    let (low, high) = (rect.min(), rect.max());
    let left = Position::project(low.x, origin.x, steps);
    let top = Position::project(low.y, origin.y, steps);
    let right = Position::project(high.x, origin.x, steps);
    let bottom = Position::project(high.y, origin.y, steps);
    PixelRect {
        left: left.whole,
        top: top.whole,
        right: right.ceiling(),
        bottom: bottom.ceiling(),
    }
}

/// Antialiasing safety. Every pixel within one pixel of the projected
/// rectangle lies in the snapped rectangle once each edge moves outwards.
pub proof fn margin_covers(rect: Rect, origin: Point, steps: u32, pixels: PixelRect, wider: PixelRect)
    requires
        encloses(rect, origin, steps, pixels),
        wider.left == pixels.left - 1,
        wider.top == pixels.top - 1,
        wider.right == pixels.right + 1,
        wider.bottom == pixels.bottom + 1,
    ensures
        forall|x: int, y: int| #[trigger] touches(rect, origin, steps, x, y, 1) ==> wider.has(x, y),
{
}

/// Magnitude at which a renderer coordinate could lose precision, 2^24.
pub const PRECISION: i128 = 0x100_0000;

/// Quantize a displacement to 1/256 of `unit` EMU steps. The product is
/// exact, so the only rounding is the final floor. A non-positive `unit` has
/// no quotient.
pub fn quantized(value: Emu, origin: Emu, factor: u32, unit: i64) -> (result: Option<i32>)
    ensures
        unit > 0 ==> match result {
            Some(units) => {
                &&& -PRECISION < units < PRECISION
                &&& units * unit <= projected(value, origin, factor) * 256 < (units + 1) * unit
            },
            None => {
                ||| projected(value, origin, factor) * 256 >= PRECISION * unit
                ||| projected(value, origin, factor) * 256 < (1 - PRECISION) * unit
            },
        },
{
    let delta = i128::from(value.to_emu()) - i128::from(origin.to_emu());
    assert(-0x1_0000_0000_0000_0000_0000 <= delta * factor <= 0x1_0000_0000_0000_0000_0000)
        by (nonlinear_arith)
        requires -0x1_0000_0000_0000 <= delta <= 0x1_0000_0000_0000, 0 <= factor <= 0xffff_ffff;
    let numerator = delta * i128::from(factor) * 256;
    proof {
        if unit > 0 {
            quotient_shrinks(numerator as int, unit as int);
        }
    }
    let units = numerator.checked_div_euclid(i128::from(unit))?;
    proof {
        if unit > 0 {
            floor_bounds(numerator as int, unit as int, PRECISION as int);
            floor_bounds(numerator as int, unit as int, 1 - PRECISION);
        }
    }
    if units <= -PRECISION || units >= PRECISION {
        return None;
    }
    i32::try_from(units).ok()
}

/// Dividing by a positive unit cannot overflow the wide type.
proof fn quotient_shrinks(numerator: int, unit: int)
    requires unit > 0, i128::MIN <= numerator <= i128::MAX,
    ensures i128::MIN <= numerator / unit <= i128::MAX,
{
    let (low, high) = (i128::MIN as int, i128::MAX + 1);
    floor_bounds(numerator, unit, low);
    floor_bounds(numerator, unit, high);
    assert(low * unit <= low && high <= high * unit) by (nonlinear_arith)
        requires unit >= 1, low < 0, high > 0;
}

/// Relate a floored quotient to its numerator at one threshold.
proof fn floor_bounds(numerator: int, unit: int, threshold: int)
    requires unit > 0,
    ensures
        (numerator / unit) * unit <= numerator < (numerator / unit + 1) * unit,
        numerator / unit >= threshold <==> numerator >= threshold * unit,
{
    let q = numerator / unit;
    let r = numerator % unit;
    assert(numerator == q * unit + r && 0 <= r < unit) by (nonlinear_arith)
        requires unit > 0, q == numerator / unit, r == numerator % unit;
    assert((q + 1) * unit == q * unit + unit) by (nonlinear_arith);
    assert(q >= threshold ==> q * unit >= threshold * unit) by (nonlinear_arith)
        requires unit > 0;
    assert(q < threshold ==> (q + 1) * unit <= threshold * unit) by (nonlinear_arith)
        requires unit > 0;
}

}
