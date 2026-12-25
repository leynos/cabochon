//! Grammar and value of a decimal length, with the lemmas that relate a
//! digit-by-digit reading to its exact rational value. Verus alone reads this
//! module; it contributes nothing to a Cargo build.

use vstd::prelude::*;

use super::{
    super::lattice::{Emu, LIMIT},
    Fault,
};

verus! {

/// EMU per unit and the byte length of the suffix.
pub open spec fn unit(text: Seq<u8>) -> Option<(int, int)> {
    let n = text.len() as int;
    if n >= 2 && text[n - 2] == 0x70 && text[n - 1] == 0x74 {
        Some((12_700, 2))
    } else if n >= 2 && text[n - 2] == 0x6d && text[n - 1] == 0x6d {
        Some((36_000, 2))
    } else if n >= 2 && text[n - 2] == 0x69 && text[n - 1] == 0x6e {
        Some((914_400, 2))
    } else if n >= 2 && text[n - 2] == 0x70 && text[n - 1] == 0x78 {
        Some((9_525, 2))
    } else if n >= 3 && text[n - 3] == 0x65 && text[n - 2] == 0x6d && text[n - 1] == 0x75 {
        Some((1, 3))
    } else {
        None
    }
}

pub open spec fn is_digit(byte: u8) -> bool {
    0x30 <= byte <= 0x39
}

pub open spec fn digits(text: Seq<u8>) -> bool {
    text.len() > 0 && forall|i: int| 0 <= i < text.len() ==> is_digit(#[trigger] text[i])
}

pub open spec fn numeral(text: Seq<u8>) -> int
    decreases text.len(),
{
    if text.len() == 0 { 0 } else { numeral(text.drop_last()) * 10 + (text.last() - 0x30) }
}

pub open spec fn tens(n: nat) -> int
    decreases n,
{
    if n == 0 { 1 } else { 10 * tens((n - 1) as nat) }
}

/// Position of the first full stop, or the length if there is none.
pub open spec fn point(text: Seq<u8>) -> int
    decreases text.len(),
{
    if text.len() == 0 || text[0] == 0x2e { 0 } else { 1 + point(text.skip(1)) }
}

/// A decimal length split at its sign, decimal point and unit.
pub struct Reading {
    pub negative: bool,
    pub whole: Seq<u8>,
    pub fraction: Seq<u8>,
    pub scale: int,
}

pub open spec fn signed(number: Seq<u8>) -> bool {
    number.len() > 0 && (number[0] == 0x2d || number[0] == 0x2b)
}

/// The accepted grammar: an optional sign, digits, an optional point followed
/// by digits, and a unit. Raw EMU counts have no fractional part.
pub open spec fn reading(text: Seq<u8>) -> Option<Reading> {
    match unit(text) {
        None => None,
        Some((scale, suffix)) => {
            let number = text.take(text.len() - suffix);
            let negative = number.len() > 0 && number[0] == 0x2d;
            let magnitude = if signed(number) { number.skip(1) } else { number };
            let at = point(magnitude);
            let whole = magnitude.take(at);
            if !digits(whole) {
                None
            } else if at == magnitude.len() {
                Some(Reading { negative, whole, fraction: Seq::empty(), scale })
            } else if scale != 1 && digits(magnitude.skip(at + 1)) {
                Some(Reading { negative, whole, fraction: magnitude.skip(at + 1), scale })
            } else {
                None
            }
        },
    }
}

pub open spec fn parts(negative: bool, whole: Seq<u8>, fraction: Seq<u8>, scale: int) -> Reading {
    Reading { negative, whole, fraction, scale }
}

impl Reading {
    /// Denominator of the decimal.
    pub open spec fn denominator(self) -> int {
        tens(self.fraction.len())
    }

    /// Magnitude in EMU, multiplied by the denominator.
    pub open spec fn numerator(self) -> int {
        (numeral(self.whole) * self.denominator() + numeral(self.fraction)) * self.scale
    }
}

/// The verdict on a well-formed length. Both faults can apply to one value, so
/// the order is part of the contract: an excessive whole part is out of range,
/// then a remainder is inexact, then an excessive total is out of range.
pub open spec fn settles(r: Reading, result: Result<Emu, Fault>) -> bool {
    let excessive = numeral(r.whole) * r.scale > LIMIT;
    let exact = r.numerator() % r.denominator() == 0;
    match result {
        Ok(length) => {
            &&& -LIMIT <= length.count() <= LIMIT
            &&& length.count() * r.denominator()
                == if r.negative { -r.numerator() } else { r.numerator() }
        },
        Err(Fault::Inexact) => !excessive && !exact,
        Err(Fault::Range) => excessive || (exact && r.numerator() > LIMIT * r.denominator()),
        Err(Fault::Syntax) => false,
    }
}

/// Exactly the representable readings are accepted, without rounding.
pub open spec fn decodes(text: Seq<u8>, result: Result<Emu, Fault>) -> bool {
    match reading(text) {
        None => result == Err::<Emu, Fault>(Fault::Syntax),
        Some(r) => settles(r, result),
    }
}

/// An accepted length satisfies neither fault.
proof fn accepted_has_no_fault(r: Reading, length: Emu)
    requires
        settles(r, Ok(length)),
        r.scale >= 1,
        numeral(r.fraction) >= 0,
    ensures
        !settles(r, Err(Fault::Inexact)),
        !settles(r, Err(Fault::Range)),
{
    let (w, f, t) = (numeral(r.whole), numeral(r.fraction), r.denominator());
    let size = if r.negative { -length.count() } else { length.count() };
    tens_positive(r.fraction.len());
    assert(r.numerator() == size * t) by (nonlinear_arith)
        requires
            length.count() * t == if r.negative { -r.numerator() } else { r.numerator() },
            size == if r.negative { -length.count() } else { length.count() };
    vstd::arithmetic::div_mod::lemma_mod_multiples_basic(size, t);
    assert(size * t <= LIMIT * t) by (nonlinear_arith) requires size <= LIMIT, t > 0;
    assert(w * r.scale <= size) by (nonlinear_arith)
        requires (w * t + f) * r.scale == size * t, f >= 0, r.scale >= 1, t > 0;
}

/// Every text has at most one verdict, so the contract fixes each fault.
pub proof fn verdict_is_unique(text: Seq<u8>, a: Result<Emu, Fault>, b: Result<Emu, Fault>)
    requires decodes(text, a), decodes(text, b),
    ensures
        match (a, b) {
            (Ok(x), Ok(y)) => x.count() == y.count(),
            (Err(x), Err(y)) => x == y,
            _ => false,
        },
{
    if let Some(r) = reading(text) {
        tens_positive(r.fraction.len());
        prefix_is_smaller(r.fraction, 0);
        match (a, b) {
            (Ok(x), Ok(y)) => {
                let t = r.denominator();
                assert(x.count() == y.count()) by (nonlinear_arith)
                    requires x.count() * t == y.count() * t, t > 0;
            },
            (Ok(x), _) => accepted_has_no_fault(r, x),
            (_, Ok(y)) => accepted_has_no_fault(r, y),
            _ => {},
        }
    }
}

pub proof fn point_bounds(text: Seq<u8>, at: int)
    requires
        0 <= at <= text.len(),
        forall|k: int| 0 <= k < at ==> text[k] != 0x2e,
        at < text.len() ==> text[at] == 0x2e,
    ensures point(text) == at,
    decreases at,
{
    if at > 0 {
        point_bounds(text.skip(1), at - 1);
    }
}

/// Appending further digits never reduces a numeral.
pub proof fn prefix_is_smaller(text: Seq<u8>, n: int)
    requires 0 <= n <= text.len(), forall|i: int| 0 <= i < text.len() ==> is_digit(#[trigger] text[i]),
    ensures 0 <= numeral(text.take(n)) <= numeral(text),
    decreases text.len(),
{
    if n < text.len() {
        assert(is_digit(text[text.len() - 1]));
        assert(text.drop_last().take(n) == text.take(n));
        prefix_is_smaller(text.drop_last(), n);
    } else {
        assert(text.take(n) == text);
        if n > 0 {
            assert(is_digit(text[n - 1]));
            assert(text.drop_last().take(n - 1) == text.drop_last());
            prefix_is_smaller(text.drop_last(), n - 1);
        }
    }
}

pub proof fn tens_positive(n: nat)
    ensures tens(n) > 0,
    decreases n,
{
    if n > 0 {
        tens_positive((n - 1) as nat);
    }
}

/// Split a numeral into its leading digits and a remaining tail.
pub proof fn numeral_splits(text: Seq<u8>, n: int)
    requires 0 <= n <= text.len(),
    ensures
        numeral(text)
            == numeral(text.take(n)) * tens((text.len() - n) as nat) + numeral(text.skip(n)),
    decreases text.len(),
{
    if n < text.len() {
        let rest = text.drop_last();
        numeral_splits(rest, n);
        assert(rest.take(n) == text.take(n));
        assert(rest.skip(n) == text.skip(n).drop_last());
        let (a, t, b) = (numeral(text.take(n)), tens((rest.len() - n) as nat), numeral(rest.skip(n)));
        assert((a * t + b) * 10 == a * (10 * t) + b * 10) by (nonlinear_arith);
    } else {
        assert(text.take(n) == text);
        assert(text.skip(n).len() == 0);
        assert(tens(0) == 1);
    }
}

/// Once a trailing group of digits fails to divide evenly, no leading digits
/// can repair it.
pub proof fn tail_decides(text: Seq<u8>, n: int, scale: int)
    requires
        0 <= n <= text.len(),
        (numeral(text.skip(n)) * scale) % tens((text.len() - n) as nat) != 0,
    ensures (numeral(text) * scale) % tens(text.len()) != 0,
{
    let low = tens((text.len() - n) as nat);
    let high = tens(n as nat);
    tens_positive((text.len() - n) as nat);
    tens_positive(text.len());
    tens_add(n as nat, (text.len() - n) as nat);
    numeral_splits(text, n);
    if (numeral(text) * scale) % tens(text.len()) == 0 {
        let q = (numeral(text) * scale) / tens(text.len());
        let (a, b) = (numeral(text.take(n)), numeral(text.skip(n)));
        assert(numeral(text) * scale == q * tens(text.len())) by (nonlinear_arith)
            requires
                (numeral(text) * scale) % tens(text.len()) == 0,
                q == (numeral(text) * scale) / tens(text.len()),
                tens(text.len()) > 0;
        assert(b * scale == (q * high - a * scale) * low) by (nonlinear_arith)
            requires (a * low + b) * scale == q * (high * low);
        vstd::arithmetic::div_mod::lemma_mod_multiples_basic(q * high - a * scale, low);
    }
}

pub proof fn tens_add(a: nat, b: nat)
    ensures tens(a + b) == tens(a) * tens(b),
    decreases a,
{
    if a > 0 {
        tens_add((a - 1) as nat, b);
        assert(10 * (tens((a - 1) as nat) * tens(b)) == (10 * tens((a - 1) as nat)) * tens(b))
            by (nonlinear_arith);
    } else {
        assert(tens(0) == 1);
    }
}

}
