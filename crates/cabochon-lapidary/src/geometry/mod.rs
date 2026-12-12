//! Half-open lattice geometry and checked affine transforms.

mod compose;
use crate::{Emu, LengthOutOfRange};

#[cfg(kani)]
mod kani;
mod tests;

/// A coordinate escaped the scene domain or an interval was empty.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
#[error("geometry lies outside the representable scene domain")]
pub struct GeometryOutOfRange;

impl From<LengthOutOfRange> for GeometryOutOfRange {
    fn from(_: LengthOutOfRange) -> Self { Self }
}

/// A location in physical scene coordinates.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Point {
    /// Horizontal coordinate, increasing to the right.
    pub x: Emu,
    /// Vertical coordinate, increasing downwards.
    pub y: Emu,
}

impl Point {
    /// The common zero of both axes.
    pub const ORIGIN: Self = Self {
        x: Emu::ZERO,
        y: Emu::ZERO,
    };

    /// Advance both coordinates by one EMU, e.g. to make a maximum exclusive.
    pub(crate) fn offset(self, amount: i64) -> Result<Self, GeometryOutOfRange> {
        Ok(Self {
            x: Emu::from_emu(self.x.to_emu() + amount)?,
            y: Emu::from_emu(self.y.to_emu() + amount)?,
        })
    }
}

/// A non-empty rectangle with inclusive minimum and exclusive maximum.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Rect {
    /// First included lattice point.
    min: Point,
    /// First excluded position on each axis.
    max: Point,
}

impl Rect {
    /// Construct a rectangle from its upper left and exclusive lower right.
    ///
    /// # Errors
    ///
    /// An empty or inverted axis cannot define a non-empty rectangle.
    ///
    /// # Examples
    ///
    /// ```
    /// use cabochon_lapidary::{Emu, Point, Rect};
    /// let side = Emu::from_points(1)?;
    /// let end = Point { x: side, y: side };
    /// let rect = Rect::new(Point::ORIGIN, end)?;
    /// assert!(
    ///     rect.contains(rect.min()),
    ///     "minimum belongs to the rectangle"
    /// );
    /// assert!(!rect.contains(rect.max()), "maximum is exclusive");
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub const fn new(min: Point, max: Point) -> Result<Self, GeometryOutOfRange> {
        if min.x.to_emu() >= max.x.to_emu() || min.y.to_emu() >= max.y.to_emu() {
            Err(GeometryOutOfRange)
        } else {
            Ok(Self { min, max })
        }
    }

    /// Return the first included point, as in [`Self::new`].
    #[must_use]
    pub const fn min(self) -> Point { self.min }

    /// Return both exclusive limits, as in [`Self::new`].
    #[must_use]
    pub const fn max(self) -> Point { self.max }

    /// Test membership. Adjacent rectangles share no points at their seam.
    /// See [`Self::new`] for an example.
    #[must_use]
    pub fn contains(self, point: Point) -> bool {
        (self.min.x..self.max.x).contains(&point.x) && (self.min.y..self.max.y).contains(&point.y)
    }
}

/// Signed 16.16 linear coefficient. Every bit pattern is valid.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Fixed16(i32);

impl Fixed16 {
    /// Unit scaling.
    pub const ONE: Self = Self(65_536);
    /// A zero contribution to an output axis.
    pub const ZERO: Self = Self(0);

    /// Interpret raw bits, e.g. 32,768 for one half.
    #[must_use]
    pub const fn from_bits(bits: i32) -> Self { Self(bits) }

    /// Recover the coefficient bits, e.g. 65,536 for [`Self::ONE`].
    #[must_use]
    pub const fn to_bits(self) -> i32 { self.0 }

    /// Retain fractional bits for a later sum, e.g. the two terms of a shear.
    fn product(self, length: Emu) -> i128 { i128::from(self.0) * i128::from(length.to_emu()) }

    /// Scale and floor a length. The wide result can exceed scene limits.
    ///
    /// # Examples
    ///
    /// ```
    /// use cabochon_lapidary::{Emu, Fixed16};
    /// let half = Fixed16::from_bits(32_768);
    /// assert_eq!(half.apply(Emu::from_emu(-1)?), -1, "floor negative halves");
    /// # Ok::<(), cabochon_lapidary::LengthOutOfRange>(())
    /// ```
    #[must_use]
    pub fn apply(self, length: Emu) -> i128 { self.product(length) >> 16 }
}

/// An affine transformation with a 16.16 linear part and exact translation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Transform {
    /// Horizontal contribution of x.
    pub xx: Fixed16,
    /// Horizontal contribution of y.
    pub xy: Fixed16,
    /// Vertical contribution of x.
    pub yx: Fixed16,
    /// Vertical contribution of y.
    pub yy: Fixed16,
    /// Horizontal translation.
    pub tx: Emu,
    /// Vertical translation.
    pub ty: Emu,
}

/// Resolve one row, flooring only after summing both fractional products.
/// Two half-unit contributions must yield one full unit.
fn axis(a: Fixed16, b: Fixed16, shift: Emu, p: Point) -> Result<Emu, GeometryOutOfRange> {
    let integral = (a.product(p.x) + b.product(p.y)) >> 16;
    let raw =
        i64::try_from(integral + i128::from(shift.to_emu())).map_err(|_| GeometryOutOfRange)?;
    Ok(Emu::from_emu(raw)?)
}

impl Transform {
    /// Preserve every point.
    pub const IDENTITY: Self = Self {
        xx: Fixed16::ONE,
        xy: Fixed16::ZERO,
        yx: Fixed16::ZERO,
        yy: Fixed16::ONE,
        tx: Emu::ZERO,
        ty: Emu::ZERO,
    };

    /// Round only the upper edge of each axis-aligned clip outwards.
    /// A half-unit strip starting at zero still contains column zero.
    pub(crate) fn clip_corner(self, point: Point, rect: Rect) -> Result<Point, GeometryOutOfRange> {
        let mut mapped = self.apply(point)?;
        let aligned = self.xy == Fixed16::ZERO && self.yx == Fixed16::ZERO;
        let swapped = self.xx == Fixed16::ZERO && self.yy == Fixed16::ZERO;
        let upper = |c: Fixed16, high: bool| {
            if high {
                c.to_bits() > 0
            } else {
                c.to_bits() < 0
            }
        };
        if aligned || swapped {
            let raise = |value: Emu, a: Fixed16, b: Fixed16| {
                let is_max = upper(a, point.x == rect.max.x) || upper(b, point.y == rect.max.y);
                let fraction = (a.product(point.x) + b.product(point.y)) & 0xffff;
                Emu::from_emu(value.to_emu() + i64::from(is_max && fraction != 0))
            };
            mapped.x = raise(mapped.x, self.xx, self.xy)?;
            mapped.y = raise(mapped.y, self.yx, self.yy)?;
        }
        Ok(mapped)
    }

    /// Map a point onto the integer lattice.
    ///
    /// # Errors
    ///
    /// Returns [`GeometryOutOfRange`] if either output exceeds the scene domain.
    ///
    /// # Examples
    ///
    /// ```
    /// use cabochon_lapidary::{Point, Transform};
    /// assert_eq!(
    ///     Transform::IDENTITY.apply(Point::ORIGIN),
    ///     Ok(Point::ORIGIN),
    ///     "origin moved"
    /// );
    /// ```
    pub fn apply(self, point: Point) -> Result<Point, GeometryOutOfRange> {
        Ok(Point {
            x: axis(self.xx, self.xy, self.tx, point)?,
            y: axis(self.yx, self.yy, self.ty, point)?,
        })
    }

    /// Enclose every exact image of an included lattice point.
    ///
    /// # Errors
    ///
    /// Rejects unrepresentable images and exclusive edges.
    ///
    /// # Examples
    ///
    /// ```
    /// use cabochon_lapidary::{Emu, Point, Rect, Transform};
    /// let side = Emu::from_inches(1)?;
    /// let rect = Rect::new(Point::ORIGIN, Point { x: side, y: side })?;
    /// assert_eq!(
    ///     Transform::IDENTITY.transform_bounds(rect),
    ///     Ok(rect),
    ///     "bounds changed"
    /// );
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn transform_bounds(self, rect: Rect) -> Result<Rect, GeometryOutOfRange> {
        let first = rect.min;
        let last = rect.max.offset(-1)?;
        let mut low = self.apply(first)?;
        let mut high = low;
        // Each axis is monotone in either input separately. Opposing signs
        // put extrema at the off-diagonal corners.
        for corner in [
            Point {
                x: first.x,
                y: last.y,
            },
            Point {
                x: last.x,
                y: first.y,
            },
            last,
        ] {
            let p = self.apply(corner)?;
            low.x = low.x.min(p.x);
            low.y = low.y.min(p.y);
            high.x = high.x.max(p.x);
            high.y = high.y.max(p.y);
        }
        Rect::new(low, high.offset(1)?)
    }
}
