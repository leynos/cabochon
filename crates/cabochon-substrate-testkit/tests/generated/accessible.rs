//! Compare the accessible tree with the recursive interpretation.

use cabochon_lapidary::AccessibilityNode;
use proptest::prelude::*;

use super::{oracle::Object, plane::extent, resolve::both, scene::scenes, tally::check};

/// Convert the public tree for direct comparison.
fn read(node: &AccessibilityNode) -> Object {
    Object {
        path: node.path.clone(),
        annotation: node.annotation.clone(),
        bounds: node.bounds.map(extent),
        children: node.children.iter().map(read).collect(),
    }
}

/// Longest chain of nested objects.
fn depth(objects: &[Object]) -> usize {
    objects
        .iter()
        .map(|object| 1 + depth(&object.children))
        .max()
        .unwrap_or_default()
}

#[test]
fn accessible_tree_matches_the_recursive_reference() {
    let minimums = [("object", 50), ("nested", 20), ("siblings", 20)];
    check(&scenes(), &minimums, |tally, scene| {
        let (snapshot, expected) = both(&scene)?;
        let actual: Vec<_> = snapshot.accessibility_nodes().iter().map(read).collect();
        tally.note("object", !actual.is_empty());
        tally.note("nested", depth(&actual) > 1);
        tally.note(
            "siblings",
            actual.len() > 1 || actual.iter().any(|object| object.children.len() > 1),
        );
        prop_assert_eq!(actual, expected.objects, "names, extents or nesting");
        Ok(())
    })
    .expect("accessibility property");
}
