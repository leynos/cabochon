//! Decimal interchange for physical lengths without floating-point rounding.

use std::fmt;

use super::{Emu, LengthOutOfRange};
use crate::kernel::decimal::{Fault, decode};

/// Distinguish malformed, inexact and excessive coordinates.
#[derive(Debug, Clone, Copy, thiserror::Error, PartialEq, Eq)]
pub enum LengthParseError {
    /// Missing digits, unknown unit or invalid decimal syntax.
    #[error("expected a signed decimal and a physical unit")]
    InvalidSyntax,
    /// A fractional EMU cannot be represented.
    #[error("length is not a whole number of EMU")]
    InexactLength,
    /// The magnitude exceeds the scene limit.
    #[error(transparent)]
    LengthOutOfRange(#[from] LengthOutOfRange),
}

impl fmt::Display for Emu {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "{}emu", self.to_emu()) }
}

impl Emu {
    /// Parse signed decimal points, millimetres, inches, reference pixels or
    /// integer EMU. The suffix is mandatory and case-sensitive.
    ///
    /// # Parameters
    ///
    /// - `text`: The number and its unit suffix, without spaces.
    ///
    /// # Returns
    ///
    /// The exact length in EMU.
    ///
    /// # Errors
    ///
    /// Returns [`LengthParseError`] for invalid syntax, a fractional EMU or a
    /// coordinate outside the scene domain.
    ///
    /// # Examples
    ///
    /// ```
    /// use cabochon_lapidary::Emu;
    /// assert_eq!(
    ///     Emu::parse("0.5in").map(Emu::to_emu),
    ///     Ok(457_200),
    ///     "half inch"
    /// );
    /// ```
    pub fn parse(text: &str) -> Result<Self, LengthParseError> {
        decode(text.as_bytes()).map_err(|fault| match fault {
            Fault::Syntax => LengthParseError::InvalidSyntax,
            Fault::Inexact => LengthParseError::InexactLength,
            Fault::Range => LengthParseError::LengthOutOfRange(LengthOutOfRange),
        })
    }
}
