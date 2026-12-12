//! Exact half-open winding lemmas for closed polygon prefixes.
use vstd::prelude::*;
verus! {
struct Vertex { x:int,y:int }

spec fn side(v: Vertex, p:Vertex)->int { if v.y<=p.y {1} else {0} }

spec fn crosses(a:Vertex,b:Vertex,p:Vertex)->int {
    let det=(b.x-a.x)*(p.y-a.y)-(p.x-a.x)*(b.y-a.y);
    if a.y <= p.y < b.y && det>0 {1}
    else if b.y <= p.y < a.y && det<0 {-1}
    else {0}
}

proof fn extreme_edge(a:Vertex,b:Vertex,p:Vertex)
    ensures
        a.x > p.x && b.x > p.x ==> crosses(a,b,p)==side(a,p)-side(b,p),
        a.x <= p.x && b.x <= p.x ==> crosses(a,b,p)==0,
{
    let det=(b.x-a.x)*(p.y-a.y)-(p.x-a.x)*(b.y-a.y);
    assert(det==(a.x-p.x)*(b.y-p.y)+(b.x-p.x)*(p.y-a.y)) by(nonlinear_arith) requires det==(b.x-a.x)*(p.y-a.y)-(p.x-a.x)*(b.y-a.y);
    if a.y<=p.y<b.y {
        if a.x>p.x && b.x>p.x {
            assert(det>0) by(nonlinear_arith)
                requires det==(a.x-p.x)*(b.y-p.y)+(b.x-p.x)*(p.y-a.y), a.x>p.x, b.x>p.x, a.y<=p.y<b.y;
        }
        if a.x<=p.x && b.x<=p.x {
            assert(det<=0) by(nonlinear_arith)
                requires det==(a.x-p.x)*(b.y-p.y)+(b.x-p.x)*(p.y-a.y), a.x<=p.x, b.x<=p.x, a.y<=p.y<b.y;
        }
    }
    if b.y<=p.y<a.y {
        if a.x>p.x && b.x>p.x {
            assert(det<0) by(nonlinear_arith)
                requires det==(a.x-p.x)*(b.y-p.y)+(b.x-p.x)*(p.y-a.y), a.x>p.x, b.x>p.x, b.y<=p.y<a.y;
        }
        if a.x<=p.x && b.x<=p.x {
            assert(det>=0) by(nonlinear_arith)
                requires det==(a.x-p.x)*(b.y-p.y)+(b.x-p.x)*(p.y-a.y), a.x<=p.x, b.x<=p.x, b.y<=p.y<a.y;
        }
    }
}
}
verus! {
/// Sum successive edges and close the prefix to vertex zero.
spec fn circuit(poly: Seq<Vertex>, p: Vertex, n: nat) -> int
    recommends 1 <= n <= poly.len()
    decreases n
{
    if n <= 1 { 0 } else {
        circuit(poly,p,(n-1) as nat)
        - crosses(poly[n-2],poly[0],p)
        + crosses(poly[n-2],poly[n-1],p)
        + crosses(poly[n-1],poly[0],p)
    }
}

proof fn outside(poly: Seq<Vertex>, p: Vertex, n: nat)
    requires 1 <= n <= poly.len(),
    ensures
        (forall|i:int| 0<=i<n ==> #[trigger] poly[i].x>p.x) ==> circuit(poly,p,n)==0,
        (forall|i:int| 0<=i<n ==> #[trigger] poly[i].x<=p.x) ==> circuit(poly,p,n)==0,
        (forall|i:int| 0<=i<n ==> #[trigger] poly[i].y>p.y) ==> circuit(poly,p,n)==0,
        (forall|i:int| 0<=i<n ==> #[trigger] poly[i].y<=p.y) ==> circuit(poly,p,n)==0,
    decreases n
{
    if n>1 {
        outside(poly,p,(n-1) as nat);
        extreme_edge(poly[n-2],poly[0],p);
        extreme_edge(poly[n-2],poly[n-1],p);
        extreme_edge(poly[n-1],poly[0],p);
    }
}

proof fn rectangle(l:int,t:int,r:int,b:int,p:Vertex)
    requires l<r, t<b,
    ensures ({
        let a=Vertex{x:l,y:t};
        let c=Vertex{x:r,y:t};
        let d=Vertex{x:r,y:b};
        let e=Vertex{x:l,y:b};
        crosses(a,c,p)+crosses(c,d,p)+crosses(d,e,p)+crosses(e,a,p)
        == if l<=p.x<r && t<=p.y<b {1int} else {0int}
    }),
{
    extreme_edge(Vertex{x:r,y:t},Vertex{x:r,y:b},p);
    extreme_edge(Vertex{x:l,y:b},Vertex{x:l,y:t},p);
}
}
