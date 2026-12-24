//! Compare resolved paint and groups with the recursive interpretation.

use cabochon_lapidary::{Content, Point, ResolvedScene, resolve};
use cabochon_substrate_testkit::MonospaceTextLayout;
use proptest::{collection::vec, prelude::*};

use super::{
    oracle::{Expected, Span, interpret},
    plane::{Extent, Matrix, extent},
    scene::{point, scenes},
    tally::{Tally, check},
};

/// Resolve a generated scene and interpret it independently.
pub(crate) fn both(
    scene: &cabochon_lapidary::scene::Scene,
) -> Result<(ResolvedScene, Expected), TestCaseError> {
    let snapshot = resolve(scene, &MonospaceTextLayout)
        .map_err(|error| TestCaseError::fail(format!("resolve: {error}")))?;
    let expected = interpret(scene).ok_or_else(|| TestCaseError::fail("reference overflow"))?;
    Ok((snapshot, expected))
}

/// Query points near the origin, where most content lies.
pub(crate) fn probes() -> impl Strategy<Value = Vec<Point>> {
    vec((-150..=150, -150..=150).prop_map(|(x, y)| point(x, y)), 24)
}

/// Record the kinds of content and placement in one case.
fn classify(tally: &Tally, snapshot: &ResolvedScene, expected: &Expected) {
    let items = snapshot.items();
    let any = |test: fn(&Content) -> bool| items.iter().any(|item| test(&item.content));
    tally.note("shape", any(|c| matches!(c, Content::Shape(_))));
    tally.note("image", any(|c| matches!(c, Content::Image(..))));
    tally.note("text", any(|c| matches!(c, Content::Text(..))));
    tally.note(
        "sharp mitre",
        any(|c| {
            matches!(c, Content::Shape(shape) if shape.paint.stroke
                .is_some_and(|s| s.mitre_limit.to_bits() > 3 * 65_536))
        }),
    );
    tally.note(
        "nested clips",
        items.iter().any(|item| item.clip.polygons.len() > 1),
    );
    tally.note(
        "embedded",
        items.iter().any(|item| !item.path.origins.is_empty()),
    );
    tally.note("screen only", items.iter().any(|item| !item.printable));
    tally.note(
        "empty ink",
        expected.items.iter().any(|i| i.bounds.is_none()),
    );
}

/// Compare each operation, then its clip at every query point.
fn compare_items(
    snapshot: &ResolvedScene,
    expected: &Expected,
    queries: &[Point],
) -> Result<bool, TestCaseError> {
    prop_assert_eq!(
        snapshot.items().len(),
        expected.items.len(),
        "hidden or missing operations"
    );
    let mut excluded = false;
    for (actual, wanted) in snapshot.items().iter().zip(&expected.items) {
        prop_assert_eq!(&actual.path, &wanted.path, "painting order or namespace");
        prop_assert_eq!(actual.printable, wanted.printable, "print policy");
        prop_assert_eq!(
            Matrix::read(actual.transform),
            wanted.matrix,
            "composed transform"
        );
        prop_assert_eq!(actual.bounds.map(extent), wanted.bounds, "ink extent");
        for &p in queries {
            let inside = wanted.crop.contains(p);
            excluded |= !inside;
            prop_assert_eq!(actual.clip.contains(p), inside, "clip at {:?}", p);
        }
    }
    Ok(excluded)
}

#[test]
fn resolution_matches_the_recursive_reference() {
    let minimums = [
        ("shape", 40),
        ("image", 20),
        ("text", 40),
        ("sharp mitre", 15),
        ("nested clips", 20),
        ("embedded", 15),
        ("screen only", 5),
        ("empty ink", 5),
        ("clipped", 20),
    ];
    check(
        &(scenes(), probes()),
        &minimums,
        |tally, (scene, queries)| {
            let (snapshot, expected) = both(&scene)?;
            classify(tally, &snapshot, &expected);
            let clipped = compare_items(&snapshot, &expected, &queries)?;
            tally.note("clipped", clipped);
            let spans: Vec<_> = snapshot
                .groups()
                .iter()
                .map(|group| Span {
                    path: group.path.clone(),
                    items: group.items.clone(),
                    bounds: group.bounds.map(extent),
                })
                .collect();
            prop_assert_eq!(&spans, &expected.groups, "group ranges");
            prop_assert_eq!(
                resolve(&scene, &MonospaceTextLayout),
                Ok(snapshot),
                "resolution must be deterministic"
            );
            Ok(())
        },
    )
    .expect("resolution property");
}

/// The mitre extension must dominate a sharp stroke.
#[test]
fn reference_extent_includes_the_mitre() {
    use cabochon_lapidary::{Emu, Fixed16, Rect, scene::*};
    let ink = Colour {
        red: 0,
        green: 0,
        blue: 0,
        alpha: u16::MAX,
    };
    let media = Rect::new(point(-500, -500), point(500, 500)).expect("media");
    let mut scene = Scene::blank(media);
    scene.root.children.push(Node::Shape(Shape {
        id: NodeId(1),
        layer: LayerId(0),
        path: Path {
            segments: vec![Segment::Move(point(0, 0)), Segment::Line(point(10, 0))],
            rule: FillRule::NonZero,
        },
        paint: Paint {
            fill: None,
            stroke: Some(Stroke {
                colour: ink,
                width: Emu::from(10),
                cap: LineCap::Butt,
                join: LineJoin::Mitre,
                mitre_limit: Fixed16::from_bits(4 * 65_536),
            }),
        },
    }));
    let wanted: Extent = [-20, -20, 31, 21];
    let (snapshot, expected) = both(&scene).expect("resolve");
    let actual = snapshot.items().first().and_then(|item| item.bounds);
    assert_eq!(actual.map(extent), Some(wanted), "resolved extent");
    let reference = expected.items.first().and_then(|item| item.bounds);
    assert_eq!(reference, Some(wanted), "reference extent");
}
