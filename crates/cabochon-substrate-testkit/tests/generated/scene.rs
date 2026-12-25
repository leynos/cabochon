//! Compose scenes from every node kind, with independent namespaces.

use std::sync::Arc;

use cabochon_lapidary::{Emu, Fixed16, Point, Rect, Transform, scene::*};
use proptest::{collection::vec, option, prelude::*, sample::select};
use sha2::{Digest, Sha256};

/// Integer matrices keep the reference interpretation exact. The set includes
/// a reflection, quarter and eighth turns, a scale and a shear.
const LINEAR: [[i32; 4]; 8] = [
    [1, 0, 0, 1],
    [1, 0, 0, 1],
    [0, -1, 1, 0],
    [-1, 0, 0, 1],
    [2, 0, 0, 1],
    [1, 1, 0, 1],
    [1, -1, 1, 1],
    [0, 1, 1, 0],
];

/// Polygons with known difficult crossings.
const OUTLINES: [&[(i32, i32)]; 5] = [
    &[(0, 0), (60, 0), (60, 60), (0, 60)],
    &[(-30, -30), (50, -10), (0, 50)],
    // Winding two at the centre.
    &[(0, -50), (30, 40), (-50, -15), (50, -15), (-30, 40)],
    // Opposite windings on either side of the crossing.
    &[(-40, -40), (40, 40), (40, -40), (-40, 40)],
    &[(0, 60), (60, 60), (60, 0), (0, 0)],
];

/// Convert integral fixture coordinates.
pub(crate) fn point(x: i32, y: i32) -> Point {
    Point {
        x: Emu::from(x),
        y: Emu::from(y),
    }
}

/// The lattice point just outside a minimum corner, or just inside an
/// exclusive maximum.
pub(crate) fn before(p: Point) -> Option<Point> {
    Some(Point {
        x: Emu::from_emu(p.x.to_emu() - 1).ok()?,
        y: Emu::from_emu(p.y.to_emu() - 1).ok()?,
    })
}

/// Small coordinates make overlaps frequent.
fn position() -> impl Strategy<Value = Point> {
    (-60..=60, -60..=60).prop_map(|(x, y)| point(x, y))
}

/// A non-empty rectangle near the origin.
fn rectangle() -> impl Strategy<Value = Rect> {
    (-60..=40, -60..=40, 1..=90, 1..=90).prop_filter_map("non-empty", |(x, y, w, h)| {
        Rect::new(point(x, y), point(x + w, y + h)).ok()
    })
}

/// An exact matrix with an integral translation.
pub(crate) fn transform() -> impl Strategy<Value = Transform> {
    (select(&LINEAR[..]), -40..=40, -40..=40).prop_map(|([xx, xy, yx, yy], tx, ty)| {
        let fixed = |value: i32| Fixed16::from_bits(value * 65_536);
        Transform {
            xx: fixed(xx),
            xy: fixed(xy),
            yx: fixed(yx),
            yy: fixed(yy),
            tx: Emu::from(tx),
            ty: Emu::from(ty),
        }
    })
}

/// Use one layer that is always active and two with generated policies.
fn layer() -> impl Strategy<Value = LayerId> { select(vec![0, 0, 0, 1, 2]).prop_map(LayerId) }

/// Every channel differs, so an exchange cannot swap them unnoticed.
fn colour() -> impl Strategy<Value = Colour> {
    any::<[u16; 4]>().prop_map(|[red, green, blue, alpha]| Colour {
        red,
        green,
        blue,
        alpha,
    })
}

/// A role and a label that may contain any Unicode text.
fn annotation() -> impl Strategy<Value = Annotation> {
    let roles = select(vec![
        SemanticRole::Group,
        SemanticRole::Text,
        SemanticRole::Heading,
        SemanticRole::Link,
        SemanticRole::Figure,
    ]);
    (roles, ".{0,8}").prop_map(|(role, label)| Annotation { role, label })
}

/// A closed outline, either named or arbitrary.
fn outline() -> impl Strategy<Value = Vec<Segment>> {
    let vertices = prop_oneof![
        select(&OUTLINES[..])
            .prop_map(|named| named.iter().map(|&(x, y)| point(x, y)).collect::<Vec<_>>()),
        vec(position(), 1..7),
    ];
    (vertices, any::<bool>()).prop_map(|(corners, close)| {
        let mut segments = Vec::new();
        for corner in corners {
            segments.push(if segments.is_empty() {
                Segment::Move(corner)
            } else {
                Segment::Line(corner)
            });
        }
        if close {
            segments.push(Segment::Close);
        }
        segments
    })
}

/// Combine up to two outlines, so that holes and double windings occur.
fn polygons() -> impl Strategy<Value = Path> {
    let rules = select(vec![FillRule::NonZero, FillRule::EvenOdd]);
    (vec(outline(), 1..3), rules).prop_map(|(contours, rule)| Path {
        segments: contours.concat(),
        rule,
    })
}

/// Extend a path with both curve kinds.
fn curves() -> impl Strategy<Value = Path> {
    (
        polygons(),
        any::<bool>(),
        [position(), position(), position()],
    )
        .prop_map(|(mut path, curved, [a, b, c])| {
            if curved {
                path.segments.extend([
                    Segment::Move(a),
                    Segment::Quadratic(b, c),
                    Segment::Cubic(a, c, b),
                ]);
            }
            path
        })
}

/// Thin and thick strokes, including mitre limits that dominate the extent.
fn stroke() -> impl Strategy<Value = Stroke> {
    let caps = select(vec![LineCap::Butt, LineCap::Round, LineCap::Square]);
    let joins = select(vec![LineJoin::Mitre, LineJoin::Round, LineJoin::Bevel]);
    (1..=20, 65_536..=655_360, caps, joins, colour()).prop_map(
        |(width, limit, cap, join, colour)| Stroke {
            colour,
            width: Emu::from(width),
            cap,
            join,
            mitre_limit: Fixed16::from_bits(limit),
        },
    )
}

/// Painted outlines with optional fill and stroke.
fn shape() -> impl Strategy<Value = Node> {
    (
        layer(),
        curves(),
        option::of(colour()),
        option::of(stroke()),
    )
        .prop_map(|(layer, path, fill, stroke)| {
            Node::Shape(Shape {
                id: NodeId(0),
                layer,
                path,
                paint: Paint { fill, stroke },
            })
        })
}

/// Invisible polygons, whose winding the reference evaluates exactly.
fn hit() -> impl Strategy<Value = Node> {
    (layer(), polygons(), any::<u32>()).prop_map(|(layer, path, region)| {
        Node::HitRegion(HitRegion {
            id: NodeId(0),
            layer,
            region: HitRegionId(region),
            path,
        })
    })
}

/// Reference one of the two rasters declared by each page.
fn image() -> impl Strategy<Value = Node> {
    (layer(), rectangle(), 1_u32..=2).prop_map(|(layer, bounds, image)| {
        Node::Image(ImageNode {
            id: NodeId(0),
            layer,
            image: ImageId(image),
            bounds,
        })
    })
}

/// Runs in both directions, including empty runs without ink.
fn text() -> impl Strategy<Value = Node> {
    let runs =
        (".{0,6}", 1..=30, any::<bool>(), colour()).prop_map(|(text, size, rtl, colour)| TextRun {
            text,
            font: FontRequest {
                family: "Sans".into(),
                size: Emu::from(size),
            },
            direction: if rtl {
                TextDirection::Rtl
            } else {
                TextDirection::Ltr
            },
            language: LanguageTag(if rtl { "ar" } else { "en" }.into()),
            colour,
        });
    (layer(), position(), runs, option::of(annotation())).prop_map(
        |(layer, origin, run, annotation)| {
            Node::Text(TextNode {
                id: NodeId(0),
                layer,
                origin,
                run,
                annotation,
            })
        },
    )
}

/// A coordinate system with an optional crop and accessible name.
fn group(members: impl Strategy<Value = Vec<Node>>) -> impl Strategy<Value = Group> {
    (
        layer(),
        transform(),
        option::of(rectangle()),
        option::of(annotation()),
        members,
    )
        .prop_map(|(layer, transform, clip, annotation, children)| Group {
            id: NodeId(0),
            layer,
            transform,
            clip,
            annotation,
            children,
        })
}

/// Encode a greyscale raster and declare its actual digest.
fn raster([width, height]: [u8; 2]) -> Result<ImageResource, png::EncodingError> {
    let pixels = [u32::from(width), u32::from(height)];
    let mut png = Vec::new();
    let mut writer =
        png::Encoder::new(&mut png, u32::from(width), u32::from(height)).write_header()?;
    writer.write_image_data(&vec![127; usize::from(width) * usize::from(height)])?;
    writer.finish()?;
    Ok(ImageResource {
        digest: Sha256::digest(&png).into(),
        png,
        pixels,
        intrinsic: Size {
            width: Emu::from(i32::from(width)),
            height: Emu::from(i32::from(height)),
        },
    })
}

/// Two distinct rasters of up to 16 by 16 pixels.
fn images() -> impl Strategy<Value = ImageStore> {
    [[1_u8..=16, 1..=16], [1..=16, 1..=16]].prop_filter_map("encodable", |sizes| {
        let encoded: Result<Vec<_>, _> = sizes.into_iter().map(raster).collect();
        Some((1..).map(ImageId).zip(encoded.ok()?).collect())
    })
}

/// Complete a page around its root. Print boxes nest inside the media.
fn page(roots: impl Strategy<Value = Group>, extent: i32) -> impl Strategy<Value = Scene> {
    let policies = any::<[bool; 4]>();
    (roots, policies, images(), 0..3, any::<bool>()).prop_filter_map(
        "valid media",
        move |(root, [a, b, c, d], images, target, perceptual)| {
            let square = |side: i32| Rect::new(point(-side, -side), point(side, side)).ok();
            let mut scene = Scene::blank(square(extent)?);
            for (id, visible, printable) in [(1, a, b), (2, c, d)] {
                scene.layers.push(LayerSpec {
                    id: LayerId(id),
                    name: format!("layer {id}"),
                    visible,
                    printable,
                });
            }
            scene.root = root;
            scene.images = images;
            scene.output_intent = match target {
                0 => OutputIntent::Screen,
                1 => OutputIntent::Document,
                _ => OutputIntent::Print(PrintIntent {
                    trim: square(extent - 20)?,
                    bleed: square(extent - 10)?,
                }),
            };
            if perceptual {
                scene.colour_intent = ColourIntent::Perceptual;
            }
            Some(scene)
        },
    )
}

/// Restart identifiers in each embedded page, so that they repeat across
/// namespaces but never within one.
fn number(group: &mut Group, next: &mut u32) {
    group.id = fresh(next);
    for child in &mut group.children {
        match child {
            Node::Group(nested) => number(nested, next),
            Node::Shape(node) => node.id = fresh(next),
            Node::Text(node) => node.id = fresh(next),
            Node::Image(node) => node.id = fresh(next),
            Node::HitRegion(node) => node.id = fresh(next),
            Node::Subscene(node) => {
                node.id = fresh(next);
                number(&mut Arc::make_mut(&mut node.scene).root, &mut 0);
            }
        }
    }
}

/// Allocate the next identifier of one page.
const fn fresh(next: &mut u32) -> NodeId {
    let id = NodeId(*next);
    *next += 1;
    id
}

/// Scenes with up to four levels and about 24 nodes.
pub(crate) fn scenes() -> impl Strategy<Value = Scene> {
    let leaf = prop_oneof![7 => hit(), 2 => shape(), 1 => image(), 2 => text()];
    let tree = leaf.prop_recursive(3, 24, 3, |inner| {
        let embedded = page(group(vec(inner.clone(), 0..5)), 200);
        let origins = vec(any::<u8>(), 0..=64);
        prop_oneof![
            group(vec(inner, 1..5)).prop_map(Node::Group),
            (
                layer(),
                origins,
                transform(),
                option::of(rectangle()),
                embedded
            )
                .prop_map(|(layer, origin, transform, clip, scene)| Node::Subscene(
                    Subscene {
                        id: NodeId(0),
                        layer,
                        origin: OpaqueOrigin(origin),
                        transform,
                        clip,
                        scene: Arc::new(scene),
                    }
                )),
        ]
    });
    page(group(vec(tree, 2..8)), 2_000).prop_map(|mut scene| {
        // Hidden roots would empty the scene. Embedded roots cover that case.
        scene.root.layer = LayerId(0);
        number(&mut scene.root, &mut 0);
        scene
    })
}
