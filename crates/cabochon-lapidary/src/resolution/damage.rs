//! Invalidate both changed middles after excluding common, disjoint ends.

use super::{Rect, ResolvedItem, ResolvedScene};
use crate::kernel::damage::{Painted, changed_regions};

/// Derived equality compares every retained input of the operation.
impl Painted for ResolvedItem {
    fn ink(&self) -> Option<Rect> { self.bounds }
}

/// Scene-space invalidation before device snapping and antialiasing.
#[derive(Clone, Debug, Eq, PartialEq, Default)]
pub struct Damage {
    /// Union members. Overlapping areas need repainting only once.
    pub regions: Vec<Rect>,
}

/// Compute conservative invalidation. For example, `damage(&scene,&scene)`
/// contains no regions. A change to output policy invalidates the full page.
///
/// # Parameters
///
/// - `old`: The scene on display.
/// - `new`: The scene that replaces it.
///
/// # Returns
///
/// Regions in scene coordinates that contain every changed point.
#[must_use]
pub fn damage(old: &ResolvedScene, new: &ResolvedScene) -> Damage {
    if old.media != new.media || old.intent != new.intent {
        return full(old, new);
    }
    if old.colour != new.colour || changed_faces(old, new) {
        return full(old, new);
    }
    Damage {
        regions: changed_regions(&old.items, &new.items),
    }
}

/// Global rendering options can change every pixel on either page.
fn full(old: &ResolvedScene, new: &ResolvedScene) -> Damage {
    Damage {
        regions: vec![old.media, new.media],
    }
}

/// New or retired faces affect only their changed runs. Reusing a key for
/// different bytes can also invalidate otherwise identical glyphs.
fn changed_faces(old: &ResolvedScene, new: &ResolvedScene) -> bool {
    old.fonts
        .iter()
        .any(|(key, data)| new.fonts.get(key).is_some_and(|current| current != data))
}
