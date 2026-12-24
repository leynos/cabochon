//! Checked scene coordinates. Verus maintains the domain invariant for every
//! value, so geometry kernels need no caller-supplied range conditions.

use vstd::prelude::*;

verus! {

/// Inclusive coordinate magnitude, 2^47.
pub const LIMIT: i64 = 0x8000_0000_0000;

/// Signed English Metric Units, with 914,400 units per inch.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Emu(i64);

impl Emu {
    /// The origin of a physical axis.
    pub exec const ZERO: Self
        ensures Self::ZERO.count() == 0,
    {
        Self(0)
    }

    /// Every constructor establishes the scene domain.
    #[verifier::type_invariant]
    spec fn in_domain(self) -> bool {
        -LIMIT <= self.0 <= LIMIT
    }

    pub closed spec fn count(self) -> int {
        self.0 as int
    }

    /// Return the exact coordinate, e.g. one point yields 12,700.
    ///
    /// # Returns
    ///
    /// The signed count of EMU, within the scene domain.
    #[must_use]
    pub const fn to_emu(self) -> (count: i64)
        ensures
            count == self.count(),
            -LIMIT <= count <= LIMIT,
    {
        proof { use_type_invariant(self); }
        self.0
    }

    /// Accept exactly the coordinates in the scene domain.
    pub(crate) const fn checked(value: i64) -> (result: Option<Self>)
        ensures
            match result {
                Some(length) => length.count() == value && -LIMIT <= value <= LIMIT,
                None => value < -LIMIT || value > LIMIT,
            },
    {
        if value < -LIMIT || value > LIMIT { None } else { Some(Self(value)) }
    }

    /// Every signed 32-bit count lies inside the domain.
    pub(crate) fn widened(count: i32) -> (length: Self)
        ensures length.count() == count,
    {
        Self(i64::from(count))
    }
}

/// Narrow a wide intermediate, rejecting values outside the scene domain.
pub fn narrowed(value: i128) -> (result: Option<Emu>)
    ensures
        match result {
            Some(length) => length.count() == value && -LIMIT <= value <= LIMIT,
            None => value < -LIMIT || value > LIMIT,
        },
{
    let count = i64::try_from(value).ok()?;
    Emu::checked(count)
}

/// A location in physical scene coordinates.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Point {
    /// Horizontal coordinate, increasing to the right.
    pub x: Emu,
    /// Vertical coordinate, increasing downwards.
    pub y: Emu,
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
    /// Neither axis can be empty or inverted.
    #[verifier::type_invariant]
    spec fn is_ordered(self) -> bool {
        self.min.x.count() < self.max.x.count() && self.min.y.count() < self.max.y.count()
    }

    pub closed spec fn low(self) -> Point {
        self.min
    }

    pub closed spec fn high(self) -> Point {
        self.max
    }

    pub open spec fn has(self, p: Point) -> bool {
        self.low().x.count() <= p.x.count() < self.high().x.count()
            && self.low().y.count() <= p.y.count() < self.high().y.count()
    }

    /// Return the first included point, as in [`Self::new`].
    ///
    /// # Returns
    ///
    /// The inclusive minimum on both axes.
    #[must_use]
    pub const fn min(self) -> (p: Point)
        ensures
            p == self.low(),
            p.x.count() < self.high().x.count(),
            p.y.count() < self.high().y.count(),
    {
        proof { use_type_invariant(self); }
        self.min
    }

    /// Return both exclusive limits, as in [`Self::new`].
    ///
    /// # Returns
    ///
    /// The exclusive maximum on both axes.
    #[must_use]
    pub const fn max(self) -> (p: Point)
        ensures
            p == self.high(),
            self.low().x.count() < p.x.count(),
            self.low().y.count() < p.y.count(),
    {
        proof { use_type_invariant(self); }
        self.max
    }

    /// Accept exactly the non-empty rectangles.
    pub(crate) const fn checked(min: Point, max: Point) -> (result: Option<Self>)
        ensures
            match result {
                Some(rect) => rect.low() == min && rect.high() == max
                    && min.x.count() < max.x.count() && min.y.count() < max.y.count(),
                None => min.x.count() >= max.x.count() || min.y.count() >= max.y.count(),
            },
    {
        if min.x.to_emu() >= max.x.to_emu() || min.y.to_emu() >= max.y.to_emu() {
            None
        } else {
            Some(Self { min, max })
        }
    }

    /// Test membership. Adjacent rectangles share no points at their seam.
    /// See [`Self::new`] for an example.
    ///
    /// # Parameters
    ///
    /// - `point`: The position to test, in the rectangle's coordinates.
    ///
    /// # Returns
    ///
    /// `true` if the point is at or after the minimum and before the maximum on both
    /// axes.
    #[must_use]
    pub const fn contains(self, point: Point) -> (inside: bool)
        ensures inside == self.has(point),
    {
        let (x, y) = (point.x.to_emu(), point.y.to_emu());
        self.min.x.to_emu() <= x && x < self.max.x.to_emu()
            && self.min.y.to_emu() <= y && y < self.max.y.to_emu()
    }
}

}
