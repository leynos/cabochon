//! Clip intersection, fill rules and topmost selection over resolved regions.

use vstd::prelude::*;

#[cfg(verus_keep_ghost)]
use super::winding::winds;
use super::{
    lattice::{Point, Rect},
    winding::winding,
};

verus! {

/// Classification of the winding total across all contours of a path.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FillRule {
    /// Any nonzero total is inside.
    NonZero,
    /// Any odd total is inside.
    EvenOdd,
}

/// Page rectangle intersected with every mapped ancestor polygon.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Clip {
    /// Physical page.
    pub page: Rect,
    /// Four mapped corners per restriction in outer-to-inner order.
    pub polygons: Vec<[Point; 4]>,
}

impl Clip {
    pub open spec fn has(self, p: Point) -> bool {
        self.page.has(p) && forall|i: int| 0 <= i < self.polygons@.len()
            ==> winds(#[trigger] self.polygons@[i]@, p) != 0
    }

    /// Test a physical point against every restriction, e.g. before dispatch.
    ///
    /// # Parameters
    ///
    /// - `p`: The position in scene coordinates.
    ///
    /// # Returns
    ///
    /// `true` if the page and every restriction contain the point.
    #[must_use]
    pub fn contains(&self, p: Point) -> (inside: bool)
        ensures inside == self.has(p),
    {
        if !self.page.contains(p) {
            return false;
        }
        let ghost count = self.polygons.len();
        let mut i: usize = 0;
        while let Some(corners) = self.polygons.get(i)
            invariant
                self.page.has(p),
                count == self.polygons@.len(),
                0 <= i <= count,
                forall|k: int| 0 <= k < i ==> winds(#[trigger] self.polygons@[k]@, p) != 0,
            ensures i == count,
            decreases count - i,
        {
            if winding(corners.as_slice(), p) == 0 {
                return false;
            }
            i += 1;
        }
        true
    }
}

/// Closed contours, including implicitly closed open subpaths.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Contours {
    /// Physical vertices, without a repeated closing vertex.
    pub paths: Vec<Vec<Point>>,
    /// Classification across all contours.
    pub rule: FillRule,
}

/// Total winding of the first `n` contours.
pub open spec fn total_winding(paths: Seq<Vec<Point>>, p: Point, n: nat) -> int
    decreases n,
{
    if n == 0 {
        0
    } else {
        total_winding(paths, p, (n - 1) as nat) + winds(paths[n - 1]@, p)
    }
}

impl Contours {
    pub open spec fn has(self, p: Point) -> bool {
        let total = total_winding(self.paths@, p, self.paths@.len());
        match self.rule {
            FillRule::NonZero => total != 0,
            FillRule::EvenOdd => total % 2 != 0,
        }
    }

    /// Classify a point, including holes and multiply wound regions.
    ///
    /// # Parameters
    ///
    /// - `p`: The position in scene coordinates.
    ///
    /// # Returns
    ///
    /// `true` if the fill rule places the point inside the outline.
    #[must_use]
    pub fn contains(&self, p: Point) -> (inside: bool)
        ensures inside == self.has(p),
    {
        let total = self.winding(p);
        match self.rule {
            FillRule::NonZero => total != 0,
            FillRule::EvenOdd => {
                assert(total & 1 == 0 <==> total as int % 2 == 0) by (bit_vector);
                total & 1 != 0
            },
        }
    }

    /// At most half of a contour's edges share a sign, so even the largest
    /// possible collection cannot overflow the total.
    fn winding(&self, p: Point) -> (total: i128)
        ensures total == total_winding(self.paths@, p, self.paths@.len()),
    {
        let ghost count = self.paths.len();
        let mut total: i128 = 0;
        let mut i: usize = 0;
        while let Some(path) = self.paths.get(i)
            invariant
                count == self.paths@.len(),
                0 <= i <= count,
                total == total_winding(self.paths@, p, i as nat),
                -0x8000_0000_0000_0000 * i <= total <= 0x8000_0000_0000_0000 * i,
            ensures i == count,
            decreases count - i,
        {
            let ghost edges = path.len();
            total += winding(path.as_slice(), p);
            i += 1;
        }
        total
    }
}

/// Geometry query shared by all output targets, labelled by its owner.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Region<T> {
    /// Author and placement identity.
    pub target: T,
    /// Effective clip.
    pub clip: Clip,
    /// Flattened geometry in scene units.
    pub contours: Contours,
}

impl<T> Region<T> {
    pub open spec fn has(self, p: Point) -> bool {
        self.clip.has(p) && self.contours.has(p)
    }

    /// A hit needs both ancestor coverage and local path coverage.
    pub(crate) fn covers(&self, p: Point) -> (inside: bool)
        ensures inside == self.has(p),
    {
        self.clip.contains(p) && self.contours.contains(p)
    }
}

/// Index of the frontmost region covering `p` in a back-to-front list.
pub fn topmost<T>(regions: &[Region<T>], p: Point) -> (result: Option<usize>)
    ensures
        match result {
            Some(i) => {
                &&& i < regions@.len()
                &&& regions@[i as int].has(p)
                &&& forall|k: int| i < k < regions@.len() ==> !(#[trigger] regions@[k]).has(p)
            },
            None => forall|k: int| 0 <= k < regions@.len() ==> !(#[trigger] regions@[k]).has(p),
        },
{
    let mut i = regions.len();
    while i > 0
        invariant
            0 <= i <= regions@.len(),
            forall|k: int| i <= k < regions@.len() ==> !(#[trigger] regions@[k]).has(p),
        decreases i,
    {
        i -= 1;
        if let Some(region) = regions.get(i) {
            if region.covers(p) {
                return Some(i);
            }
        }
    }
    None
}

}
