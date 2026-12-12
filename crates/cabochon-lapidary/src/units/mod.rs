//! Exact physical coordinates and conversions.

#[cfg(test)]
mod tests;

#[cfg(kani)]
mod kani;

/// A length outside the scene coordinate domain.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
#[error("length exceeds the scene coordinate limit")]
pub struct LengthOutOfRange;

/// Signed English Metric Units, with 914,400 units per inch.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Emu(i64);

/// All signed 32-bit counts fit the physical domain without rounding.
impl From<i32> for Emu {
    fn from(count: i32) -> Self { Self(i64::from(count)) }
}

impl Emu {
    /// Largest permitted absolute coordinate.
    pub const LIMIT: i64 = 1 << 47;
    /// The origin of a physical axis.
    pub const ZERO: Self = Self(0);

    /// Return the exact coordinate, e.g. one point yields 12,700.
    #[must_use]
    pub const fn to_emu(self) -> i64 { self.0 }

    /// Check a raw coordinate.
    ///
    /// # Errors
    ///
    /// Returns [`LengthOutOfRange`] beyond either inclusive limit.
    ///
    /// # Examples
    ///
    /// ```
    /// use cabochon_lapidary::Emu;
    /// assert!(
    ///     Emu::from_emu(Emu::LIMIT + 1).is_err(),
    ///     "oversize coordinate"
    /// );
    /// ```
    pub const fn from_emu(value: i64) -> Result<Self, LengthOutOfRange> {
        if value < -Self::LIMIT || value > Self::LIMIT {
            Err(LengthOutOfRange)
        } else {
            Ok(Self(value))
        }
    }

    /// Convert using a positive EMU scale, e.g. 36,000 for millimetres.
    const fn scaled(value: i64, factor: i64) -> Result<Self, LengthOutOfRange> {
        // Check in source units so even extreme inputs never overflow.
        let limit = Self::LIMIT.div_euclid(factor);
        if value < -limit || value > limit {
            Err(LengthOutOfRange)
        } else {
            Ok(Self(value * factor))
        }
    }

    /// Convert whole inches to scene coordinates.
    ///
    /// # Errors
    ///
    /// Rejects coordinates outside the scene domain, including overflow.
    ///
    /// # Examples
    ///
    /// ```
    /// use cabochon_lapidary::Emu;
    /// assert_eq!(
    ///     Emu::from_inches(1).map(Emu::to_emu),
    ///     Ok(914_400),
    ///     "unit scale"
    /// );
    /// ```
    pub const fn from_inches(value: i64) -> Result<Self, LengthOutOfRange> {
        Self::scaled(value, 914_400)
    }

    /// Convert whole millimetres to scene coordinates.
    ///
    /// # Errors
    ///
    /// Rejects coordinates outside the scene domain, including overflow.
    ///
    /// # Examples
    ///
    /// ```
    /// use cabochon_lapidary::Emu;
    /// assert_eq!(
    ///     Emu::from_millimetres(1).map(Emu::to_emu),
    ///     Ok(36_000),
    ///     "unit scale"
    /// );
    /// ```
    pub const fn from_millimetres(value: i64) -> Result<Self, LengthOutOfRange> {
        Self::scaled(value, 36_000)
    }

    /// Convert whole points to scene coordinates.
    ///
    /// # Errors
    ///
    /// Rejects coordinates outside the scene domain, including overflow.
    ///
    /// # Examples
    ///
    /// ```
    /// use cabochon_lapidary::Emu;
    /// assert_eq!(
    ///     Emu::from_points(1).map(Emu::to_emu),
    ///     Ok(12_700),
    ///     "unit scale"
    /// );
    /// ```
    pub const fn from_points(value: i64) -> Result<Self, LengthOutOfRange> {
        Self::scaled(value, 12_700)
    }

    /// Convert whole reference pixels to scene coordinates.
    ///
    /// # Errors
    ///
    /// Rejects coordinates outside the scene domain, including overflow.
    ///
    /// # Examples
    ///
    /// ```
    /// use cabochon_lapidary::Emu;
    /// assert_eq!(
    ///     Emu::from_reference_pixels(1).map(Emu::to_emu),
    ///     Ok(9_525),
    ///     "unit scale"
    /// );
    /// ```
    pub const fn from_reference_pixels(value: i64) -> Result<Self, LengthOutOfRange> {
        Self::scaled(value, 9_525)
    }
}

mod parse;
pub use parse::LengthParseError;
