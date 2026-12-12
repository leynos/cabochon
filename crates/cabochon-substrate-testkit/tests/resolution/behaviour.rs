//! Behavioural checks for overlapping target areas.

use std::cell::RefCell;

use rstest::fixture;
use rstest_bdd_macros::{given, scenario, then, when};

use super::{
    Group,
    HitRegionId,
    LayerId,
    Node,
    NodeId,
    Point,
    Rect,
    Scene,
    harness,
    page,
    point,
    target,
};

/// Shared page with no platform dependencies.
type Example = RefCell<Scene>;
/// Report fixture failures directly to the scenario.
type Error = Box<dyn std::error::Error>;

#[fixture]
fn example() -> Result<Example, Error> {
    let scene = page()?;
    Ok(RefCell::new(scene))
}

#[given("two overlapping hit regions")]
fn overlap(example: &Example) -> Result<(), Error> {
    let mut scene = example.borrow_mut();
    scene.root.children = vec![target(1), target(2)];
    pretty_assertions::assert_eq!(
        harness(&scene)?.hit_test_all(point(50, 10)).len(),
        2,
        "fixtures must overlap"
    );
    Ok(())
}

#[when("the front region is clipped to its left half")]
fn restrict(example: &Example) -> Result<(), Error> {
    let mut scene = example.borrow_mut();
    let mut group = Group::new(NodeId(3), LayerId(0));
    group.clip = Some(Rect::new(Point::ORIGIN, point(50, 100))?);
    group
        .children
        .push(scene.root.children.pop().ok_or("missing target")?);
    scene.root.children.push(Node::Group(group));
    Ok(())
}

#[then("the front region wins on the left")]
fn front(example: &Example) -> Result<(), Error> {
    let snapshot = harness(&example.borrow())?;
    pretty_assertions::assert_eq!(
        snapshot.hit_test(point(49, 10)).map(|h| h.region),
        Some(HitRegionId(2)),
        "wrong front hit"
    );
    Ok(())
}

#[then("the back region wins at the exclusive clip edge")]
fn back(example: &Example) -> Result<(), Error> {
    let snapshot = harness(&example.borrow())?;
    pretty_assertions::assert_eq!(
        snapshot.hit_test(point(50, 10)).map(|h| h.region),
        Some(HitRegionId(1)),
        "clip edge leaked"
    );
    Ok(())
}

#[scenario(path = "tests/features/resolution.feature")]
fn delivery(example: Result<Example, Error>) -> Result<(), Error> { Ok(()) }
