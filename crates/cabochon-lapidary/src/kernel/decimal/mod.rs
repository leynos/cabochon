//! Exact decimal lengths. The proof covers input of any length.

#[cfg(verus_keep_ghost)]
mod grammar;

use vstd::prelude::*;

#[cfg(verus_keep_ghost)]
use self::grammar::*;
use super::lattice::{Emu, LIMIT, narrowed};

verus! {

/// Reason for rejecting the text of a length.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Fault {
    /// Missing digits, unknown unit or invalid decimal syntax.
    Syntax,
    /// The value is not a whole number of EMU.
    Inexact,
    /// The magnitude exceeds the scene limit.
    Range,
}

/// Byte at a distance from the end, starting at one.
fn from_end(text: &[u8], back: usize) -> (byte: Option<u8>)
    requires back > 0,
    ensures
        match byte {
            Some(b) => back <= text@.len() && b == text@[text@.len() - back],
            None => back > text@.len(),
        },
{
    let at = text.len().checked_sub(back)?;
    text.get(at).copied()
}

/// Identify the suffix before parsing, so "1emu" uses the integer grammar.
fn read_unit(text: &[u8]) -> (result: Option<(i64, usize)>)
    ensures
        match result {
            Some((scale, suffix)) => unit(text@) == Some((scale as int, suffix as int))
                && suffix <= text@.len(),
            None => unit(text@) is None,
        },
{
    match (from_end(text, 3), from_end(text, 2), from_end(text, 1)) {
        (_, Some(b'p'), Some(b't')) => Some((12_700, 2)),
        (_, Some(b'm'), Some(b'm')) => Some((36_000, 2)),
        (_, Some(b'i'), Some(b'n')) => Some((914_400, 2)),
        (_, Some(b'p'), Some(b'x')) => Some((9_525, 2)),
        (Some(b'e'), Some(b'm'), Some(b'u')) => Some((1, 3)),
        _ => None,
    }
}

/// Require at least one ASCII digit, so a bare sign cannot denote zero.
fn all_digits(text: &[u8]) -> (valid: bool)
    ensures valid == digits(text@),
{
    let ghost count = text.len();
    let mut i: usize = 0;
    while let Some(byte) = text.get(i)
        invariant
            count == text@.len(),
            0 <= i <= count,
            forall|k: int| 0 <= k < i ==> is_digit(#[trigger] text@[k]),
        ensures i == count,
        decreases count - i,
    {
        if *byte < b'0' || *byte > b'9' {
            assert(!is_digit(text@[i as int]));
            return false;
        }
        i += 1;
    }
    i > 0
}

/// Find the first decimal point, or the end of the text.
fn read_point(text: &[u8]) -> (at: usize)
    ensures at == point(text@), at <= text@.len(),
{
    let ghost count = text.len();
    let mut i: usize = 0;
    while let Some(byte) = text.get(i)
        invariant_except_break
            forall|k: int| 0 <= k < i ==> text@[k] != 0x2e,
        invariant
            count == text@.len(),
            0 <= i <= count,
        ensures
            i <= count,
            forall|k: int| 0 <= k < i ==> text@[k] != 0x2e,
            i < count ==> text@[i as int] == 0x2e,
        decreases count - i,
    {
        if *byte == b'.' {
            break;
        }
        i += 1;
    }
    proof { point_bounds(text@, i as int); }
    i
}

/// Accumulate leading digits, stopping once the count leaves the domain.
fn read_whole(text: &[u8]) -> (result: Option<i64>)
    requires digits(text@),
    ensures
        match result {
            Some(value) => value == numeral(text@) && 0 <= value <= LIMIT,
            None => numeral(text@) > LIMIT,
        },
{
    let ghost count = text.len();
    let mut value: i64 = 0;
    let mut i: usize = 0;
    while let Some(byte) = text.get(i)
        invariant
            count == text@.len(),
            0 <= i <= count,
            digits(text@),
            value == numeral(text@.take(i as int)),
            0 <= value <= LIMIT,
        ensures i == count,
        decreases count - i,
    {
        assert(is_digit(text@[i as int]));
        assert(text@.take(i + 1).drop_last() == text@.take(i as int));
        value = value * 10 + i64::from(*byte - b'0');
        i += 1;
        if value > LIMIT {
            proof { prefix_is_smaller(text@, i as int); }
            return None;
        }
    }
    assert(text@.take(count as int) == text@);
    Some(value)
}

/// Fold the fraction from its last digit. Each step divides by ten, so a
/// remainder at any step shows that the length is not a whole number of EMU.
/// Trailing zeros leave the carry at zero.
fn read_fraction(text: &[u8], scale: i64) -> (result: Option<i64>)
    requires
        forall|i: int| 0 <= i < text@.len() ==> is_digit(#[trigger] text@[i]),
        1 <= scale <= 914_400,
    ensures
        match result {
            Some(units) => {
                &&& units * tens(text@.len()) == numeral(text@) * scale
                &&& 0 <= units <= scale
            },
            None => (numeral(text@) * scale) % tens(text@.len()) != 0,
        },
{
    let mut carry: i64 = 0;
    let mut i = text.len();
    assert(text@.skip(text@.len() as int).len() == 0);
    while i > 0
        invariant
            0 <= i <= text@.len(),
            forall|k: int| 0 <= k < text@.len() ==> is_digit(#[trigger] text@[k]),
            1 <= scale <= 914_400,
            0 <= carry <= scale,
            carry * tens((text@.len() - i) as nat) == numeral(text@.skip(i as int)) * scale,
        decreases i,
    {
        let ghost (n, held) = ((text@.len() - i) as nat, carry);
        i -= 1;
        let Some(byte) = text.get(i) else {
            assert(false);
            return None;
        };
        assert(is_digit(text@[i as int]));
        let digit = i64::from(*byte - b'0');
        assert(0 <= digit * scale <= 9 * scale) by (nonlinear_arith)
            requires 0 <= digit <= 9, 1 <= scale;
        let sum = digit * scale + carry;
        proof {
            let tail = text@.skip(i as int);
            numeral_splits(tail, 1);
            assert(tail.skip(1) == text@.skip(i + 1));
            assert(tail.take(1).drop_last().len() == 0);
            assert(numeral(tail.take(1)) == digit) by { reveal_with_fuel(numeral, 2); }
            let (t, b) = (tens(n), numeral(text@.skip(i + 1)));
            assert(sum * t == (digit * t + b) * scale) by (nonlinear_arith)
                requires sum == digit * scale + held, held * t == b * scale;
            assert(tens(n + 1) == 10 * t);
            tens_positive(n);
        }
        let (Some(units), Some(rest)) = (sum.checked_div_euclid(10), sum.checked_rem_euclid(10))
        else {
            assert(false);
            return None;
        };
        proof {
            let t = tens(n);
            let whole = numeral(text@.skip(i as int)) * scale;
            assert(whole == units * (10 * t) + rest * t) by (nonlinear_arith)
                requires whole == sum * t, sum == units * 10 + rest;
            if rest != 0 {
                assert(0 < rest * t < 10 * t) by (nonlinear_arith)
                    requires 0 < rest < 10, t > 0;
                vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(
                    whole, 10 * t, units as int, rest * t,
                );
                tail_decides(text@, i as int, scale as int);
            } else {
                assert(tens((text@.len() - i) as nat) == 10 * t);
                assert(rest * t == 0) by (nonlinear_arith) requires rest == 0;
            }
        }
        if rest != 0 {
            return None;
        }
        carry = units;
    }
    assert(text@.skip(0) == text@);
    Some(carry)
}

/// Decode a signed decimal length from its UTF-8 text.
pub fn decode(text: &[u8]) -> (result: Result<Emu, Fault>)
    ensures decodes(text@, result),
{
    let Some((scale, suffix)) = read_unit(text) else {
        return Err(Fault::Syntax);
    };
    let Some(number) = text.get(0..text.len() - suffix) else {
        assert(false);
        return Err(Fault::Syntax);
    };
    let (negative, magnitude) = match number.split_first() {
        Some((b'-', rest)) => (true, rest),
        Some((b'+', rest)) => (false, rest),
        _ => (false, number),
    };
    proof {
        assert(number@ == text@.take(text@.len() - suffix));
        if signed(number@) {
            assert(magnitude@ == number@.skip(1));
        } else {
            assert(magnitude@ == number@);
        }
    }
    let at = read_point(magnitude);
    let Some(whole) = magnitude.get(0..at) else {
        assert(false);
        return Err(Fault::Syntax);
    };
    assert(whole@ == magnitude@.take(at as int));
    if !all_digits(whole) {
        return Err(Fault::Syntax);
    }
    let (_, tail) = magnitude.split_at(at);
    let fraction = match tail.split_first() {
        None => tail,
        Some((_, rest)) => {
            assert(rest@ == magnitude@.skip(at + 1));
            if scale == 1 || !all_digits(rest) {
                return Err(Fault::Syntax);
            }
            rest
        },
    };
    assert(reading(text@) == Some(parts(negative, whole@, fraction@, scale as int))) by {
        assert(at == magnitude@.len() ==> fraction@ =~= Seq::<u8>::empty());
    }
    total(negative, whole, fraction, scale)
}

/// Combine the validated parts, checking the magnitude before narrowing.
fn total(negative: bool, whole: &[u8], fraction: &[u8], scale: i64) -> (result: Result<Emu, Fault>)
    requires
        digits(whole@),
        forall|i: int| 0 <= i < fraction@.len() ==> is_digit(#[trigger] fraction@[i]),
        1 <= scale <= 914_400,
    ensures
        ({
        let read = parts(negative, whole@, fraction@, scale as int);
        match result {
            Ok(length) => length.count() * read.denominator()
                == if negative { -read.numerator() } else { read.numerator() },
            Err(Fault::Inexact) => read.numerator() % read.denominator() != 0,
            Err(Fault::Range) => read.numerator() > LIMIT * read.denominator(),
            Err(Fault::Syntax) => false,
        }
        }),
{
    let ghost read = parts(negative, whole@, fraction@, scale as int);
    let ghost (w, f, t, s) =
        (numeral(whole@), numeral(fraction@), tens(fraction@.len()), scale as int);
    proof {
        tens_positive(fraction@.len());
        prefix_is_smaller(fraction@, 0);
        assert(read.numerator() == (w * s) * t + f * s) by (nonlinear_arith)
            requires read.numerator() == (w * t + f) * s;
        assert(f * s >= 0) by (nonlinear_arith) requires f >= 0, s >= 1;
    }
    let Some(count) = read_whole(whole) else {
        assert((w * s) * t + f * s > LIMIT * t) by (nonlinear_arith)
            requires w > LIMIT, s >= 1, t > 0, f * s >= 0;
        return Err(Fault::Range);
    };
    assert(0 <= count * scale <= LIMIT * 914_400) by (nonlinear_arith)
        requires 0 <= count <= LIMIT, 1 <= scale <= 914_400;
    let base = i128::from(count) * i128::from(scale);
    if base > i128::from(LIMIT) {
        assert((w * s) * t + f * s > LIMIT * t) by (nonlinear_arith)
            requires w * s > LIMIT, t > 0, f * s >= 0;
        return Err(Fault::Range);
    }
    let Some(part) = read_fraction(fraction, scale) else {
        proof {
            vstd::arithmetic::div_mod::lemma_mod_multiples_vanish(w * s, f * s, t);
            assert(t * (w * s) == (w * s) * t) by (nonlinear_arith);
        }
        return Err(Fault::Inexact);
    };
    let magnitude = base + i128::from(part);
    proof {
        assert(read.numerator() == magnitude * t) by (nonlinear_arith)
            requires
                read.numerator() == (w * s) * t + f * s,
                part * t == f * s,
                magnitude == w * s + part;
        assert(magnitude > LIMIT ==> magnitude * t > LIMIT * t) by (nonlinear_arith)
            requires t > 0;
        assert((-magnitude) * t == -(magnitude * t)) by (nonlinear_arith);
    }
    narrowed(if negative { -magnitude } else { magnitude }).ok_or(Fault::Range)
}

}
