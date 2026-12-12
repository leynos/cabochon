//! Exercise scene validation at print, image, transform and byte boundaries.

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
use rstest::rstest;

const BYTE_LIMIT: usize = 16 * 1024 * 1024;
const BLACK: Colour = Colour {
    red: 0,
    green: 0,
    blue: 0,
    alpha: u16::MAX,
};

/// Keep every fixture except the stated mutation valid.
fn page() -> Result<Scene, Box<dyn std::error::Error>> {
    let side = Emu::from_emu(1_000)?;
    let media = Rect::new(Point::ORIGIN, Point { x: side, y: side })?;
    Ok(Scene::blank(media))
}

fn point(raw: i64) -> Result<Point, Box<dyn std::error::Error>> {
    let value = Emu::from_emu(raw)?;
    Ok(Point { x: value, y: value })
}

fn shape() -> Result<Shape, Box<dyn std::error::Error>> {
    Ok(Shape {
        id: NodeId(1),
        layer: LayerId(0),
        path: Path {
            rule: FillRule::NonZero,
            segments: vec![Segment::Move(Point::ORIGIN), Segment::Line(point(10)?)],
        },
        paint: Paint {
            fill: Some(BLACK),
            stroke: None,
        },
    })
}

#[rstest]
#[case(0, Ok(()))]
#[case(1, Err(SceneError::InvalidPath))]
fn shape_requires_a_move_before_line(
    #[case] first: usize,
    #[case] expected: Result<(), SceneError>,
) {
    let mut scene = page().expect("valid page");
    let mut shape = shape().expect("valid shape");
    shape.path.segments.drain(..first);
    scene.root.children.push(Node::Shape(shape));
    assert_eq!(
        scene.validate(),
        expected,
        "shape path accepted wrong contour state"
    );
}

#[rstest]
#[case(Fixed16::ZERO, Err(SceneError::InvalidDimensions))]
#[case(Fixed16::ONE, Ok(()))]
fn stroke_mitre_limit_is_at_least_one(
    #[case] mitre_limit: Fixed16,
    #[case] expected: Result<(), SceneError>,
) {
    let mut scene = page().expect("valid page");
    let mut shape = shape().expect("valid shape");
    shape.paint.stroke = Some(Stroke {
        width: Emu::from_emu(1).expect("positive width"),
        colour: BLACK,
        cap: LineCap::Butt,
        join: LineJoin::Mitre,
        mitre_limit,
    });
    scene.root.children.push(Node::Shape(shape));
    assert_eq!(scene.validate(), expected, "wrong mitre limit decision");
}

#[rstest]
fn subscene_rejects_a_singular_placement() {
    let mut scene = page().expect("valid page");
    let mut transform = Transform::IDENTITY;
    transform.xx = Fixed16::ZERO;
    scene.root.children.push(Node::Subscene(Subscene {
        id: NodeId(1),
        layer: LayerId(0),
        origin: OpaqueOrigin(vec![]),
        transform,
        clip: None,
        scene: Arc::new(page().expect("valid embedded page")),
    }));
    assert_eq!(
        scene.validate(),
        Err(SceneError::SingularTransform),
        "singular embedded transform accepted"
    );
}

#[rstest]
#[case(0)]
#[case(1)]
fn reject_print_boxes_outside_their_parent(#[case] fault: u8) {
    let mut scene = page().expect("valid page");
    let trim =
        Rect::new(point(100).expect("trim min"), point(800).expect("trim max")).expect("trim");
    let bleed = if fault == 0 {
        Rect::new(
            point(50).expect("bleed min"),
            point(1_001).expect("bleed max"),
        )
        .expect("bleed exceeds media")
    } else {
        Rect::new(
            point(200).expect("offset min"),
            point(900).expect("offset max"),
        )
        .expect("offset bleed")
    };
    scene.output_intent = OutputIntent::Print(PrintIntent { trim, bleed });
    assert_eq!(
        scene.validate(),
        Err(SceneError::InvalidDimensions),
        "escaped print box accepted"
    );
}

#[rstest]
#[case(0, 0)]
#[case(0, -1)]
#[case(1, 0)]
#[case(1, -1)]
fn reject_nonpositive_intrinsic_axes(#[case] axis: u8, #[case] raw: i64) {
    let mut scene = page().expect("valid page");
    let mut intrinsic = Size {
        width: Emu::from_emu(1).expect("width"),
        height: Emu::from_emu(1).expect("height"),
    };
    if axis == 0 {
        intrinsic.width = Emu::from_emu(raw).expect("width fault");
    } else {
        intrinsic.height = Emu::from_emu(raw).expect("height fault");
    }
    scene.images.insert(
        ImageId(1),
        ImageResource {
            png: vec![0],
            pixels: [1, 1],
            intrinsic,
            digest: [0; 32],
        },
    );
    scene.root.children.push(Node::Image(ImageNode {
        id: NodeId(1),
        layer: LayerId(0),
        image: ImageId(1),
        bounds: scene.page.media,
    }));
    assert_eq!(
        scene.validate(),
        Err(SceneError::InvalidDimensions),
        "invalid raster intrinsic axis accepted"
    );
}

#[rstest]
#[case(false, Ok(()))]
#[case(true, Err(SceneError::LimitExceeded))]
fn opaque_origin_bytes_use_the_shared_budget(
    #[case] extra_byte: bool,
    #[case] expected: Result<(), SceneError>,
) {
    let mut scene = page().expect("valid page");
    scene.layers.first_mut().expect("default layer").name =
        "n".repeat(BYTE_LIMIT - 64 - 7 + usize::from(extra_byte));
    scene.root.children.push(Node::Subscene(Subscene {
        id: NodeId(1),
        layer: LayerId(0),
        origin: OpaqueOrigin(vec![1; 64]),
        transform: Transform::IDENTITY,
        clip: None,
        scene: Arc::new(page().expect("valid embedded page")),
    }));
    assert_eq!(
        scene.validate(),
        expected,
        "opaque provenance bytes escaped shared budget"
    );
}

#[rstest]
#[case(false, Ok(()))]
#[case(true, Err(SceneError::LimitExceeded))]
fn text_bytes_use_the_shared_budget(
    #[case] extra_byte: bool,
    #[case] expected: Result<(), SceneError>,
) {
    let mut scene = page().expect("valid page");
    let fixed = 7 + 1 + 1 + 1;
    let bytes = BYTE_LIMIT - fixed + usize::from(extra_byte);
    scene.root.children.push(Node::Text(TextNode {
        id: NodeId(1),
        layer: LayerId(0),
        origin: Point::ORIGIN,
        annotation: Some(Annotation {
            role: SemanticRole::Text,
            label: "a".into(),
        }),
        run: TextRun {
            text: "t".repeat(bytes),
            font: FontRequest {
                family: "f".into(),
                size: Emu::from_emu(1).expect("size"),
            },
            language: LanguageTag("e".into()),
            direction: TextDirection::Ltr,
            colour: BLACK,
        },
    }));
    assert_eq!(
        scene.validate(),
        expected,
        "text payload charge differed at byte boundary"
    );
}

#[rstest]
#[case(false, Ok(()))]
#[case(true, Err(SceneError::LimitExceeded))]
fn group_annotation_uses_the_shared_budget(
    #[case] extra_byte: bool,
    #[case] expected: Result<(), SceneError>,
) {
    let mut scene = page().expect("valid page");
    let mut group = Group::new(NodeId(1), LayerId(0));
    group.annotation = Some(Annotation {
        role: SemanticRole::Group,
        label: "a".repeat(BYTE_LIMIT - 7 + usize::from(extra_byte)),
    });
    scene.root.children.push(Node::Group(group));
    assert_eq!(
        scene.validate(),
        expected,
        "group annotation charge differed at byte boundary"
    );
}
