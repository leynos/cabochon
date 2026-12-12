//! Invalidate both changed middles after excluding common, disjoint ends.

use super::{Rect, ResolvedScene};

/// Scene-space invalidation before device snapping and antialiasing.
#[derive(Clone, Debug, Eq, PartialEq, Default)]
pub struct Damage {
    /// Union members. Overlapping areas need repainting only once.
    pub regions: Vec<Rect>,
}

/// Compute conservative invalidation. For example, `damage(&scene,&scene)`
/// contains no regions. A change to output policy invalidates the full page.
#[must_use]
pub fn damage(old: &ResolvedScene, new: &ResolvedScene) -> Damage {
    if old.media != new.media || old.intent != new.intent {
        return full(old, new);
    }
    if old.colour != new.colour || changed_faces(old, new) {
        return full(old, new);
    }
    let left = old.items.iter();
    let right = new.items.iter();
    let prefix = left
        .clone()
        .zip(right.clone())
        .take_while(|(a, b)| a == b)
        .count();
    let a = left.skip(prefix);
    let b = right.skip(prefix);
    let suffix = a
        .clone()
        .rev()
        .zip(b.clone().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let n = a.len() - suffix;
    let m = b.len() - suffix;
    let regions = a
        .take(n)
        .chain(b.take(m))
        .filter_map(|item| item.bounds)
        .collect();
    Damage { regions }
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
