//! Verify the wide product and the renderer cutoff independently.

use super::{DENOMINATOR, Emu, backend_axis, narrow, numerator};

/// The narrowing proof covers even quotient values unreachable from a page.
#[kani::proof]
#[kani::solver(z3)]
fn exact_renderer_interval() {
    let units: i128 = kani::any();
    let result = narrow(units);
    assert_eq!(
        result.is_ok(),
        (-16_777_215..=16_777_215).contains(&units),
        "incorrect renderer interval"
    );
    if let Ok(value) = result {
        assert_eq!(i128::from(value), units, "lossy narrowing");
    }
    kani::cover!(units == -16_777_215 && result.is_ok());
    kani::cover!(units == 16_777_216 && result.is_err());
}

/// Compare the production displacement with subtraction after widening.
fn check_product(value: Emu, origin: Emu, factor: u32) {
    let delta = i128::from(value.to_emu() - origin.to_emu());
    assert_eq!(
        delta,
        i128::from(value.to_emu()) - i128::from(origin.to_emu()),
        "displacement overflow"
    );
    let product = numerator(value, origin, factor);
    assert_eq!(
        product,
        delta * i128::from(factor) * 256,
        "incorrect displacement"
    );
}

/// Exercise all scene positions at representative scales. Verus separately
/// bounds the mathematical product across the complete scale interval.
#[kani::proof]
fn physical_numerator() {
    let (Ok(value), Ok(origin)) = (Emu::from_emu(kani::any()), Emu::from_emu(kani::any())) else {
        return;
    };
    check_product(value, origin, 1);
    check_product(value, origin, 120);
    check_product(value, origin, 150);
    check_product(value, origin, 240);
}

/// Check every scale at the largest positive and negative displacements.
#[kani::proof]
#[kani::solver(z3)]
fn extreme_displacements() {
    let (Ok(low), Ok(high)) = (Emu::from_emu(-Emu::LIMIT), Emu::from_emu(Emu::LIMIT)) else {
        return;
    };
    let factor: u32 = kani::any();
    check_product(low, high, factor);
    check_product(high, low, factor);
    kani::cover!(factor == u32::MAX);
}

/// Both outcomes for each scale. Use separate cover sites so each witness
/// appears independently in the solver report.
#[kani::proof]
fn representative_scales() {
    let Ok(end) = Emu::from_emu(Emu::LIMIT) else {
        return;
    };
    let at_origin = |factor, unit| {
        let result = backend_axis(Emu::ZERO, Emu::ZERO, factor, unit);
        assert_eq!(result, Ok(0), "origin quantization must be exact");
        result.is_ok()
    };
    let distant = |factor, unit| {
        let result = backend_axis(end, Emu::ZERO, factor, unit);
        assert!(result.is_err(), "out-of-range endpoint must be rejected");
        result.is_err()
    };
    kani::cover!(at_origin(120, DENOMINATOR));
    kani::cover!(distant(120, DENOMINATOR));
    kani::cover!(at_origin(150, DENOMINATOR));
    kani::cover!(distant(150, DENOMINATOR));
    kani::cover!(at_origin(240, DENOMINATOR));
    kani::cover!(distant(240, DENOMINATOR));
    kani::cover!(at_origin(1, 12_700));
    kani::cover!(distant(1, 12_700));
}
