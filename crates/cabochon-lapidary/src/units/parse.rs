//! Decimal interchange for physical lengths without floating-point rounding.

use std::fmt;

use super::{Emu, LengthOutOfRange};

/// Maximum significant decimal places supported by the exact scale factors.
pub(super) const MAX_FRACTION_DIGITS: usize = 5;

/// Supported interchange suffixes and their exact EMU scales.
pub(super) const UNIT_SCALES: [(&str, i64); 5] = [
    ("pt", 12_700),
    ("mm", 36_000),
    ("in", 914_400),
    ("px", 9_525),
    ("emu", 1),
];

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
        let (number, scale) = split_unit(text)?;
        let magnitude = number.strip_prefix(['-', '+']).unwrap_or(number);
        let (whole, fraction) = match magnitude.split_once('.') {
            Some((integer, decimal)) if scale != 1 && digits(decimal) => (integer, decimal),
            Some(_) => return Err(LengthParseError::InvalidSyntax),
            None => (magnitude, ""),
        };
        if !digits(whole) {
            return Err(LengthParseError::InvalidSyntax);
        }
        let integer = whole.parse::<i64>().map_err(|_| LengthOutOfRange)?;
        let base = Self::scaled(integer, scale)?.to_emu();
        let raw = base + fractional_units(fraction, scale)?;
        Ok(Self::from_emu(if number.starts_with('-') {
            -raw
        } else {
            raw
        })?)
    }
}

/// Identify the suffix before parsing, so "1emu" uses the integer grammar.
fn split_unit(text: &str) -> Result<(&str, i64), LengthParseError> {
    UNIT_SCALES
        .iter()
        .find_map(|(suffix, scale)| text.strip_suffix(*suffix).map(|value| (value, *scale)))
        .ok_or(LengthParseError::InvalidSyntax)
}

/// Require at least one ASCII digit, so a bare sign cannot denote zero.
fn digits(text: &str) -> bool { !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit()) }

/// Convert the fractional digits exactly, e.g. "5" at 12,700 gives 6,350.
fn fractional_units(text: &str, scale: i64) -> Result<i64, LengthParseError> {
    let significant = text.trim_end_matches('0');
    // `tests::unit_scales_bound_fraction_digits` checks the actual parser
    // scales modulo 2^6 and 5^6. For a longer decimal, its denominator leaves
    // at least one factor of each after scaling. The trimmed numerator ends
    // in a nonzero digit, so it cannot cancel both factors of ten.
    if significant.len() > MAX_FRACTION_DIGITS {
        return Err(LengthParseError::InexactLength);
    }
    let (numerator, denominator) = significant.bytes().fold((0_i64, 1_i64), |(n, d), byte| {
        (n * 10 + i64::from(byte - b'0'), d * 10)
    });
    let product = numerator * scale;
    if product.rem_euclid(denominator) != 0 {
        return Err(LengthParseError::InexactLength);
    }
    Ok(product.div_euclid(denominator))
}
