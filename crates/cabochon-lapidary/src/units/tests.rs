//! Verify each conversion against wider arithmetic and cross-unit examples.

use proptest::prelude::*;
use rstest::rstest;

use super::{Emu, LengthOutOfRange, LengthParseError};

#[rstest]
#[case(Emu::from_emu, 1)]
#[case(Emu::from_inches, 914_400)]
#[case(Emu::from_millimetres, 36_000)]
#[case(Emu::from_points, 12_700)]
#[case(Emu::from_reference_pixels, 9_525)]
fn conversion_limits(
    #[case] convert: fn(i64) -> Result<Emu, LengthOutOfRange>,
    #[case] factor: i64,
) {
    let bound = Emu::LIMIT.div_euclid(factor);
    for value in [
        i64::MIN,
        -bound - 1,
        -bound,
        -1,
        0,
        1,
        bound,
        bound + 1,
        i64::MAX,
    ] {
        let exact = i128::from(value) * i128::from(factor);
        let expected = (exact.abs() <= (1_i128 << 47)).then_some(exact);
        assert_eq!(
            convert(value).ok().map(|e| i128::from(e.to_emu())),
            expected,
            "conversion of {value} at scale {factor} must reject only out-of-domain products"
        );
    }
}

proptest! {
    #[test]
    fn raw_lengths_round_trip(value in -Emu::LIMIT..=Emu::LIMIT) {
        let length = Emu::from_emu(value).expect("generated value is in range");
        prop_assert_eq!(length.to_emu(), value);
        prop_assert_eq!(Emu::parse(&length.to_string()), Ok(length));
    }
}

#[rstest]
#[case("10.5pt", 133_350)]
#[case("-0.03125in", -28_575)]
#[case("+1.000000000mm", 36_000)]
#[case("0.04px", 381)]
#[case("1emu", 1)]
#[case("-140737488355328emu", -Emu::LIMIT)]
fn exact_text(#[case] input: &str, #[case] expected: i64) {
    assert_eq!(
        Emu::parse(input).map(Emu::to_emu),
        Ok(expected),
        "incorrect conversion for {input}"
    );
}

#[rstest]
#[case("0.01px")]
#[case("0.000001in")]
#[case("1.0emu")]
#[case("1.pt")]
#[case("1e2mm")]
#[case("١px")]
#[case("--1in")]
#[case("1px ")]
#[case("140737488355329emu")]
#[case("9223372036854775807mm")]
fn reject_lossy_input(#[case] input: &str) {
    assert!(
        Emu::parse(input).is_err(),
        "invalid length {input} was accepted"
    );
}

/// The last whole point fits with 6,128 EMU to spare. A 0.48 point suffix
/// consumes 6,096 EMU, while 0.49 consumes 6,223. Checking only the whole
/// part would accept both.
#[rstest]
#[case("11081691996.48pt", Ok(Emu::LIMIT - 32))]
#[case("-11081691996.48pt", Ok(-Emu::LIMIT + 32))]
#[case(
    "11081691996.49pt",
    Err(LengthParseError::LengthOutOfRange(LengthOutOfRange))
)]
#[case(
    "-11081691996.49pt",
    Err(LengthParseError::LengthOutOfRange(LengthOutOfRange))
)]
fn fraction_can_cross_the_coordinate_limit(
    #[case] text: &str,
    #[case] expected: Result<i64, LengthParseError>,
) {
    assert_eq!(
        Emu::parse(text).map(Emu::to_emu),
        expected,
        "the full signed length must fit for {text}"
    );
}
