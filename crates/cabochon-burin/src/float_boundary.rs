//! Convert normalized shaping coordinates to checked physical positions.

use cabochon_lapidary::{Emu, TextLayoutError};

/// Shape at a fixed em size so that coordinate range never selects a different font.
pub(crate) const EM: f32 = 1024.0;

/// Accumulate advances in double precision before rounding once per position.
#[expect(
    clippy::float_arithmetic,
    reason = "The pen combines intrinsic Parley advances before conversion to EMU"
)]
pub(crate) fn advance(pen: f64, delta: f32) -> f64 { pen + f64::from(delta) }

/// Convert an offset, e.g. half an em at ten points is five points.
#[expect(
    clippy::float_arithmetic,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    reason = "All EMU integers fit in f64. The rounded value passes the EMU check."
)]
pub(crate) fn physical(value: f64, size: Emu) -> Result<Emu, TextLayoutError> {
    let scaled = value * size.to_emu() as f64 / f64::from(EM);
    if !scaled.is_finite() {
        return Err(TextLayoutError::OutOfRange);
    }
    Emu::from_emu(scaled.round_ties_even() as i64).map_err(|_| TextLayoutError::OutOfRange)
}

#[cfg(test)]
mod tests {
    //! Cover the domain edges and independently check integer half units.
    use rstest::rstest;

    use super::{Emu, TextLayoutError, physical};

    #[rstest]
    #[case(f32::NAN)]
    #[case(f32::INFINITY)]
    #[case(f32::NEG_INFINITY)]
    #[case(f32::MAX)]
    #[case(-f32::MAX)]
    fn reject_unrepresentable(#[case] value: f32) {
        assert_eq!(
            physical(f64::from(value), Emu::from(1024)),
            Err(TextLayoutError::OutOfRange),
            "unexpected acceptance of {value}"
        );
    }

    #[rstest]
    #[case(0., 0)]
    #[case(f32::from_bits(1), 0)]
    #[case(0.5, 0)]
    #[case(1.5, 2)]
    #[case(-2.5,-2)]
    #[case(f32::from_bits(174 << 23), Emu::LIMIT)]
    fn nearest_even(#[case] value: f32, #[case] expected: i64) {
        assert_eq!(
            physical(f64::from(value), Emu::from(1024)).map(Emu::to_emu),
            Ok(expected),
            "unexpected rounding of {value}"
        );
    }

    proptest::proptest! {
        #[test]
        fn round_half_units(value in proptest::num::i32::ANY){
            let lower=value.div_euclid(2);
            let expected=lower+(lower & value & 1);
            proptest::prop_assert_eq!(physical(f64::from(value),Emu::from(512)),Ok(Emu::from(expected)),"wrong nearest even integer");
        }
    }
}
