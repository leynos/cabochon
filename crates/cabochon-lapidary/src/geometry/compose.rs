//! Compose nested group transforms with a single fixed-point reduction per row.

use super::{Fixed16, GeometryOutOfRange, Point, Transform};

/// Two i32 products may overflow their signed 64-bit sum.
fn coefficient(
    a: Fixed16,
    b: Fixed16,
    c: Fixed16,
    d: Fixed16,
) -> Result<Fixed16, GeometryOutOfRange> {
    let product = |x: Fixed16, y: Fixed16| i128::from(x.to_bits()) * i128::from(y.to_bits());
    let scaled = (product(a, c) + product(b, d)) >> 16;
    i32::try_from(scaled)
        .map(Fixed16::from_bits)
        .map_err(|_| GeometryOutOfRange)
}

impl Transform {
    /// Compare the two products without taking an overflowing difference.
    pub(crate) fn is_singular(self) -> bool {
        let bits = |v: Fixed16| i64::from(v.to_bits());
        bits(self.xx) * bits(self.yy) == bits(self.xy) * bits(self.yx)
    }

    /// Apply a child's local transform inside this parent. For example,
    /// `Transform::IDENTITY.compose(child)?` preserves the child's matrix.
    ///
    /// # Parameters
    ///
    /// - `child`: The child's local transform, applied before this one.
    ///
    /// # Returns
    ///
    /// One transform from the child's coordinates to this parent's outer space. Each
    /// coefficient is floored to 16 fractional bits.
    ///
    /// # Errors
    ///
    /// Reject an unrepresentable coefficient, translation or singular result.
    pub fn compose(self, child: Self) -> Result<Self, GeometryOutOfRange> {
        let shift = self.apply(Point {
            x: child.tx,
            y: child.ty,
        })?;
        let result = Self {
            xx: coefficient(self.xx, self.xy, child.xx, child.yx)?,
            xy: coefficient(self.xx, self.xy, child.xy, child.yy)?,
            yx: coefficient(self.yx, self.yy, child.xx, child.yx)?,
            yy: coefficient(self.yx, self.yy, child.xy, child.yy)?,
            tx: shift.x,
            ty: shift.y,
        };
        if result.is_singular() {
            return Err(GeometryOutOfRange);
        }
        Ok(result)
    }
}

/// Upper edge of a continuous painted interval, rounded away from the ink.
fn ceiling(
    a: Fixed16,
    b: Fixed16,
    shift: super::Emu,
    p: Point,
) -> Result<super::Emu, GeometryOutOfRange> {
    let raw = -((-(a.product(p.x) + b.product(p.y))) >> 16) + i128::from(shift.to_emu());
    let count = i64::try_from(raw).map_err(|_| GeometryOutOfRange)?;
    Ok(super::Emu::from_emu(count)?)
}

impl Transform {
    /// Image and glyph ink fill continuous cells. A scale of two maps
    /// [0,1) to [0,2), even though the only source lattice point is zero.
    pub(crate) fn ink_bounds(self, rect: super::Rect) -> Result<super::Rect, GeometryOutOfRange> {
        let a = rect.min();
        let b = rect.max();
        let mut low = self.apply(a)?;
        let mut high = low;
        for p in [a, b, Point { x: a.x, y: b.y }, Point { x: b.x, y: a.y }] {
            let floor = self.apply(p)?;
            low.x = low.x.min(floor.x);
            low.y = low.y.min(floor.y);
            high.x = high.x.max(ceiling(self.xx, self.xy, self.tx, p)?);
            high.y = high.y.max(ceiling(self.yx, self.yy, self.ty, p)?);
        }
        super::Rect::new(low, high)
    }
}
