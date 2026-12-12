//! Verify fixed-point rounding and the lattice bounds of an affine image.
use vstd::prelude::*;

verus! {

/// A linear contribution attains its extremes at the endpoints, even when
/// reflection exchanges their order.
proof fn endpoints(a: int, lo: int, x: int, hi: int)
    requires lo <= x <= hi,
    ensures
        (a * lo <= a * x <= a * hi) || (a * hi <= a * x <= a * lo),
{
    assert((a * lo <= a * x <= a * hi) || (a * hi <= a * x <= a * lo))
        by (nonlinear_arith)
        requires lo <= x <= hi;
}

/// Check one row of the transform. The same argument applies to either axis.
/// Inputs lx, rx, ty and by_last name the included lattice endpoints.
proof fn corner_enclosure(
    a: int, b: int, shift: int,
    lx: int, rx: int, ty: int, by_last: int,
    x: int, y: int, lower: int, upper: int,
)
    requires
        lx <= x <= rx,
        ty <= y <= by_last,
        lower <= (a * lx + b * ty) / 65536 + shift < upper,
        lower <= (a * lx + b * by_last) / 65536 + shift < upper,
        lower <= (a * rx + b * ty) / 65536 + shift < upper,
        lower <= (a * rx + b * by_last) / 65536 + shift < upper,
    ensures
        lower * 65536 <= a * x + b * y + shift * 65536 < upper * 65536,
        lower <= (a * x + b * y) / 65536 + shift < upper,
{
    endpoints(a, lx, x, rx);
    endpoints(b, ty, y, by_last);
}

/// Bound the scaled result and relate the arithmetic shift to floor division.
proof fn shift_bounds(p: i128, q: i128)
    requires
        -302231454903657293676544 <= p <= 302231454903657293676544,
        q == p >> 16,
    ensures
        i64::MIN <= q <= i64::MAX,
        q == p as int / 65536,
{
    assert(i64::MIN <= q <= i64::MAX && q * 65536 <= p < (q + 1) * 65536)
        by (bit_vector)
        requires
            -302231454903657293676544i128 <= p <= 302231454903657293676544i128,
            q == p >> 16i32;
}

fn scale_all(values: &mut [i64], coefficient: i32)
    requires
        forall|i: int| 0 <= i < old(values).len() ==>
            -140737488355328 <= #[trigger] old(values)[i] <= 140737488355328,
    ensures
        final(values).len() == old(values).len(),
        forall|i: int| 0 <= i < final(values).len() ==>
            #[trigger] final(values)[i] == (old(values)[i] as int * coefficient as int) / 65536,
{
    let mut i = 0usize;
    while i < values.len()
        invariant
            forall|k: int| 0 <= k < old(values).len() ==>
                -140737488355328 <= #[trigger] old(values)[k] <= 140737488355328,
            i <= values.len() == old(values).len(),
            forall|j: int| 0 <= j < i ==>
                #[trigger] values[j] == (old(values)[j] as int * coefficient as int) / 65536,
            forall|j: int| i <= j < values.len() ==>
                #[trigger] values[j] == old(values)[j],
        decreases values.len() - i,
    {
        let x = values[i];
        assert(-302231454903657293676544 <= x * coefficient <= 302231454903657293676544)
            by (nonlinear_arith)
            requires -140737488355328 <= x <= 140737488355328,
                     -2147483648 <= coefficient <= 2147483647;
        let product = x as i128 * coefficient as i128;
        let scaled = product >> 16;
        proof { shift_bounds(product, scaled); }
        values[i] = scaled as i64;
        i += 1;
    }
}
}
fn main() {}
