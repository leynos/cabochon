//! Check each constructor across every signed machine input.

use super::{Emu, LengthOutOfRange};

/// The largest whole count is the floor of the limit divided by the scale.
/// For example, an inch above that count must fail before multiplication.
fn check_scale(raw: i64, scale: i64, result: Result<Emu, LengthOutOfRange>) {
    let bound = (1_i64 << 47).div_euclid(scale);
    if raw >= -bound && raw <= bound {
        assert_eq!(
            result.map(Emu::to_emu),
            Ok(raw * scale),
            "inexact conversion"
        );
    } else {
        assert!(result.is_err(), "accepted an excessive coordinate");
    }
    kani::cover!(raw == bound && result.is_ok());
    kani::cover!(raw == -bound && result.is_ok());
    kani::cover!(result.is_err());
}

/// Give each constructor its own harness, so that every cover property is
/// reported for that constructor alone.
macro_rules! exact_conversion {
    ($name:ident, $scale:expr, $convert:path) => {
        /// Verify rejection as well as each accepted value.
        #[kani::proof]
        #[kani::solver(z3)]
        fn $name() {
            let raw: i64 = kani::any();
            check_scale(raw, $scale, $convert(raw));
        }
    };
}

exact_conversion!(raw_counts_are_exact, 1, Emu::from_emu);
exact_conversion!(inches_are_exact, 914_400, Emu::from_inches);
exact_conversion!(points_are_exact, 12_700, Emu::from_points);
exact_conversion!(millimetres_are_exact, 36_000, Emu::from_millimetres);
exact_conversion!(
    reference_pixels_are_exact,
    9_525,
    Emu::from_reference_pixels
);
