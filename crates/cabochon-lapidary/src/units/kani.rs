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

/// Verify rejection as well as each accepted value.
#[kani::proof]
#[kani::solver(z3)]
fn conversions_are_exact() {
    let raw: i64 = kani::any();
    check_scale(raw, 1, Emu::from_emu(raw));
    check_scale(raw, 914_400, Emu::from_inches(raw));
    check_scale(raw, 12_700, Emu::from_points(raw));
    check_scale(raw, 36_000, Emu::from_millimetres(raw));
    check_scale(raw, 9_525, Emu::from_reference_pixels(raw));
}
