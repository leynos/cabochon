//! Half-open lattice geometry and checked affine transforms.

mod compose;
pub use crate::kernel::lattice::{Point, Rect};
use crate::{
    Emu,
    LengthOutOfRange,
    kernel::{
        lattice::narrowed,
        transform::{Row, image_bounds},
    },
};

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

impl Rect {
    /// Construct a rectangle from its upper left and exclusive lower right.
    ///
    /// # Parameters
    ///
    /// - `min`: The first included point.
    /// - `max`: The first excluded position on each axis.
    ///
    /// # Returns
    ///
    /// The non-empty half-open rectangle.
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
        match Self::checked(min, max) {
            Some(rect) => Ok(rect),
            None => Err(GeometryOutOfRange),
        }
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
    ///
    /// # Parameters
    ///
    /// - `bits`: The coefficient multiplied by 65,536.
    ///
    /// # Returns
    ///
    /// The coefficient with exactly those bits.
    #[must_use]
    pub const fn from_bits(bits: i32) -> Self { Self(bits) }

    /// Recover the coefficient bits, e.g. 65,536 for [`Self::ONE`].
    ///
    /// # Returns
    ///
    /// The coefficient multiplied by 65,536.
    #[must_use]
    pub const fn to_bits(self) -> i32 { self.0 }

    /// Retain fractional bits for a later sum, e.g. the two terms of a shear.
    fn product(self, length: Emu) -> i128 { i128::from(self.0) * i128::from(length.to_emu()) }

    /// Scale and floor a length. The wide result can exceed scene limits.
    ///
    /// # Parameters
    ///
    /// - `length`: The scene length to scale.
    ///
    /// # Returns
    ///
    /// The product in EMU, rounded towards negative infinity.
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

/// Pair two coefficients with the translation of one output axis.
const fn row(a: Fixed16, b: Fixed16, shift: Emu) -> Row {
    Row {
        a: a.to_bits(),
        b: b.to_bits(),
        shift,
    }
}

/// Resolve one row, flooring only after summing both fractional products.
/// Two half-unit contributions must yield one full unit.
fn axis(row: Row, p: Point) -> Result<Emu, GeometryOutOfRange> {
    narrowed(row.image(p.x, p.y)).ok_or(GeometryOutOfRange)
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

    /// Coefficients of the horizontal output.
    const fn across(self) -> Row { row(self.xx, self.xy, self.tx) }

    /// Coefficients of the vertical output.
    const fn down(self) -> Row { row(self.yx, self.yy, self.ty) }

    /// Round the two clip edges separately so that a shear cannot erase
    /// the width of a strip. For example, x/2 + y on [0, 1) at y = 1
    /// covers column one with an exclusive edge at two.
    pub(crate) fn clip_corner(self, point: Point, rect: Rect) -> Result<Point, GeometryOutOfRange> {
        let edge = |c: Fixed16, value: Emu, high: Emu| {
            let raw = c.product(value);
            let upper = if value == high {
                c.to_bits() > 0
            } else {
                c.to_bits() < 0
            };
            if upper { -((-raw) >> 16) } else { raw >> 16 }
        };
        let row = |a: Fixed16, b: Fixed16, shift: Emu| -> Result<Emu, GeometryOutOfRange> {
            let scaled = edge(a, point.x, rect.max().x) + edge(b, point.y, rect.max().y);
            let translated = scaled + i128::from(shift.to_emu());
            let count = i64::try_from(translated).map_err(|_| GeometryOutOfRange)?;
            Ok(Emu::from_emu(count)?)
        };
        Ok(Point {
            x: row(self.xx, self.xy, self.tx)?,
            y: row(self.yx, self.yy, self.ty)?,
        })
    }

    /// Map a point onto the integer lattice.
    ///
    /// # Parameters
    ///
    /// - `point`: The position in local coordinates.
    ///
    /// # Returns
    ///
    /// The image in outer coordinates. Each axis is floored to one EMU.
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
            x: axis(self.across(), point)?,
            y: axis(self.down(), point)?,
        })
    }

    /// Enclose every exact image of an included lattice point.
    ///
    /// # Parameters
    ///
    /// - `rect`: The rectangle in local coordinates.
    ///
    /// # Returns
    ///
    /// An axis-aligned rectangle in outer coordinates that contains the image.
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
        image_bounds(self.across(), self.down(), rect).ok_or(GeometryOutOfRange)
    }
}
