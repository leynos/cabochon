//! Independent scanline and placement checks against the public snapshot.

use std::sync::Arc;

use cabochon_lapidary::{
    Contours,
    Emu,
    Fixed16,
    Point,
    Rect,
    ResolveError,
    Transform,
    damage,
    resolve,
    scene::{
        Annotation,
        FillRule,
        Group,
        HitRegion,
        HitRegionId,
        LayerId,
        Node,
        NodeId,
        OpaqueOrigin,
        Path,
        Scene,
        Segment,
        SemanticRole,
        Subscene,
    },
};
use cabochon_substrate_testkit::MonospaceTextLayout;
use pretty_assertions::assert_eq;
use proptest::prelude::*;
use rstest::{fixture, rstest};

#[path = "resolution/behaviour.rs"]
mod behaviour;
#[path = "resolution/paint.rs"]
mod paint;

/// Fixture coordinates are always within the physical domain.
fn point(x: i32, y: i32) -> Point {
    Point {
        x: Emu::from(x),
        y: Emu::from(y),
    }
}

/// Fixed page containing the generated query domain.
#[fixture]
fn page() -> Result<Scene, cabochon_lapidary::GeometryOutOfRange> {
    let media = Rect::new(point(-1024, -1024), point(1024, 1024))?;
    Ok(Scene::blank(media))
}

/// Local square target with an implicit closing edge.
fn target(id: u32) -> Node {
    Node::HitRegion(HitRegion {
        id: NodeId(id),
        layer: LayerId(0),
        region: HitRegionId(id),
        path: Path {
            segments: vec![
                Segment::Move(point(0, 0)),
                Segment::Line(point(100, 0)),
                Segment::Line(point(100, 100)),
                Segment::Line(point(0, 100)),
            ],
            rule: FillRule::NonZero,
        },
    })
}

/// A scanline intersects an edge at an exact rational x. Compare the
/// ceiling of that x with the integral query, without a cross-product test.
fn reference(vertices: &[Point], p: Point) -> i64 {
    let mut count = 0;
    for (&a, &b) in vertices.iter().zip(vertices.iter().cycle().skip(1)) {
        let (low, high, sign) = if a.y <= b.y { (a, b, 1) } else { (b, a, -1) };
        if p.y < low.y || p.y >= high.y {
            continue;
        }
        let dy = i128::from(high.y.to_emu() - low.y.to_emu());
        let delta = i128::from(p.y.to_emu() - low.y.to_emu())
            * i128::from(high.x.to_emu() - low.x.to_emu());
        let ceil = i128::from(low.x.to_emu()) - (-delta).div_euclid(dy);
        if ceil > i128::from(p.x.to_emu()) {
            count += sign;
        }
    }
    count
}

proptest! {
    #[test]
    fn rational_scanline(vertices in prop::collection::vec((-100..=100,-100..=100),0..24),x in -110..=110,y in -110..=110){
        let points:Vec<_>=vertices.into_iter().map(|(a,b)|point(a,b)).collect();
        let p=point(x,y);
        let n=reference(&points,p);
        let mut contours=Contours{paths:vec![points],rule:FillRule::NonZero};
        prop_assert_eq!(contours.contains(p),n!=0,"nonzero winding");
        contours.rule=FillRule::EvenOdd;
        prop_assert_eq!(contours.contains(p),n&1!=0,"parity");
    }

    #[test]
    fn public_hit_order(x in -20..120,y in -20..120,limit in 1..100){
        let mut scene=page().expect("fixture page");
        let mut group=Group::new(NodeId(3),LayerId(0));
        group.clip=Some(Rect::new(point(0,0),point(limit,100)).expect("clip"));
        group.children.push(target(2));
        scene.root.children=vec![target(1),Node::Group(group)];
        let snapshot=resolve(&scene,&MonospaceTextLayout).expect("resolve");
        let p=point(x,y);
        let mut expected=Vec::new();
        if (0..100).contains(&y) && (0..100).contains(&x){
            if x<limit {expected.push(HitRegionId(2));}
            expected.push(HitRegionId(1));
        }
        let all=snapshot.hit_test_all(p).into_iter().map(|h|h.region).collect::<Vec<_>>();
        prop_assert_eq!(snapshot.hit_test(p).map(|h|h.region),expected.first().copied(),"topmost");
        prop_assert_eq!(all,expected,"all hits");
    }
}

#[rstest]
fn pentagram_centre() {
    let points = vec![
        point(0, -10),
        point(6, 8),
        point(-10, -3),
        point(10, -3),
        point(-6, 8),
    ];
    assert_eq!(
        reference(&points, Point::ORIGIN).abs(),
        2,
        "test requires two circuits"
    );
    let mut contour = Contours {
        paths: vec![points],
        rule: FillRule::NonZero,
    };
    assert!(contour.contains(Point::ORIGIN), "missed double winding");
    contour.rule = FillRule::EvenOdd;
    assert!(!contour.contains(Point::ORIGIN), "parity ignored");
}

#[rstest]
fn rotated_placement(
    #[from(page)] fixture_page: Result<Scene, cabochon_lapidary::GeometryOutOfRange>,
) {
    let mut page = fixture_page.expect("fixture page");
    let mut child = Scene::blank(page.page.media);
    child.root.children.push(target(1));
    let placement = Subscene {
        id: NodeId(1),
        layer: LayerId(0),
        origin: OpaqueOrigin(vec![42]),
        scene: Arc::new(child),
        transform: Transform {
            xx: Fixed16::ZERO,
            xy: Fixed16::from_bits(-65536),
            yx: Fixed16::ONE,
            yy: Fixed16::ZERO,
            tx: point(100, 0).x,
            ty: Emu::ZERO,
        },
        clip: Some(Rect::new(Point::ORIGIN, point(50, 100)).expect("clip")),
    };
    page.root.children.push(Node::Subscene(placement));
    let snapshot = resolve(&page, &MonospaceTextLayout).expect("resolve");
    let hit = snapshot.hit_test(point(30, 20)).expect("rotated target");
    assert_eq!(
        hit.path.nodes,
        vec![NodeId(0), NodeId(1), NodeId(0), NodeId(1)],
        "namespace"
    );
    assert_eq!(hit.path.origins, vec![OpaqueOrigin(vec![42])], "origin");
    assert_eq!(snapshot.hit_test(point(30, 70)), None, "rotated clip lost");
    assert_eq!(snapshot.hit_test(point(30, 50)), None, "exclusive edge");
    assert_eq!(
        snapshot,
        harness(&page).expect("resolve fixture"),
        "resolution changed on retry"
    );
}

/// Repeat resolution through the public boundary.
fn harness(scene: &Scene) -> Result<cabochon_lapidary::ResolvedScene, ResolveError> {
    resolve(scene, &MonospaceTextLayout)
}

#[rstest]
fn curves_and_holes(
    #[from(page)] fixture_page: Result<Scene, cabochon_lapidary::GeometryOutOfRange>,
) {
    let mut page = fixture_page.expect("fixture page");
    let mut node = target(1);
    if let Node::HitRegion(hit) = &mut node {
        hit.path.rule = FillRule::EvenOdd;
        hit.path.segments.extend([
            Segment::Close,
            Segment::Move(point(20, 50)),
            Segment::Quadratic(point(50, -20), point(80, 50)),
            Segment::Cubic(point(80, 100), point(20, 100), point(20, 50)),
            Segment::Close,
        ]);
    }
    page.root.children.push(node);
    let snapshot = harness(&page).expect("resolve fixture");
    assert_eq!(snapshot.hit_test(point(50, 50)), None, "curved hole");
    assert!(snapshot.hit_test(point(5, 5)).is_some(), "outer contour");
    let inner = snapshot
        .hits()
        .first()
        .and_then(|h| h.contours.paths.last())
        .expect("inner path");
    assert!(inner.len() > 4, "curves collapsed to chords");
}

#[rstest]
fn invalid_composition(
    #[from(page)] fixture_page: Result<Scene, cabochon_lapidary::GeometryOutOfRange>,
) {
    let mut page = fixture_page.expect("fixture page");
    let scale = Transform {
        xx: Fixed16::from_bits(i32::MAX),
        ..Transform::IDENTITY
    };
    let mut group = Group::new(NodeId(1), LayerId(0));
    group.transform = scale;
    page.root.transform = scale;
    page.root.children.push(Node::Group(group));
    assert!(
        matches!(
            resolve(&page, &MonospaceTextLayout),
            Err(ResolveError::Geometry(_))
        ),
        "overflow accepted"
    );
    let tiny = Transform {
        xx: Fixed16::from_bits(1),
        ..Transform::IDENTITY
    };
    assert!(tiny.compose(tiny).is_err(), "collapsed transform");
}

#[rstest]
fn hidden_curve_is_not_subdivided(
    #[from(page)] fixture_page: Result<Scene, cabochon_lapidary::GeometryOutOfRange>,
) {
    let mut scene = fixture_page.expect("page");
    scene.layers.push(cabochon_lapidary::scene::LayerSpec {
        id: LayerId(5),
        name: "curves".into(),
        visible: false,
        printable: true,
    });
    let top = Point {
        x: Emu::ZERO,
        y: Emu::from_emu(Emu::LIMIT).expect("domain edge"),
    };
    let side = Point {
        x: top.y,
        y: Emu::ZERO,
    };
    let curve = Segment::Cubic(top, side, Point::ORIGIN);
    let mut segments = vec![Segment::Move(Point::ORIGIN)];
    segments.extend(std::iter::repeat_n(curve, 16));
    scene.root.children.push(Node::HitRegion(HitRegion {
        id: NodeId(30),
        layer: LayerId(5),
        region: HitRegionId(10),
        path: Path {
            segments,
            rule: FillRule::NonZero,
        },
    }));
    assert!(
        harness(&scene).expect("hidden layer").hits().is_empty(),
        "hidden targets retained"
    );
    scene.layers.last_mut().expect("curve layer").visible = true;
    assert_eq!(
        harness(&scene),
        Err(ResolveError::Limit),
        "unbounded subdivision"
    );
}

#[rstest]
#[case(1, (32_768, 0), 1)]
#[case(1, (32_768, 1), 1)]
#[case(1, (32_768, -1), 1)]
#[case(3, (32_768, 0), 2)]
#[case(2, (32_768, 0), 1)]
#[case(1, (131_072, 0), 2)]
fn scaled_clip_keeps_its_half_open_extent(
    #[from(page)] fixture_page: Result<Scene, cabochon_lapidary::GeometryOutOfRange>,
    #[case] width: i32,
    #[case] coefficients: (i32, i32),
    #[case] end: i32,
) {
    let (scale, shear) = coefficients;
    let mut page = fixture_page.expect("fixture page");
    let mut child = Scene::blank(page.page.media);
    child
        .root
        .children
        .extend([target(1), paint::label(2, "A")]);
    page.root.children.push(Node::Subscene(Subscene {
        id: NodeId(1),
        layer: LayerId(0),
        origin: OpaqueOrigin(vec![42]),
        scene: Arc::new(child),
        transform: Transform {
            xx: Fixed16::from_bits(scale),
            xy: Fixed16::from_bits(shear * 65_536),
            ..Transform::IDENTITY
        },
        clip: Some(Rect::new(Point::ORIGIN, point(width, 4)).expect("clip")),
    }));
    let snapshot = resolve(&page, &MonospaceTextLayout).expect("resolve");
    let inside = point(shear + end - 1, 1);
    let outside = point(shear + end, 1);
    let clip = &snapshot.items().first().expect("retained label").clip;
    assert!(clip.contains(inside), "paint lost the final column");
    assert!(!clip.contains(outside), "paint exceeded the right edge");
    assert_eq!(
        snapshot.hit_test(inside).map(|hit| hit.region),
        Some(HitRegionId(1)),
        "last covered column"
    );
    assert_eq!(snapshot.hit_test(outside), None, "exclusive right edge");
    assert_eq!(
        snapshot.hit_test(point(4 * shear, 4)),
        None,
        "exclusive bottom edge"
    );
}
