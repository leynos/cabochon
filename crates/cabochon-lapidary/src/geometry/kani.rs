//! Check signed fixed-point rounding for every coefficient and valid length.

use super::{Emu, Fixed16};

/// Arithmetic right shift must round negative products downwards.
#[kani::proof]
#[kani::solver(z3)]
fn floor_product() {
    let bits: i32 = kani::any();
    let raw: i64 = kani::any();
    if let Ok(length) = Emu::from_emu(raw) {
        let scaled = Fixed16::from_bits(bits).apply(length);
        let exact = i128::from(bits) * i128::from(raw);
        assert!(scaled * 65_536 <= exact, "rounded above product");
        assert!(exact < (scaled + 1) * 65_536, "rounded below floor");
        kani::cover!(bits < 0);
        kani::cover!(bits == 0);
        kani::cover!(bits > 0);
    }
}
