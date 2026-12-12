//! Generate independently scoped, mixed-content scene documents.

use std::sync::Arc;

use cabochon_lapidary::{
    Emu,
    Fixed16,
    Point,
    Rect,
    SceneDecodeError,
    SceneDocument,
    Transform,
    scene::{
        Annotation,
        Colour,
        ColourIntent,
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
        LayerSpec,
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
use proptest::prelude::*;
use rstest::rstest;
use sha2::{Digest, Sha256};

/// The generator produces a square greyscale PNG and its actual digest.
fn raster(pixel_count: u8, size: Emu) -> Result<ImageResource, png::EncodingError> {
    let pixels = [u32::from(pixel_count); 2];
    let mut png = Vec::new();
    let mut writer = png::Encoder::new(&mut png, u32::from(pixel_count), u32::from(pixel_count))
        .write_header()?;
    writer.write_image_data(&vec![127; usize::from(pixel_count).pow(2)])?;
    writer.finish()?;
    Ok(ImageResource {
        digest: Sha256::digest(&png).into(),
        png,
        pixels,
        intrinsic: Size {
            width: size,
            height: size,
        },
    })
}

/// Shared asymmetric channels make channel swaps observable.
const INK: Colour = Colour {
    red: 1,
    green: 2048,
    blue: 65535,
    alpha: 35000,
};

/// Mix every segment type, with distinct control points.
fn contours(edge: Point, rule: FillRule) -> Path {
    let a = Point {
        x: edge.x,
        y: Emu::ZERO,
    };
    let b = Point {
        x: Emu::ZERO,
        y: edge.y,
    };
    Path {
        rule,
        segments: vec![
            Segment::Move(Point::ORIGIN),
            Segment::Line(a),
            Segment::Quadratic(a, edge),
            Segment::Cubic(edge, b, a),
            Segment::Close,
        ],
    }
}

/// Place a path, a hit target, a raster and a text run at each generated level.
fn leaves(scene: &Scene, direction: TextDirection, text: &str) -> Vec<Node> {
    let layer = LayerId(1);
    let edge = scene.page.media.max();
    let stroke = Stroke {
        colour: INK,
        width: edge.x,
        cap: LineCap::Square,
        join: LineJoin::Bevel,
        mitre_limit: Fixed16::from_bits(131_072),
    };
    let run = TextRun {
        text: text.into(),
        font: FontRequest {
            family: "Sans".into(),
            size: edge.x,
        },
        direction,
        language: LanguageTag("ar".into()),
        colour: INK,
    };
    vec![
        Node::Shape(Shape {
            id: NodeId(1),
            layer,
            path: contours(edge, FillRule::EvenOdd),
            paint: Paint {
                fill: Some(INK),
                stroke: Some(stroke),
            },
        }),
        Node::HitRegion(HitRegion {
            id: NodeId(2),
            layer,
            region: HitRegionId(99),
            path: contours(edge, FillRule::NonZero),
        }),
        Node::Image(ImageNode {
            id: NodeId(3),
            layer,
            image: ImageId(77),
            bounds: scene.page.media,
        }),
        Node::Text(TextNode {
            id: NodeId(4),
            layer,
            origin: edge,
            run,
            annotation: Some(Annotation {
                role: SemanticRole::Link,
                label: "Price".into(),
            }),
        }),
    ]
}

/// Generate six nodes per level including the root and an optional embedding.
fn sample(pixel_count: u8, depth: u8, text: &str) -> Result<Scene, Box<dyn std::error::Error>> {
    let size = Emu::from_points(i64::from(pixel_count))?;
    let media = Rect::new(Point::ORIGIN, Point { x: size, y: size })?;
    let mut page = Scene::blank(media);
    page.layers.push(LayerSpec {
        id: LayerId(1),
        name: "Ink".into(),
        visible: true,
        printable: false,
    });
    page.images.insert(ImageId(77), raster(pixel_count, size)?);
    page.root.clip = Some(media);
    page.root.transform = Transform {
        xy: Fixed16::from_bits(-32_768),
        tx: size,
        ..Transform::IDENTITY
    };
    page.root.annotation = Some(Annotation {
        role: SemanticRole::Group,
        label: "Sheet".into(),
    });
    let mut scene = page.clone();
    scene.root.children = leaves(&scene, TextDirection::Rtl, text);
    scene
        .root
        .children
        .push(Node::Group(Group::new(NodeId(5), LayerId(0))));
    for level in 1..depth {
        let child = Arc::new(scene);
        scene = page.clone();
        scene.root.children = leaves(&scene, TextDirection::Ltr, text);
        scene.root.children.push(Node::Subscene(Subscene {
            id: NodeId(5),
            layer: LayerId(0),
            origin: OpaqueOrigin(vec![0, 255, level]),
            transform: Transform {
                ty: size,
                ..Transform::IDENTITY
            },
            clip: Some(media),
            scene: child,
        }));
    }
    Ok(scene)
}

proptest! {
    #[test]
    fn round_trip_every_intent(pixel_count in 1u8..=16, depth in 2u8..=4, text in ".{0,40}") {
        let mut scene=sample(pixel_count,depth,&text).expect("generated scene");
        let media=scene.page.media;
        let print=PrintIntent{trim:media,bleed:media};
        for target in [OutputIntent::Screen,OutputIntent::Document,OutputIntent::Print(print)] {
            for colour in [ColourIntent::Perceptual,ColourIntent::RelativeColorimetric] {
                scene.output_intent=target;
                scene.colour_intent=colour;
                let encoded=SceneDocument::encode(&scene).expect("valid scene");
                let decoded=SceneDocument::decode(&encoded).expect("read generated scene");
                prop_assert_eq!(&decoded,&scene,"scene changed during exchange");
            }
        }
    }
}

#[rstest]
fn malformed_raster_declarations() {
    let scene = sample(1, 1, "a").expect("generate scene");
    let encoded = SceneDocument::encode(&scene).expect("encode");
    let damaged = encoded.replacen("iVBOR", "!!!!?", 1);
    assert_ne!(damaged, encoded, "fixture must include a PNG signature");
    assert_eq!(
        SceneDocument::decode(&damaged),
        Err(SceneDecodeError::Malformed),
        "invalid base64 accepted"
    );
    let mut duplicate = scene;
    let image = duplicate
        .images
        .get(&ImageId(77))
        .expect("fixture image")
        .clone();
    duplicate.images.insert(ImageId(78), image);
    let document = SceneDocument::encode(&duplicate).expect("second image");
    let ambiguous = document.replace(r#""id":78"#, r#""id":77"#);
    assert_ne!(ambiguous, document, "expected second declaration");
    assert_eq!(
        SceneDocument::decode(&ambiguous),
        Err(SceneDecodeError::Malformed),
        "ambiguous raster key"
    );
}

#[rstest]
fn canonical_exchange() {
    let mut scene = sample(1, 1, "a").expect("fixture");
    scene.images.clear();
    scene
        .root
        .children
        .retain(|n| matches!(n, Node::HitRegion(_)));
    let encoded = SceneDocument::encode(&scene).expect("export");
    pretty_assertions::assert_eq!(
        SceneDocument::decode(&encoded),
        Ok(scene),
        "lost hit region"
    );
    insta::assert_snapshot!(encoded);
}

#[rstest]
#[case(r#""width":12700"#, r#""width":140737488355329"#)]
#[case(r#""Cubic":[[12700,12700]"#, r#""Cubic":[[-140737488355329,12700]"#)]
fn reject_out_of_range_drawing_values(#[case] before: &str, #[case] after: &str) {
    let scene = sample(1, 1, "a").expect("generate scene");
    let encoded = SceneDocument::encode(&scene).expect("valid scene");
    let edited = encoded.replacen(before, after, 1);
    assert_ne!(encoded, edited, "expected drawing command in fixture");
    assert_eq!(
        SceneDocument::decode(&edited),
        Err(SceneDecodeError::Malformed),
        "invalid drawing coordinate"
    );
}
