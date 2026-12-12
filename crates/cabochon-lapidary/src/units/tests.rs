//! Verify each conversion against wider arithmetic and cross-unit examples.

#![cfg(test)]

use proptest::prelude::*;
use rstest::rstest;

use super::{
    Emu,
    LengthOutOfRange,
    LengthParseError,
    parse::{MAX_FRACTION_DIGITS, UNIT_SCALES},
};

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
        prop_assert_eq!(length.to_emu(), value, "raw coordinate must round-trip");
        prop_assert_eq!(
            Emu::parse(&length.to_string()),
            Ok(length),
            "canonical EMU text must parse"
        );
    }
}

/// Exact decimal interchange scales, independent of the parser's unit table.
const DECIMAL_UNITS: [(&str, i128); 5] = [
    ("pt", 12_700),
    ("mm", 36_000),
    ("in", 914_400),
    ("px", 9_525),
    ("emu", 1),
];

/// Compute a signed decimal result with rational arithmetic.
///
/// For example, `decimal_parse_oracle(false, 1, &[5], ("pt", 12_700))`
/// returns `Ok(19_050)` because 1.5 points is 19,050 EMU.
fn decimal_parse_oracle(
    negative: bool,
    integer: i128,
    fraction: &[u8],
    (suffix, scale): (&str, i128),
) -> Result<i128, LengthParseError> {
    if suffix == "emu" && !fraction.is_empty() {
        return Err(LengthParseError::InvalidSyntax);
    }

    let whole_units = integer * scale;
    if whole_units > i128::from(Emu::LIMIT) {
        return Err(LengthParseError::LengthOutOfRange(LengthOutOfRange));
    }

    let (fraction_numerator, denominator) = fraction
        .iter()
        .fold((0_i128, 1_i128), |(numerator, denominator), digit| {
            (numerator * 10 + i128::from(*digit), denominator * 10)
        });
    let exact_numerator = (integer * denominator + fraction_numerator) * scale;
    if exact_numerator.rem_euclid(denominator) != 0 {
        return Err(LengthParseError::InexactLength);
    }

    let total = exact_numerator.div_euclid(denominator);
    if total > i128::from(Emu::LIMIT) {
        return Err(LengthParseError::LengthOutOfRange(LengthOutOfRange));
    }
    let signed_total = if negative { -total } else { total };
    Ok(signed_total)
}

proptest! {
    #[test]
    fn decimal_lengths_match_rational_oracle(
        unit in prop::sample::select(&DECIMAL_UNITS[..]),
        negative in any::<bool>(),
        integer_seed in any::<u64>(),
        boundary_offset in -2_i64..=2,
        integer_mode in 0_u8..3,
        fraction in prop_oneof![
            Just(Vec::<u8>::new()),
            Just(vec![0]),
            Just(vec![1, 2, 3, 4, 5, 0]),
            Just(vec![1, 2, 3, 4, 5, 6]),
            prop::collection::vec(0_u8..10, 0..=6),
        ],
    ) {
        let (suffix, scale) = unit;
        let whole_limit = i128::from(Emu::LIMIT).div_euclid(scale);
        let integer = match integer_mode {
            0 => i128::from(integer_seed).rem_euclid(10_000),
            1 => whole_limit + i128::from(boundary_offset),
            _ => i128::from(integer_seed).rem_euclid(i128::from(Emu::LIMIT) + 3),
        };
        let fraction_text = fraction
            .iter()
            .map(|digit| char::from(b'0' + *digit))
            .collect::<String>();
        let sign = if negative { "-" } else { "" };
        let decimal_point = if fraction.is_empty() { "" } else { "." };
        let input = format!("{sign}{integer}{decimal_point}{fraction_text}{suffix}");
        let expected = decimal_parse_oracle(negative, integer, &fraction, (suffix, scale));

        prop_assert_eq!(
            Emu::parse(&input).map(|length| i128::from(length.to_emu())),
            expected,
            "decimal parser disagrees with rational oracle for {}",
            input
        );
    }
}

proptest! {
    #[test]
    fn whole_unit_text_round_trips(
        unit in prop::sample::select(&DECIMAL_UNITS[..]),
        unit_seed in any::<i128>(),
    ) {
        let (suffix, scale) = unit;
        let unit_limit = i128::from(Emu::LIMIT).div_euclid(scale);
        let whole_units = unit_seed.rem_euclid(2 * unit_limit + 1) - unit_limit;
        let expected = whole_units * scale;
        let input = format!("{whole_units}{suffix}");

        prop_assert_eq!(
            Emu::parse(&input).map(|length| i128::from(length.to_emu())),
            Ok(expected),
            "whole-unit text must round-trip for {}",
            input
        );
    }
}

#[rstest]
fn unit_scales_bound_fraction_digits() {
    // A sixth decimal place contributes both 2^6 and 5^6 to its denominator.
    // Positive remainders prove each parser scale has fewer than six factors
    // of both primes, which supports the exactness bound in fractional_units.
    assert_eq!(
        MAX_FRACTION_DIGITS, 5,
        "the exactness bound must match the checked sixth-place factors"
    );
    let two_power = 2_i64.pow(6);
    let five_power = 5_i64.pow(6);

    for (suffix, scale) in UNIT_SCALES {
        assert!(
            scale > 0,
            "parser scale {suffix} must be positive, got {scale}"
        );
        let remainder_two = scale.rem_euclid(two_power);
        let remainder_five = scale.rem_euclid(five_power);
        assert!(
            remainder_two > 0,
            "scale {suffix} has remainder {remainder_two} modulo 2^6, expected nonzero"
        );
        assert!(
            remainder_five > 0,
            "scale {suffix} has remainder {remainder_five} modulo 5^6, expected nonzero"
        );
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
