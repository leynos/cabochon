//! Verify the production geometry kernels compiled into `cabochon-lapidary`.

#[path = "../crates/cabochon-lapidary/src/kernel/mod.rs"]
mod kernel;

use kernel::{
    device::{PixelRect, margin_covers, snapped, touches},
    lattice::{Point, Rect},
};
use vstd::prelude::*;

verus! {

/// Compose the calls that a renderer makes. The margin's headroom follows from
/// the snapped edges, so every pixel within one pixel of the damage is covered.
fn snapped_with_margin(rect: Rect, origin: Point, steps: u32) -> (wider: PixelRect)
    ensures
        forall|x: int, y: int| #[trigger] touches(rect, origin, steps, x, y, 1) ==> wider.has(x, y),
{
    let pixels = snapped(rect, origin, steps);
    let wider = pixels.dilated_by_one();
    proof { margin_covers(rect, origin, steps, pixels, wider); }
    wider
}

}

fn main() {}
