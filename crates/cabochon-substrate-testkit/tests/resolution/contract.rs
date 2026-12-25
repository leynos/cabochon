//! Scenarios from the approved scene contract, through the public API.

use std::sync::Arc;

use cabochon_lapidary::{
    Fixed16,
    HitPath,
    NodePath,
    Rect,
    SceneDocument,
    Transform,
    damage,
    scene::{
        Colour,
        Group,
        HitRegionId,
        ImageId,
        ImageNode,
        ImageResource,
        LayerId,
        Node,
        NodeId,
        OpaqueOrigin,
        Paint,
        Path,
        Scene,
        Segment,
        Shape,
        Size,
        Subscene,
    },
};
use rstest::fixture;
use rstest_bdd_macros::{given, scenario, then, when};

use super::{FillRule, harness, page, paint::label, point, target};

/// Report fixture failures directly to the scenario.
type Error = Box<dyn std::error::Error>;

/// One author's scene and the outcome of the action under test.
struct Contract {
    /// Source before the action.
    scene: Scene,
    /// Source after an edit or an exchange.
    changed: Option<Scene>,
    /// Outcome of a pointer query.
    hit: Option<HitPath>,
}

#[fixture]
fn contract() -> Result<Contract, Error> {
    Ok(Contract {
        scene: page()?,
        changed: None,
        hit: None,
    })
}

/// A square of side ten at a horizontal position.
fn block(id: u32, left: i32, red: u16) -> Node {
    let corners = [(0, 0), (10, 0), (10, 10), (0, 10)].map(|(x, y)| point(left + x, y));
    let segments = corners.into_iter().enumerate().map(|(index, corner)| {
        if index == 0 {
            Segment::Move(corner)
        } else {
            Segment::Line(corner)
        }
    });
    Node::Shape(Shape {
        id: NodeId(id),
        layer: LayerId(0),
        path: Path {
            segments: segments.collect(),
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

#[given(r#"a scene with two overlapping hit regions "back" and "front""#)]
fn overlapping(contract: &mut Contract) {
    contract.scene.root.children = vec![target(1), target(2)];
}

#[given("a hit region inside a group clipped to its left half")]
fn half_clipped(contract: &mut Contract) -> Result<(), Error> {
    let mut group = Group::new(NodeId(3), LayerId(0));
    group.clip = Some(Rect::new(point(0, 0), point(50, 100))?);
    group.children.push(target(1));
    contract.scene.root.children = vec![Node::Group(group)];
    Ok(())
}

#[given(r#"a scene that embeds another scene containing hit region "price""#)]
fn embedded(contract: &mut Contract) -> Result<(), Error> {
    let mut invoice = page()?;
    invoice.root.children = vec![target(7)];
    contract.scene.root.children = vec![Node::Subscene(Subscene {
        id: NodeId(5),
        layer: LayerId(0),
        origin: OpaqueOrigin(b"invoice".to_vec()),
        transform: Transform::IDENTITY,
        clip: None,
        scene: Arc::new(invoice),
    })];
    Ok(())
}

#[given("a resolved scene with three separated rectangles")]
fn separated(contract: &mut Contract) {
    contract.scene.root.children = vec![block(1, 0, 1), block(2, 40, 1), block(3, 80, 1)];
}

#[given("a scene with a clipped, rotated group containing text and an image")]
fn rotated(contract: &mut Contract) -> Result<(), Error> {
    let image = ImageId(4);
    contract.scene.images.insert(
        image,
        ImageResource {
            png: vec![1, 2, 3],
            pixels: [2, 3],
            digest: [9; 32],
            intrinsic: Size {
                width: point(2, 0).x,
                height: point(3, 0).x,
            },
        },
    );
    let bounds = Rect::new(point(0, 0), point(20, 30))?;
    let mut group = Group::new(NodeId(1), LayerId(0));
    group.clip = Some(bounds);
    group.transform = Transform {
        xx: Fixed16::ZERO,
        xy: Fixed16::from_bits(-65_536),
        yx: Fixed16::ONE,
        yy: Fixed16::ZERO,
        ..Transform::IDENTITY
    };
    group.children = vec![
        label(2, "Total"),
        Node::Image(ImageNode {
            id: NodeId(3),
            layer: LayerId(0),
            image,
            bounds,
        }),
    ];
    contract.scene.root.children = vec![Node::Group(group)];
    Ok(())
}

/// Record the public query's result at one position.
fn click(contract: &mut Contract, x: i32) -> Result<(), Error> {
    contract.hit = harness(&contract.scene)?.hit_test(point(x, 10));
    Ok(())
}

#[when("the point inside both regions is hit-tested")]
fn click_both(contract: &mut Contract) -> Result<(), Error> { click(contract, 20) }

#[when("a point in the right half of the region is hit-tested")]
fn click_right(contract: &mut Contract) -> Result<(), Error> {
    click(contract, 20)?;
    if contract.hit.is_none() {
        return Err("the left half must remain a target".into());
    }
    click(contract, 70)
}

#[when(r#"a point inside "price" is hit-tested"#)]
fn click_price(contract: &mut Contract) -> Result<(), Error> { click(contract, 20) }

#[when("the middle rectangle is recoloured")]
fn recolour(contract: &mut Contract) -> Result<(), Error> {
    let mut edited = contract.scene.clone();
    let middle = edited.root.children.get_mut(1).ok_or("missing rectangle")?;
    *middle = block(2, 40, 2);
    contract.changed = Some(edited);
    Ok(())
}

#[when("it is encoded as a scene document and decoded")]
fn exchange(contract: &mut Contract) -> Result<(), Error> {
    let encoded = SceneDocument::encode(&contract.scene)?;
    contract.changed = Some(SceneDocument::decode(&encoded)?);
    Ok(())
}

#[then(r#"the result is "front""#)]
fn front_wins(contract: &Contract) {
    assert_eq!(
        contract.hit.as_ref().map(|hit| hit.region),
        Some(HitRegionId(2)),
        "the last sibling must win"
    );
}

#[then("no hit region is reported")]
fn nothing(contract: &Contract) {
    assert_eq!(contract.hit, None, "the clip must remove the target");
}

#[then(r#"the result path names the embedded scene and then "price""#)]
fn qualified(contract: &Contract) {
    let expected = HitPath {
        path: NodePath {
            origins: vec![OpaqueOrigin(b"invoice".to_vec())],
            nodes: [0, 5, 0, 7].map(NodeId).to_vec(),
        },
        region: HitRegionId(7),
    };
    assert_eq!(contract.hit, Some(expected), "embedded identity lost");
}

#[then("the damage equals the middle rectangle's bounds")]
fn middle_only(contract: &Contract) -> Result<(), Error> {
    let before = harness(&contract.scene)?;
    let after = harness(contract.changed.as_ref().ok_or("missing edit")?)?;
    let middle = before.items().get(1).and_then(|item| item.bounds);
    let expected = middle.ok_or("the rectangle must have ink")?;
    assert!(
        !damage(&before, &after).regions.is_empty(),
        "the edit must damage the page"
    );
    assert!(
        damage(&before, &after)
            .regions
            .iter()
            .all(|region| *region == expected),
        "damage must stay on the edited rectangle"
    );
    Ok(())
}

#[then("the decoded scene equals the original")]
fn unchanged(contract: &Contract) {
    assert_eq!(
        contract.changed.as_ref(),
        Some(&contract.scene),
        "exchange changed the scene"
    );
}

#[scenario(path = "tests/features/contract.feature", index = 0)]
fn topmost(contract: Result<Contract, Error>) -> Result<(), Error> { Ok(()) }

#[scenario(path = "tests/features/contract.feature", index = 1)]
fn clipping(contract: Result<Contract, Error>) -> Result<(), Error> { Ok(()) }

#[scenario(path = "tests/features/contract.feature", index = 2)]
fn identity(contract: Result<Contract, Error>) -> Result<(), Error> { Ok(()) }

#[scenario(path = "tests/features/contract.feature", index = 3)]
fn editing(contract: Result<Contract, Error>) -> Result<(), Error> { Ok(()) }

#[scenario(path = "tests/features/contract.feature", index = 4)]
fn round_trip(contract: Result<Contract, Error>) -> Result<(), Error> { Ok(()) }
