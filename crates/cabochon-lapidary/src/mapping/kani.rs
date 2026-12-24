//! Cross-check the verified renderer quotient at its cutoff and at each
//! representative scale, without relying on the Verus specification.

use super::{Emu, PIXEL, quantized};

/// Exhaust a window around the largest accepted page coordinate. One unit is
/// 12,700/256 EMU, so 2^24 units equal 832,307,200 EMU exactly.
#[kani::proof]
fn page_cutoff() {
    const CUTOFF: i64 = 832_307_200;
    let offset: i64 = kani::any();
    kani::assume(offset >= -100 && offset <= 100);
    let Ok(value) = Emu::from_emu(CUTOFF + offset) else {
        return;
    };
    let result = quantized(value, Emu::ZERO, 1, 12_700);
    assert_eq!(result.is_none(), offset >= 0, "wrong positive cutoff");
    kani::cover!(offset == -1 && result == Some(16_777_215));
    kani::cover!(offset == 0 && result.is_none());
}

/// Both outcomes for each scale. Use separate cover sites so each witness
/// appears independently in the solver report.
#[kani::proof]
fn representative_scales() {
    let Ok(end) = Emu::from_emu(Emu::LIMIT) else {
        return;
    };
    let at_origin = |factor, unit| {
        let result = quantized(Emu::ZERO, Emu::ZERO, factor, unit);
        assert_eq!(result, Some(0), "origin quantization must be exact");
        result.is_some()
    };
    let distant = |factor, unit| {
        let result = quantized(end, Emu::ZERO, factor, unit);
        assert!(result.is_none(), "out-of-range endpoint must be rejected");
        result.is_none()
    };
    kani::cover!(at_origin(120, PIXEL));
    kani::cover!(distant(120, PIXEL));
    kani::cover!(at_origin(150, PIXEL));
    kani::cover!(distant(150, PIXEL));
    kani::cover!(at_origin(240, PIXEL));
    kani::cover!(distant(240, PIXEL));
    kani::cover!(at_origin(1, 12_700));
    kani::cover!(distant(1, 12_700));
}
