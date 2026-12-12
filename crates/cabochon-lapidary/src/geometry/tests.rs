//! Check the complete coefficient range against Euclidean division.

#![cfg(test)]

use proptest::prelude::*;
use rstest::rstest;

use super::{Emu, Fixed16};

#[rstest]
#[case(32_768, -1, -1)]
#[case(-32_768, 1, -1)]
#[case(-32_768, -1, 0)]
#[case(i32::MIN, Emu::LIMIT, -(1_i128 << 62))]
#[case(i32::MIN, -Emu::LIMIT, 1_i128 << 62)]
fn signed_floor(#[case] bits: i32, #[case] raw: i64, #[case] expected: i128) {
    let length = Emu::from_emu(raw).expect("fixture uses a representable coordinate");
    let coefficient = Fixed16::from_bits(bits);
    assert_eq!(coefficient.to_bits(), bits, "coefficient lost bits");
    assert_eq!(
        coefficient.apply(length),
        expected,
        "incorrect scaling for {bits} times {raw}"
    );
}

proptest! {
    #[test]
    fn scaling_floors_instead_of_truncating(bits in any::<i32>(), raw in -Emu::LIMIT..=Emu::LIMIT) {
        let length = Emu::from_emu(raw).expect("generated length is valid");
        let expected = (i128::from(raw) * i128::from(bits)).div_euclid(65_536);
        prop_assert_eq!(Fixed16::from_bits(bits).apply(length), expected);
    }
}
