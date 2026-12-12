//! Prove reverse selection and disjoint-middle invalidation over abstract hits.
use vstd::prelude::*;

verus! {
/// Hit eligibility is independently determined by the polygon and every clip.
spec fn eligible(shape: Seq<bool>, clip:Seq<bool>, i:int)->bool{
    shape[i] && clip[i]
}

spec fn top(shape:Seq<bool>, clip:Seq<bool>, n:nat)->Option<int>
    decreases n
{
    if n==0 {None}
    else if eligible(shape,clip,n-1) {Some(n-1)}
    else {top(shape,clip,(n-1) as nat)}
}

proof fn greatest_hit(shape:Seq<bool>,clip:Seq<bool>,n:nat)
    requires n<=shape.len(), n<=clip.len(),
    ensures
        match top(shape,clip,n) {
            None=>forall|i:int| 0<=i<n ==> !#[trigger] eligible(shape,clip,i),
            Some(k)=>0<=k<n && eligible(shape,clip,k)
                && forall|i:int| k<i<n ==> !#[trigger] eligible(shape,clip,i),
        },
    decreases n
{
    if n>0 && !eligible(shape,clip,n-1) {
        greatest_hit(shape,clip,(n-1) as nat);
    }
}

/// For one query point, each entry records the full paint identity and
/// whether its conservative bounds contain the point.
struct Paint{ key:int, bounded:bool, covers:bool }

spec fn painted(items:Seq<Paint>)->Seq<int>
    decreases items.len()
{
    if items.len()==0 {Seq::empty()}
    else if items.last().covers { painted(items.drop_last()).push(items.last().key) }
    else {painted(items.drop_last())}
}

proof fn outside_middle(pre:Seq<Paint>,mid:Seq<Paint>)
    requires
        forall|i:int| 0<=i<mid.len() ==> !#[trigger] mid[i].bounded,
        forall|i:int| 0<=i<mid.len() ==> (#[trigger] mid[i].covers ==> mid[i].bounded),
    ensures painted(pre+mid)==painted(pre),
    decreases mid.len()
{
    if mid.len()>0{
        assert(!mid[mid.len()-1].covers);
        assert((pre+mid).last()==mid[mid.len()-1]);
        assert((pre+mid).drop_last()==pre+mid.drop_last());
        outside_middle(pre,mid.drop_last());
    } else {
        assert(pre+mid==pre);
    }
}

proof fn same_tail(a:Seq<Paint>,b:Seq<Paint>,tail:Seq<Paint>)
    requires painted(a)==painted(b),
    ensures painted(a+tail)==painted(b+tail),
    decreases tail.len()
{
    if tail.len()>0{
        same_tail(a,b,tail.drop_last());
        assert((a+tail).last()==tail.last());
        assert((b+tail).last()==tail.last());
        assert((a+tail).drop_last()==a+tail.drop_last());
        assert((b+tail).drop_last()==b+tail.drop_last());
    } else {
        assert(a+tail==a);
        assert(b+tail==b);
    }
}

proof fn preserves_order(pre:Seq<Paint>,old:Seq<Paint>,new:Seq<Paint>,tail:Seq<Paint>)
    requires
        forall|i:int| 0<=i<old.len() ==> !#[trigger] old[i].bounded,
        forall|i:int| 0<=i<new.len() ==> !#[trigger] new[i].bounded,
        forall|i:int| 0<=i<old.len() ==> (#[trigger] old[i].covers ==> old[i].bounded),
        forall|i:int| 0<=i<new.len() ==> (#[trigger] new[i].covers ==> new[i].bounded),
    ensures painted(pre+old+tail)==painted(pre+new+tail),
{
    outside_middle(pre,old);
    outside_middle(pre,new);
    same_tail(pre+old,pre+new,tail);
}
}
