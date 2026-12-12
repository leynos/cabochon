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

/// Convert the signed device grid to exact multiples of 1/256.
#[expect(
    clippy::float_arithmetic,
    reason = "The binary grid has an exact floating representation"
)]
pub(crate) fn device(point: cabochon_lapidary::BackendPoint) -> (f64, f64) {
    (
        f64::from(point.x) * 0.003_906_25,
        f64::from(point.y) * 0.003_906_25,
    )
}

/// Local coordinates use reference pixels before applying the item's matrix.
#[expect(
    clippy::cast_precision_loss,
    clippy::float_arithmetic,
    reason = "The 47-bit coordinate fits in a double before dividing by EMU per pixel"
)]
pub(crate) fn reference(value: Emu) -> f64 { value.to_emu() as f64 / 9525.0 }

/// Clamp the visible coordinate domain before narrowing font coordinates.
#[expect(
    clippy::cast_possible_truncation,
    reason = "Vello glyph coordinates require single precision. Reject offsets outside the \
              backend range."
)]
pub(crate) fn glyph_position(value: Emu) -> Option<f32> {
    let coordinate = reference(value);
    (coordinate.abs() < 65536.0).then_some(coordinate as f32)
}

/// Scale a 16.16 matrix to the requested display resolution.
#[expect(
    clippy::float_arithmetic,
    reason = "Multiply the exact fixed-point linear part by a rational device scale"
)]
pub(crate) fn matrix(
    transform: cabochon_lapidary::Transform,
    scale: cabochon_lapidary::Scale120,
    origin: (f64, f64),
) -> [f64; 6] {
    let axis = |fixed: cabochon_lapidary::Fixed16| {
        f64::from(fixed.to_bits()) * f64::from(scale.steps()) / (65536.0 * 120.0)
    };
    [
        axis(transform.xx),
        axis(transform.yx),
        axis(transform.xy),
        axis(transform.yy),
        origin.0,
        origin.1,
    ]
}

/// Scale pixel samples into their declared local destination.
#[expect(
    clippy::float_arithmetic,
    reason = "PNG dimensions are validated and positive before scaling"
)]
pub(crate) fn image_scale(rect: cabochon_lapidary::Rect, pixels: [u32; 2]) -> [f64; 6] {
    let a = rect.min();
    let b = rect.max();
    let [width, height] = pixels;
    [
        (reference(b.x) - reference(a.x)) / f64::from(width),
        0.0,
        0.0,
        (reference(b.y) - reference(a.y)) / f64::from(height),
        reference(a.x),
        reference(a.y),
    ]
}

/// Convert a positive mitre limit from signed 16.16.
#[expect(
    clippy::float_arithmetic,
    reason = "Convert fixed-point stroke parameter to an exact binary fraction"
)]
pub(crate) fn ratio(value: cabochon_lapidary::Fixed16) -> f64 {
    f64::from(value.to_bits()) / 65536.0
}

/// Normalize 16-bit sRGB channels to the inclusive unit interval.
#[expect(
    clippy::float_arithmetic,
    reason = "The backend expects normalized sRGB samples"
)]
pub(crate) fn channel(value: u16) -> f32 { f32::from(value) / f32::from(u16::MAX) }

/// Convert an exact physical delta within the PDF page domain (1/72 inch).
/// At 14,400 points the single-precision spacing remains below 0.001 pt.
#[expect(
    clippy::float_arithmetic,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    reason = "The checked delta fits exactly in double precision and is bounded before narrowing"
)]
pub(crate) fn points(value: Emu, origin: Emu) -> Option<f32> {
    let delta = value.to_emu() - origin.to_emu();
    let pt = delta as f64 / 12_700.0;
    (pt.abs() <= 14_400.).then_some(pt as f32)
}

/// Preserve 16.16 coefficients exactly or decline the placement.
#[expect(
    clippy::float_arithmetic,
    clippy::cast_precision_loss,
    reason = "Only accept integer numerators within the exact 24-bit range"
)]
pub(crate) fn coefficient(value: cabochon_lapidary::Fixed16) -> Option<f32> {
    let bits = value.to_bits();
    (bits.unsigned_abs() <= 1 << 24).then_some(bits as f32 / 65536.)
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
