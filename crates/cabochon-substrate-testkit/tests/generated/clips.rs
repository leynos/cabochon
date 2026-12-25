//! Check the integer clip policy for both paint and hits.
//!
//! Axis-aligned clips cover their exact image, and neighbours overlap by at
//! most one unit. For other maps each corner moves by less than two units per
//! axis, so points beyond that distance classify exactly.

use std::sync::Arc;

use cabochon_lapidary::{Emu, Fixed16, Point, Rect, ResolvedScene, Transform, resolve, scene::*};
use cabochon_substrate_testkit::MonospaceTextLayout;
use proptest::prelude::*;

use super::{scene::point, tally::check};

/// Placement of one clipped page holding a hit region and an image.
fn clipped(id: u32, transform: Transform, clip: Rect) -> Option<Node> {
    let bounds = Rect::new(point(-999, -999), point(999, 999)).ok()?;
    let mut page = Scene::blank(bounds);
    let [low, high] = [bounds.min(), bounds.max()];
    page.images.insert(
        ImageId(1),
        ImageResource {
            png: vec![42],
            pixels: [1, 1],
            digest: [0; 32],
            intrinsic: Size {
                width: high.x,
                height: high.y,
            },
        },
    );
    page.root.children = vec![
        Node::Image(ImageNode {
            id: NodeId(1),
            layer: LayerId(0),
            image: ImageId(1),
            bounds,
        }),
        Node::HitRegion(HitRegion {
            id: NodeId(2),
            layer: LayerId(0),
            region: HitRegionId(id),
            path: Path {
                segments: vec![
                    Segment::Move(low),
                    Segment::Line(Point {
                        x: high.x,
                        y: low.y,
                    }),
                    Segment::Line(high),
                    Segment::Line(Point {
                        x: low.x,
                        y: high.y,
                    }),
                ],
                rule: FillRule::NonZero,
            },
        }),
    ];
    Some(Node::Subscene(Subscene {
        id: NodeId(id),
        layer: LayerId(0),
        origin: OpaqueOrigin(Vec::new()),
        transform,
        clip: Some(clip),
        scene: Arc::new(page),
    }))
}

/// Resolve clips that share one placement.
fn place(transform: Transform, clips: &[Rect]) -> Result<ResolvedScene, TestCaseError> {
    let build = || {
        let media = Rect::new(point(-9_999, -9_999), point(9_999, 9_999)).ok()?;
        let mut scene = Scene::blank(media);
        for (id, clip) in (1..).zip(clips) {
            scene.root.children.push(clipped(id, transform, *clip)?);
        }
        Some(scene)
    };
    let scene = build().ok_or_else(|| TestCaseError::fail("invalid fixture"))?;
    resolve(&scene, &MonospaceTextLayout).map_err(|error| TestCaseError::fail(error.to_string()))
}

/// Report which clips admit a point, requiring paint and hits to agree.
fn admitted(snapshot: &ResolvedScene, p: Point) -> Result<Vec<bool>, TestCaseError> {
    let paint: Vec<_> = snapshot
        .items()
        .iter()
        .map(|item| item.clip.contains(p))
        .collect();
    let hits = snapshot.hit_test_all(p);
    for (id, visible) in (1..).zip(&paint) {
        let delivered = hits.iter().any(|hit| hit.region == HitRegionId(id));
        prop_assert_eq!(delivered, *visible, "paint and hit clips differ at {:?}", p);
    }
    Ok(paint)
}

/// A nonzero scale of magnitude at most four.
fn scale() -> impl Strategy<Value = i32> {
    prop_oneof![
        1..=262_144,
        -262_144..=-1,
        Just(32_768),
        Just(-32_768),
        Just(65_536)
    ]
}

#[test]
fn neighbouring_clips_leave_no_gap() {
    let cuts = (-20..=20, 1..=9, 1..=9);
    let strategy = (scale(), any::<bool>(), cuts);
    let minimums = [("overlap", 20), ("exact seam", 10), ("reflected", 20)];
    check(
        &strategy,
        &minimums,
        |tally, (bits, turned, (start, a, b))| {
            let along = Fixed16::from_bits(bits);
            let map = if turned {
                Transform {
                    xx: Fixed16::ZERO,
                    xy: Fixed16::ONE,
                    yx: along,
                    yy: Fixed16::ZERO,
                    ..Transform::IDENTITY
                }
            } else {
                Transform {
                    xx: along,
                    ..Transform::IDENTITY
                }
            };
            let strip = |from: i32, to: i32| {
                Rect::new(point(from, 0), point(to, 4))
                    .map_err(|e| TestCaseError::fail(e.to_string()))
            };
            let clips = [strip(start, start + a)?, strip(start + a, start + a + b)?];
            let snapshot = place(map, &clips)?;
            let ends = [start, start + a + b].map(|x| i64::from(x) * i64::from(bits));
            let (low, high) = (ends[0].min(ends[1]), ends[0].max(ends[1]));
            let mut shared = 0;
            for position in -130_i32..=130 {
                let p = if turned {
                    point(1, position)
                } else {
                    point(position, 1)
                };
                let inside = admitted(&snapshot, p)?;
                let scaled = i64::from(position) * 65_536;
                if (low..high).contains(&scaled) {
                    prop_assert!(inside.contains(&true), "gap at {} for {}", position, bits);
                }
                shared += u32::from(inside.iter().all(|covered| *covered));
            }
            prop_assert!(shared <= 1, "clips share {} columns", shared);
            tally.note("overlap", shared == 1);
            tally.note("exact seam", shared == 0);
            tally.note("reflected", bits < 0);
            Ok(())
        },
    )
    .expect("neighbouring clips");
}

/// Signed distances to the four exact clip edges, scaled by the determinant.
/// A position lies inside the exact clip when none is negative.
fn margins(map: Transform, clip: Rect, at: (i64, i64)) -> [i128; 4] {
    let bits = |value: Fixed16| i128::from(value.to_bits());
    let determinant = bits(map.xx) * bits(map.yy) - bits(map.xy) * bits(map.yx);
    let (across, down) = (
        i128::from(at.0 - map.tx.to_emu()) * 65_536,
        i128::from(at.1 - map.ty.to_emu()) * 65_536,
    );
    // The adjugate maps back to the source without any division.
    let sign = determinant.signum();
    let column = sign * (bits(map.yy) * across - bits(map.xy) * down);
    let row = sign * (bits(map.xx) * down - bits(map.yx) * across);
    let edge = |value: Emu| i128::from(value.to_emu()) * determinant.abs();
    [
        column - edge(clip.min().x),
        edge(clip.max().x) - column,
        row - edge(clip.min().y),
        edge(clip.max().y) - row,
    ]
}

/// Classify a point whose surroundings lie wholly on one side.
fn distant(map: Transform, clip: Rect, p: Point) -> Option<bool> {
    let (x, y) = (p.x.to_emu(), p.y.to_emu());
    let around =
        [(-2, -2), (-2, 2), (2, -2), (2, 2)].map(|(dx, dy)| margins(map, clip, (x + dx, y + dy)));
    if around.iter().flatten().all(|margin| *margin >= 0) {
        return Some(true);
    }
    let beyond = (0..4).any(|edge| {
        around
            .iter()
            .all(|corner| corner.get(edge).is_some_and(|margin| *margin < 0))
    });
    beyond.then_some(false)
}

#[test]
fn general_clips_stay_within_two_units() {
    let matrix = [scale(), scale(), scale(), scale()];
    let sizes = (-20..=20, -20..=20, 2..=30, 2..=30);
    let queries = proptest::collection::vec((-150..=150, -150..=150), 48);
    let strategy = (matrix, (-40..=40, -40..=40), sizes, queries);
    let minimums = [("inside", 20), ("outside", 90), ("turned", 50)];
    check(
        &strategy,
        &minimums,
        |tally, (bits, shift, (x, y, w, h), probes)| {
            let [xx, xy, yx, yy] = bits.map(Fixed16::from_bits);
            let map = Transform {
                xx,
                xy,
                yx,
                yy,
                tx: Emu::from(shift.0),
                ty: Emu::from(shift.1),
            };
            let products =
                [(bits[0], bits[3]), (bits[1], bits[2])].map(|(a, b)| i64::from(a) * i64::from(b));
            prop_assume!(products[0] != products[1]);
            let clip = Rect::new(point(x, y), point(x + 2 * w, y + 2 * h))
                .map_err(|error| TestCaseError::fail(error.to_string()))?;
            let snapshot = place(map, &[clip])?;
            let centre = map
                .apply(point(x + w, y + h))
                .map_err(|error| TestCaseError::fail(error.to_string()))?;
            let (mut inside, mut outside) = (false, false);
            for p in probes.into_iter().map(|(a, b)| point(a, b)).chain([centre]) {
                let actual = admitted(&snapshot, p)?;
                if let Some(wanted) = distant(map, clip, p) {
                    prop_assert_eq!(actual, vec![wanted], "misplaced clip edge near {:?}", p);
                    inside |= wanted;
                    outside |= !wanted;
                }
            }
            tally.note("inside", inside);
            tally.note("outside", outside);
            tally.note("turned", xy != Fixed16::ZERO && yx != Fixed16::ZERO);
            Ok(())
        },
    )
    .expect("general clips");
}
