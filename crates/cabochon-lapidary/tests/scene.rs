//! Verify reference and expansion limits through the public scene boundary.

use std::sync::Arc;

use cabochon_lapidary::{
    Emu,
    Fixed16,
    Point,
    Rect,
    Transform,
    scene::{
        Annotation,
        Colour,
        FillRule,
        FontRequest,
        Group,
        HitRegion,
        HitRegionId,
        ImageId,
        ImageNode,
        ImageResource,
        LanguageTag,
        LayerId,
        LineCap,
        LineJoin,
        Node,
        NodeId,
        OpaqueOrigin,
        OutputIntent,
        Paint,
        Path,
        PrintIntent,
        Scene,
        SceneError,
        Segment,
        SemanticRole,
        Shape,
        Size,
        Stroke,
        Subscene,
        TextDirection,
        TextNode,
        TextRun,
    },
};
use rstest::{fixture, rstest};

/// Give every test a valid one-inch page and the default layer.
#[fixture]
fn page() -> Result<Scene, Box<dyn std::error::Error>> {
    let side = Emu::from_inches(1)?;
    let bounds = Rect::new(Point::ORIGIN, Point { x: side, y: side })?;
    Ok(Scene::blank(bounds))
}

#[rstest]
#[case(0, SceneError::DuplicateNode)]
#[case(1, SceneError::MissingLayer)]
#[case(2, SceneError::SingularTransform)]
fn reject_invalid_groups(
    page: Result<Scene, Box<dyn std::error::Error>>,
    #[case] fault: u8,
    #[case] error: SceneError,
) {
    let mut scene = page.expect("valid page");
    let mut group = Group::new(NodeId(1), LayerId(0));
    match fault {
        0 => group.id = scene.root.id,
        1 => group.layer = LayerId(1),
        _ => group.transform.xx = Fixed16::ZERO,
    }
    scene.root.children.push(Node::Group(group));
    assert_eq!(scene.validate(), Err(error), "invalid group accepted");
}

#[rstest]
fn resources_are_local(page: Result<Scene, Box<dyn std::error::Error>>) {
    let mut scene = page.expect("valid page");
    let mut child = scene.clone();
    scene
        .images
        .insert(ImageId(0), raster(scene.page.media.max().x));
    child.root.children.push(Node::Image(ImageNode {
        id: NodeId(1),
        layer: LayerId(0),
        image: ImageId(0),
        bounds: scene.page.media,
    }));
    scene.root.children.push(Node::Subscene(Subscene {
        id: NodeId(1),
        layer: LayerId(0),
        origin: OpaqueOrigin(vec![0; 64]),
        transform: Transform::IDENTITY,
        clip: None,
        scene: Arc::new(child),
    }));
    assert_eq!(
        scene.validate(),
        Err(SceneError::MissingImage),
        "missing child image"
    );
}

/// Header declarations suffice here because the renderer owns decoding.
fn raster(side: Emu) -> ImageResource {
    ImageResource {
        png: vec![1],
        pixels: [1, 1],
        intrinsic: Size {
            width: side,
            height: side,
        },
        digest: [0; 32],
    }
}

#[rstest]
#[case(0, 1, Err(SceneError::InvalidDimensions))]
#[case(1, 16 * 1024 * 1024 - 7, Ok(()))]
#[case(1, 16 * 1024 * 1024 - 6, Err(SceneError::LimitExceeded))]
fn image_budget_includes_layer_names(
    page: Result<Scene, Box<dyn std::error::Error>>,
    #[case] pixels: u32,
    #[case] bytes: usize,
    #[case] expected: Result<(), SceneError>,
) {
    let mut scene = page.expect("valid page");
    let mut image = raster(scene.page.media.max().x);
    image.pixels = [pixels, 1];
    image.png.resize(bytes, 0);
    scene.images.insert(ImageId(0), image);
    scene.root.children.push(Node::Image(ImageNode {
        id: NodeId(1),
        layer: LayerId(0),
        image: ImageId(0),
        bounds: scene.page.media,
    }));
    assert_eq!(scene.validate(), expected, "incorrect raster accounting");
}

#[rstest]
fn print_and_layer_policy(page: Result<Scene, Box<dyn std::error::Error>>) {
    let mut scene = page.expect("valid page");
    let media = scene.page.media;
    let side = Emu::from_points(1).expect("point");
    let smaller = Rect::new(Point::ORIGIN, Point { x: side, y: side }).expect("small box");
    scene.output_intent = OutputIntent::Print(PrintIntent {
        trim: media,
        bleed: smaller,
    });
    assert_eq!(
        scene.validate(),
        Err(SceneError::InvalidDimensions),
        "trim escaped bleed"
    );
    scene.output_intent = OutputIntent::Print(PrintIntent {
        trim: smaller,
        bleed: media,
    });
    assert_eq!(scene.validate(), Ok(()), "coincident edges allowed");
    scene.layers.extend_from_within(..);
    assert_eq!(
        scene.validate(),
        Err(SceneError::DuplicateLayer),
        "ambiguous visibility"
    );
}

/// Black ink for tests independent of gamut mapping.
const BLACK: Colour = Colour {
    red: 0,
    green: 0,
    blue: 0,
    alpha: u16::MAX,
};

#[rstest]
#[case(0, true, Err(SceneError::InvalidDimensions))]
#[case(1, true, Ok(()))]
#[case(1, false, Ok(()))]
fn text_needs_positive_size(
    page: Result<Scene, Box<dyn std::error::Error>>,
    #[case] points: i64,
    #[case] annotated: bool,
    #[case] expected: Result<(), SceneError>,
) {
    let mut scene = page.expect("valid page");
    scene.root.annotation = Some(Annotation {
        role: SemanticRole::Heading,
        label: "Title".into(),
    });
    scene.root.children.push(Node::Text(TextNode {
        id: NodeId(1),
        layer: LayerId(0),
        origin: Point::ORIGIN,
        annotation: scene.root.annotation.clone().filter(|_| annotated),
        run: TextRun {
            text: "Title".into(),
            font: FontRequest {
                family: "Sans".into(),
                size: Emu::from_points(points).expect("size"),
            },
            language: LanguageTag("en".into()),
            direction: TextDirection::Ltr,
            colour: BLACK,
        },
    }));
    assert_eq!(scene.validate(), expected, "wrong text size check");
}

#[rstest]
#[case(Some(0), false, Err(SceneError::InvalidDimensions))]
#[case(Some(1), false, Ok(()))]
#[case(Some(1), true, Err(SceneError::InvalidPath))]
#[case(None, false, Ok(()))]
fn paths_need_a_current_contour(
    page: Result<Scene, Box<dyn std::error::Error>>,
    #[case] width: Option<i64>,
    #[case] has_stray_line: bool,
    #[case] expected: Result<(), SceneError>,
) {
    let mut scene = page.expect("valid page");
    let end = scene.page.media.max();
    let mut path = Path {
        rule: FillRule::EvenOdd,
        segments: vec![
            Segment::Move(Point::ORIGIN),
            Segment::Line(end),
            Segment::Close,
        ],
    };
    let stroke = width.map(|points| Stroke {
        width: Emu::from_points(points).expect("width"),
        colour: BLACK,
        cap: LineCap::Round,
        join: LineJoin::Mitre,
        mitre_limit: Fixed16::ONE,
    });
    scene.root.children.push(Node::Shape(Shape {
        id: NodeId(1),
        layer: LayerId(0),
        path: path.clone(),
        paint: Paint {
            fill: Some(BLACK),
            stroke,
        },
    }));
    if has_stray_line {
        path.segments.push(Segment::Line(end));
    }
    scene.root.children.push(Node::HitRegion(HitRegion {
        id: NodeId(2),
        layer: LayerId(0),
        path,
        region: HitRegionId(9),
    }));
    assert_eq!(scene.validate(), expected, "unexpected path validation");
}

/// Place one shared page at multiple instance identifiers.
fn instance(child: &Arc<Scene>, id: u32, bytes: usize) -> Node {
    Node::Subscene(Subscene {
        id: NodeId(id),
        layer: LayerId(0),
        origin: OpaqueOrigin(vec![0; bytes]),
        transform: Transform::IDENTITY,
        clip: None,
        scene: Arc::clone(child),
    })
}

#[rstest]
#[case(64, 1, Ok(()))]
#[case(65, 1, Err(SceneError::OriginTooLong))]
#[case(64, 2, Err(SceneError::LimitExceeded))]
fn charge_each_instance(
    page: Result<Scene, Box<dyn std::error::Error>>,
    #[case] bytes: usize,
    #[case] copies: u32,
    #[case] expected: Result<(), SceneError>,
) {
    let mut scene = page.expect("valid page");
    let mut child = scene.clone();
    child.root.children.push(Node::HitRegion(HitRegion {
        id: NodeId(1),
        layer: LayerId(0),
        region: HitRegionId(1),
        path: Path {
            rule: FillRule::NonZero,
            segments: vec![Segment::Move(Point::ORIGIN); 32_768],
        },
    }));
    let shared = Arc::new(child);
    scene.root.children = (1..=copies)
        .map(|id| instance(&shared, id, bytes))
        .collect();
    assert_eq!(scene.validate(), expected, "wrong per-placement budget");
}

#[rstest]
fn depth_includes_embedded_roots(page: Result<Scene, Box<dyn std::error::Error>>) {
    let blank = page.expect("valid page");
    let mut scene = blank.clone();
    for depth in 2..=17 {
        let child = Arc::new(scene);
        scene = blank.clone();
        scene.root.children.push(instance(&child, 1, 0));
        let expected = if depth == 17 {
            Err(SceneError::LimitExceeded)
        } else {
            Ok(())
        };
        assert_eq!(scene.validate(), expected, "wrong depth check at {depth}");
    }
}

proptest::proptest! {
    #[test]
    fn distinct_siblings_share_a_namespace(ids in proptest::collection::btree_set(1u32..=u32::MAX, 1..64)) {
        let mut scene = page::default().expect("valid page");
        scene.root.children = ids.into_iter()
            .map(|id| Node::Group(Group::new(NodeId(id), LayerId(0)))).collect();
        proptest::prop_assert_eq!(scene.validate(), Ok(()), "distinct identifiers collided");
        scene.root.children.extend_from_within(..1);
        proptest::prop_assert_eq!(scene.validate(), Err(SceneError::DuplicateNode), "duplicate survived");
    }
}
