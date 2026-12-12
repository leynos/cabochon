//! Compare scene validation with independent contour and determinant rules.

use cabochon_lapidary::{
    Emu,
    Fixed16,
    Point,
    Rect,
    Transform,
    scene::{
        FillRule,
        Group,
        HitRegion,
        HitRegionId,
        LayerId,
        Node,
        NodeId,
        Paint,
        Path,
        Scene,
        SceneError,
        Segment,
        Shape,
    },
};
use proptest::prelude::*;

/// Keep generated scenes well within expansion and coordinate limits.
fn blank_scene() -> Result<Scene, Box<dyn std::error::Error>> {
    let end = Emu::from_emu(1_000)?;
    let media = Rect::new(Point::ORIGIN, Point { x: end, y: end })?;
    Ok(Scene::blank(media))
}

/// A close ends the current contour, so the next line needs another move.
fn contour_is_valid(kinds: &[u8]) -> bool {
    let mut has_current_contour = false;
    for kind in kinds {
        match kind {
            0 => has_current_contour = true,
            1 if has_current_contour => {}
            2 if has_current_contour => has_current_contour = false,
            _ => return false,
        }
    }
    true
}

proptest! {
    #[test]
    fn every_contour_sequence_matches_the_public_validation_rule(
        kinds in proptest::collection::vec(0u8..3, 0..80)
    ) {
        let path = Path {
            rule: FillRule::NonZero,
            segments: kinds.iter().map(|kind| match kind {
                0 => Segment::Move(Point::ORIGIN),
                1 => Segment::Line(Point::ORIGIN),
                _ => Segment::Close,
            }).collect(),
        };
        let expected = if contour_is_valid(&kinds) { Ok(()) } else { Err(SceneError::InvalidPath) };
        for is_shape in [false, true] {
            let node = if is_shape {
                Node::Shape(Shape {
                    id: NodeId(1), layer: LayerId(0), path: path.clone(),
                    paint: Paint { fill: None, stroke: None },
                })
            } else {
                Node::HitRegion(HitRegion {
                    id: NodeId(1), layer: LayerId(0), path: path.clone(),
                    region: HitRegionId(1),
                })
            };
            let mut scene = blank_scene().expect("valid scene fixture");
            scene.root.children.push(node);
            prop_assert_eq!(scene.validate(), expected, "wrong contour rule for {:?}, shape={}", kinds, is_shape);
        }
    }

    #[test]
    fn singularity_matches_wide_determinant(
        xx in any::<i32>(), xy in any::<i32>(),
        yx in any::<i32>(), yy in any::<i32>()
    ) {
        let determinant = i128::from(xx) * i128::from(yy)
            - i128::from(xy) * i128::from(yx);
        let matrix = Transform {
            xx: Fixed16::from_bits(xx), xy: Fixed16::from_bits(xy),
            yx: Fixed16::from_bits(yx), yy: Fixed16::from_bits(yy),
            ..Transform::IDENTITY
        };
        let mut scene = blank_scene().expect("valid scene fixture");
        let mut group = Group::new(NodeId(1), LayerId(0));
        group.transform = matrix;
        scene.root.children.push(Node::Group(group));
        let expected = if determinant == 0 { Err(SceneError::SingularTransform) } else { Ok(()) };
        prop_assert_eq!(scene.validate(), expected, "wrong singularity decision for {} {} {} {}", xx, xy, yx, yy);
    }

    #[test]
    fn proportional_rows_are_rejected(
        xx in -100_000i32..100_000, xy in -100_000i32..100_000,
        factor in -10i32..10
    ) {
        let mut scene = blank_scene().expect("valid scene fixture");
        let mut group = Group::new(NodeId(1), LayerId(0));
        group.transform = Transform {
            xx: Fixed16::from_bits(xx), xy: Fixed16::from_bits(xy),
            yx: Fixed16::from_bits(xx * factor), yy: Fixed16::from_bits(xy * factor),
            ..Transform::IDENTITY
        };
        scene.root.children.push(Node::Group(group));
        prop_assert_eq!(scene.validate(), Err(SceneError::SingularTransform),
            "proportional rows escaped singularity check: {}, {}, factor {}", xx, xy, factor);
    }
}
