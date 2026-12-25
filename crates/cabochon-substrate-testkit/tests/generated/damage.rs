//! Edit generated scenes and compare the paint outside the damage.

use cabochon_lapidary::{Damage, Emu, Point, ResolvedItem, ResolvedScene, damage, scene::*};
use proptest::{prelude::*, sample::select};

use super::{
    oracle::Expected,
    plane::{encloses, point as locate},
    resolve::{both, probes},
    scene::{before, point, scenes},
    tally::check,
};

/// One author action.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Edit {
    /// Add an operation.
    Insert,
    /// Drop a whole child.
    Remove,
    /// Change the painting order.
    Move,
    /// Change paint without changing geometry.
    Recolour,
    /// Move a group and its descendants.
    Retransform,
    /// Change a layer policy.
    Visibility,
}

/// Every edit with its class name.
const EDITS: [(Edit, &str); 6] = [
    (Edit::Insert, "insert"),
    (Edit::Remove, "remove"),
    (Edit::Move, "move"),
    (Edit::Recolour, "recolour"),
    (Edit::Retransform, "retransform"),
    (Edit::Visibility, "visibility"),
];

/// A filled square with a recognizable colour.
fn square(id: u32, layer: u32, red: u16) -> Node {
    let [a, b, c, d] = [point(0, 0), point(30, 0), point(30, 30), point(0, 30)];
    Node::Shape(Shape {
        id: NodeId(id),
        layer: LayerId(layer),
        path: Path {
            segments: vec![
                Segment::Move(a),
                Segment::Line(b),
                Segment::Line(c),
                Segment::Line(d),
            ],
            rule: FillRule::NonZero,
        },
        paint: Paint {
            fill: Some(Colour {
                red,
                green: 0,
                blue: 0,
                alpha: u16::MAX,
            }),
            stroke: None,
        },
    })
}

/// Identities of the children that each edit can rely on.
const PAINTED: u32 = 900;
/// A group with one child.
const GROUPED: u32 = 901;
/// A child on the layer that the visibility edit toggles.
const LAYERED: u32 = 903;

/// Add one target for each edit among the generated children.
fn prepare(scene: &mut Scene, at: usize) {
    let mut group = Group::new(NodeId(GROUPED), LayerId(0));
    group.children.push(square(GROUPED + 1, 0, 1));
    let children = &mut scene.root.children;
    children.insert(at.min(children.len()), Node::Group(group));
    children.insert(0, square(PAINTED, 0, 1));
    children.push(square(LAYERED, 1, 1));
}

/// Paint the known square in another colour.
fn recolour(child: &mut Node) {
    if matches!(child, Node::Shape(shape) if shape.id == NodeId(PAINTED)) {
        *child = square(PAINTED, 0, 9);
    }
}

/// Shift the known group.
fn shift(child: &mut Node) {
    if let Node::Group(group) = child
        && group.id == NodeId(GROUPED)
    {
        group.transform.tx = Emu::from(25);
    }
}

/// Reverse both policies of the layer that holds the known child.
fn toggle(layer: &mut LayerSpec) {
    if layer.id == LayerId(1) {
        layer.visible = !layer.visible;
        layer.printable = !layer.printable;
    }
}

/// Rotate the painting order by moving one child to the other end.
fn reorder(children: &mut Vec<Node>, index: usize) {
    let moved = children.remove(index);
    children.insert(if index == 0 { children.len() } else { 0 }, moved);
}

/// Apply one edit through the public scene model.
fn apply(scene: &mut Scene, edit: Edit, at: usize) {
    let children = &mut scene.root.children;
    let index = at.min(children.len() - 1);
    match edit {
        Edit::Insert => children.insert(index, square(999, 0, 7)),
        Edit::Remove => drop(children.remove(index)),
        Edit::Move => reorder(children, index),
        Edit::Recolour => children.iter_mut().for_each(recolour),
        Edit::Retransform => children.iter_mut().for_each(shift),
        Edit::Visibility => scene.layers.iter_mut().for_each(toggle),
    }
}

/// Operations that can mark a point, in painting order. The reference decides
/// which ones do, so an extent that omits ink cannot hide its own change.
fn painted((scene, reference): &(ResolvedScene, Expected), p: Point) -> Vec<&ResolvedItem> {
    scene
        .items()
        .iter()
        .zip(&reference.items)
        .filter(|(_, wanted)| wanted.bounds.is_some_and(|ink| encloses(ink, p)))
        .filter(|(_, wanted)| wanted.crop.contains(p))
        .map(|(item, _)| item)
        .collect()
}

/// Corners of all independent ink, one unit inside and outside each edge.
fn edges(reference: &Expected) -> Vec<Point> {
    reference
        .items
        .iter()
        .filter_map(|item| item.bounds)
        .flat_map(|[left, top, right, bottom]| [(left, top), (right, bottom)])
        .filter_map(locate)
        .flat_map(|p| [Some(p), before(p)])
        .flatten()
        .collect()
}

/// Test whether any region contains a point.
fn damaged(damage: &Damage, p: Point) -> bool { damage.regions.iter().any(|r| r.contains(p)) }

#[test]
fn paint_outside_the_damage_is_unchanged() {
    let strategy = (scenes(), select(&EDITS[..]), 0_usize..9, probes());
    let minimums = [
        ("insert", 8),
        ("remove", 8),
        ("move", 8),
        ("recolour", 8),
        ("retransform", 8),
        ("visibility", 8),
        ("paint beside damage", 20),
        ("paint inside damage", 40),
    ];
    check(
        &strategy,
        &minimums,
        |tally, (generated, edit, at, queries)| {
            let mut scene = generated;
            prepare(&mut scene, at);
            let old = both(&scene)?;
            apply(&mut scene, edit.0, at);
            let new = both(&scene)?;
            for (_, name) in EDITS {
                tally.note(name, name == edit.1);
            }
            let changed = damage(&old.0, &new.0);
            prop_assert!(
                damage(&new.0, &new.0).regions.is_empty(),
                "identical scenes"
            );
            if edit.0 == Edit::Insert {
                let added = new
                    .0
                    .items()
                    .iter()
                    .find(|item| item.path.nodes.last() == Some(&NodeId(999)));
                let extent = added.and_then(|item| item.bounds);
                prop_assert_eq!(
                    &changed.regions,
                    &Vec::from_iter(extent),
                    "single insertion"
                );
            }
            let (mut beside, mut inside) = (false, false);
            for p in edges(&old.1)
                .into_iter()
                .chain(edges(&new.1))
                .chain(queries)
            {
                let before = painted(&old, p);
                if damaged(&changed, p) {
                    inside |= !before.is_empty();
                    continue;
                }
                beside |= !before.is_empty();
                prop_assert_eq!(before, painted(&new, p), "unreported change at {:?}", p);
            }
            tally.note("paint beside damage", beside);
            tally.note("paint inside damage", inside);
            Ok(())
        },
    )
    .expect("damage property");
}

/// The common ends must not count the same operation twice.
#[test]
fn removing_one_of_two_equal_children_reports_damage() {
    let media = cabochon_lapidary::Rect::new(point(-99, -99), point(99, 99)).expect("media");
    let mut scene = Scene::blank(media);
    scene.root.children = vec![square(1, 0, 1), square(2, 0, 1)];
    let (old, _) = both(&scene).expect("two squares");
    scene.root.children.pop();
    let (new, _) = both(&scene).expect("one square");
    let removed = old.items().last().and_then(|item| item.bounds);
    assert_eq!(
        damage(&old, &new).regions,
        Vec::from_iter(removed),
        "the removed child must be repainted"
    );
}
