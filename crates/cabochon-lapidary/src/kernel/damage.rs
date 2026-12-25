//! Invalidation between two paint lists with common, disjoint ends.

use vstd::prelude::*;
#[cfg(verus_keep_ghost)]
use vstd::std_specs::cmp::PartialEqSpec;

#[cfg(verus_keep_ghost)]
use super::lattice::Point;
use super::lattice::Rect;

verus! {

/// A paint operation with a conservative extent. Equality must cover every
/// input that can change the operation's ink.
pub trait Painted: PartialEq {
    spec fn extent(&self) -> Option<Rect>;

    /// Extent of the ink, or `None` for an operation without any.
    fn ink(&self) -> (bounds: Option<Rect>)
        ensures bounds == self.extent(),
    ;
}

/// Lengths of the unchanged ends of two paint lists.
#[derive(Clone, Copy)]
pub struct Ends {
    /// Common leading operations.
    pub prefix: usize,
    /// Common trailing operations, disjoint from the prefix in both lists.
    pub suffix: usize,
}

pub open spec fn same<T: Painted>(a: T, b: T) -> bool {
    T::obeys_eq_spec() ==> a.eq_spec(&b)
}

/// The ends are disjoint and pairwise equal.
pub open spec fn aligned<T: Painted>(old: Seq<T>, new: Seq<T>, ends: Ends) -> bool {
    &&& ends.prefix + ends.suffix <= old.len()
    &&& ends.prefix + ends.suffix <= new.len()
    &&& forall|i: int| 0 <= i < ends.prefix ==> same(#[trigger] old[i], new[i])
    &&& forall|i: int| 0 <= i < ends.suffix
        ==> same(#[trigger] old[old.len() - 1 - i], new[new.len() - 1 - i])
}

/// Every extent strictly between the ends appears among the regions.
pub open spec fn listed<T: Painted>(items: Seq<T>, ends: Ends, regions: Seq<Rect>) -> bool {
    forall|i: int| ends.prefix <= i < items.len() - ends.suffix
        ==> match (#[trigger] items[i]).extent() {
            Some(bounds) => regions.contains(bounds),
            None => true,
        }
}

/// The regions account for every difference between the two lists.
pub open spec fn accounts<T: Painted>(old: Seq<T>, new: Seq<T>, regions: Seq<Rect>) -> bool {
    exists|ends: Ends| #[trigger] aligned(old, new, ends)
        && listed(old, ends, regions) && listed(new, ends, regions)
}

/// Longest common prefix, then the longest common suffix of the remainder.
fn common_ends<T: Painted>(old: &[T], new: &[T]) -> (ends: Ends)
    ensures aligned(old@, new@, ends),
{
    let limit = if old.len() < new.len() { old.len() } else { new.len() };
    let mut prefix: usize = 0;
    while prefix < limit
        invariant
            limit <= old@.len(),
            limit <= new@.len(),
            0 <= prefix <= limit,
            forall|i: int| 0 <= i < prefix ==> same(#[trigger] old@[i], new@[i]),
        decreases limit - prefix,
    {
        let (Some(a), Some(b)) = (old.get(prefix), new.get(prefix)) else {
            break;
        };
        if a != b {
            break;
        }
        prefix += 1;
    }
    let mut suffix: usize = 0;
    while suffix < limit - prefix
        invariant
            limit <= old@.len(),
            limit <= new@.len(),
            0 <= prefix <= limit,
            0 <= suffix <= limit - prefix,
            forall|i: int| 0 <= i < prefix ==> same(#[trigger] old@[i], new@[i]),
            forall|i: int| 0 <= i < suffix
                ==> same(#[trigger] old@[old@.len() - 1 - i], new@[new@.len() - 1 - i]),
        decreases limit - prefix - suffix,
    {
        let (Some(a), Some(b)) = (old.get(old.len() - 1 - suffix), new.get(new.len() - 1 - suffix))
        else {
            break;
        };
        if a != b {
            break;
        }
        suffix += 1;
    }
    Ends { prefix, suffix }
}

/// Append the extents strictly between the ends.
fn list_changed<T: Painted>(items: &[T], ends: Ends, regions: &mut Vec<Rect>)
    requires ends.prefix + ends.suffix <= items@.len(),
    ensures
        listed(items@, ends, final(regions)@),
        forall|r: Rect| old(regions)@.contains(r) ==> final(regions)@.contains(r),
{
    let end = items.len() - ends.suffix;
    let mut i = ends.prefix;
    let ghost start = regions@;
    while i < end
        invariant
            end == items@.len() - ends.suffix,
            ends.prefix <= i <= end,
            start.is_prefix_of(regions@),
            forall|k: int| ends.prefix <= k < i ==> match (#[trigger] items@[k]).extent() {
                Some(bounds) => regions@.contains(bounds),
                None => true,
            },
        decreases end - i,
    {
        if let Some(item) = items.get(i) {
            if let Some(bounds) = item.ink() {
                let ghost earlier = regions@;
                regions.push(bounds);
                proof {
                    assert(regions@.last() == bounds);
                    assert forall|r: Rect| earlier.contains(r) implies regions@.contains(r) by {
                        let k = earlier.index_of(r);
                        assert(regions@[k] == r);
                    }
                }
            }
        }
        i += 1;
    }
    proof {
        assert forall|r: Rect| start.contains(r) implies regions@.contains(r) by {
            let k = start.index_of(r);
            assert(regions@[k] == r);
        }
    }
}

/// Regions whose complement paints identically before and after the edit.
pub fn changed_regions<T: Painted>(old: &[T], new: &[T]) -> (regions: Vec<Rect>)
    ensures accounts(old@, new@, regions@),
{
    let ends = common_ends(old, new);
    let mut regions = Vec::new();
    list_changed(old, ends, &mut regions);
    list_changed(new, ends, &mut regions);
    proof { assert(aligned(old@, new@, ends)); }
    regions
}

/// Visible operations at one point, in painting order. `look` describes how an
/// operation appears there: absent, or drawn in a given way.
pub open spec fn painted<T>(items: Seq<T>, look: spec_fn(T) -> Option<int>) -> Seq<int>
    decreases items.len(),
{
    if items.len() == 0 {
        Seq::empty()
    } else {
        match look(items.last()) {
            Some(ink) => painted(items.drop_last(), look).push(ink),
            None => painted(items.drop_last(), look),
        }
    }
}

proof fn invisible_tail<T>(items: Seq<T>, start: int, look: spec_fn(T) -> Option<int>)
    requires
        0 <= start <= items.len(),
        forall|i: int| start <= i < items.len() ==> look(#[trigger] items[i]) is None,
    ensures painted(items, look) == painted(items.take(start), look),
    decreases items.len() - start,
{
    if start < items.len() {
        invisible_tail(items.drop_last(), start, look);
        assert(items.drop_last().take(start) == items.take(start));
    } else {
        assert(items.take(start) == items);
    }
}

proof fn equal_prefix<T>(old: Seq<T>, new: Seq<T>, look: spec_fn(T) -> Option<int>)
    requires
        old.len() == new.len(),
        forall|i: int| 0 <= i < old.len() ==> look(#[trigger] old[i]) == look(new[i]),
    ensures painted(old, look) == painted(new, look),
    decreases old.len(),
{
    if old.len() > 0 {
        assert(old.last() == old[old.len() - 1]);
        assert forall|i: int| 0 <= i < old.drop_last().len()
            implies look(#[trigger] old.drop_last()[i]) == look(new.drop_last()[i]) by {
            assert(old.drop_last()[i] == old[i]);
        }
        equal_prefix(old.drop_last(), new.drop_last(), look);
    }
}

proof fn equal_suffix<T>(old: Seq<T>, new: Seq<T>, n: nat, look: spec_fn(T) -> Option<int>)
    requires
        n <= old.len(),
        n <= new.len(),
        forall|i: int| 0 <= i < n
            ==> look(#[trigger] old[old.len() - 1 - i]) == look(new[new.len() - 1 - i]),
        painted(old.take(old.len() - n), look) == painted(new.take(new.len() - n), look),
    ensures painted(old, look) == painted(new, look),
    decreases n,
{
    if n > 0 {
        let (a, b) = (old.drop_last(), new.drop_last());
        assert(look(old[old.len() - 1 - 0]) == look(new[new.len() - 1 - 0]));
        assert forall|i: int| 0 <= i < n - 1
            implies look(#[trigger] a[a.len() - 1 - i]) == look(b[b.len() - 1 - i]) by {
            assert(a[a.len() - 1 - i] == old[old.len() - 1 - (i + 1)]);
        }
        assert(a.take(a.len() - (n - 1)) == old.take(old.len() - n));
        assert(b.take(b.len() - (n - 1)) == new.take(new.len() - n));
        equal_suffix(a, b, (n - 1) as nat, look);
    } else {
        assert(old.take(old.len() as int) == old);
        assert(new.take(new.len() as int) == new);
    }
}

/// Damage soundness. Outside the regions, both lists draw the same operations
/// in the same order, provided that equal operations look alike and that ink
/// stays inside its extent.
pub proof fn undamaged_points_agree<T: Painted>(
    old: Seq<T>,
    new: Seq<T>,
    regions: Seq<Rect>,
    p: Point,
    look: spec_fn(T) -> Option<int>,
)
    requires
        accounts(old, new, regions),
        T::obeys_eq_spec(),
        forall|a: T, b: T| #[trigger] a.eq_spec(&b) ==> look(a) == look(b),
        forall|a: T| #[trigger] look(a) is Some ==> a.extent() is Some && a.extent()->0.has(p),
        forall|i: int| 0 <= i < regions.len() ==> !(#[trigger] regions[i]).has(p),
    ensures painted(old, look) == painted(new, look),
{
    let ends = choose|ends: Ends| #[trigger] aligned(old, new, ends)
        && listed(old, ends, regions) && listed(new, ends, regions);
    let (n, m) = (old.len() - ends.suffix, new.len() - ends.suffix);
    let (a, b) = (old.take(n), new.take(m));
    let start = ends.prefix as int;
    assert forall|i: int| start <= i < n implies look(#[trigger] a[i]) is None by {
        assert(a[i] == old[i]);
    }
    assert forall|i: int| start <= i < m implies look(#[trigger] b[i]) is None by {
        assert(b[i] == new[i]);
    }
    invisible_tail(a, start, look);
    invisible_tail(b, start, look);
    assert forall|i: int| 0 <= i < start
        implies look(#[trigger] a.take(start)[i]) == look(b.take(start)[i]) by {
        assert(same(old[i], new[i]));
    }
    equal_prefix(a.take(start), b.take(start), look);
    assert forall|i: int| 0 <= i < ends.suffix
        implies look(#[trigger] old[old.len() - 1 - i]) == look(new[new.len() - 1 - i]) by {
        assert(same(old[old.len() - 1 - i], new[new.len() - 1 - i]));
    }
    equal_suffix(old, new, ends.suffix as nat, look);
}

}
