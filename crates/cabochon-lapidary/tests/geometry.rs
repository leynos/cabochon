//! Check transforms against exact rational coordinates at the public boundary.

use cabochon_lapidary::{Emu, Fixed16, GeometryOutOfRange, Point, Rect, Transform};
use proptest::prelude::*;
use rstest::rstest;

/// Construct a fixture point from two in-range EMU counts.
fn point(x: i64, y: i64) -> Result<Point, GeometryOutOfRange> {
    Ok(Point {
        x: Emu::from_emu(x)?,
        y: Emu::from_emu(y)?,
    })
}

#[rstest]
#[case(-1, 0, -1)]
#[case(1, 1, 1)]
#[case(-1, -1, -1)]
#[case(3, 2, 2)]
fn round_once_per_axis(#[case] x: i64, #[case] y: i64, #[case] expected: i64) {
    let half = Fixed16::from_bits(32_768);
    let matrix = Transform {
        xx: half,
        xy: half,
        ..Transform::IDENTITY
    };
    let input = point(x, y).expect("small input point");
    assert_eq!(
        matrix.apply(input),
        point(expected, y),
        "incorrect floor of ({x} + {y}) / 2"
    );
}

#[test]
fn opposite_corners_do_not_bound_a_shear() {
    let matrix = Transform {
        xy: Fixed16::from_bits(-65_536),
        ..Transform::IDENTITY
    };
    let first = point(0, 0).expect("origin");
    let end = point(3, 4).expect("exclusive edge");
    let source = Rect::new(first, end).expect("non-empty rectangle");
    let expected = Rect::new(point(-3, 0).expect("left edge"), end);
    assert_eq!(
        matrix.transform_bounds(source),
        expected,
        "the lower left maps to x = -3"
    );
    assert!(!source.contains(end), "exclusive maximum must miss");
    assert!(
        Rect::new(first, first).is_err(),
        "empty bounds have no lattice corner"
    );
}

#[test]
fn exclusive_edge_overflow_is_an_error() {
    let origin = point(0, 0).expect("origin");
    let unit = Rect::new(origin, point(1, 1).expect("unit")).expect("non-empty");
    let matrix = Transform {
        tx: Emu::from_emu(Emu::LIMIT).expect("limit"),
        ..Transform::IDENTITY
    };
    assert_eq!(
        matrix.apply(origin),
        point(Emu::LIMIT, 0),
        "limit is inclusive"
    );
    assert_eq!(
        matrix.transform_bounds(unit),
        Err(GeometryOutOfRange),
        "exclusive edge overflows"
    );
    assert_eq!(
        matrix.apply(unit.max()),
        Err(GeometryOutOfRange),
        "translated point overflows"
    );
}

proptest! {
    #[test]
    fn full_domain_conversion_is_checked(
        x in -Emu::LIMIT..Emu::LIMIT, y in -Emu::LIMIT..Emu::LIMIT,
        a in any::<i32>(), b in any::<i32>(),

    ) {
        let start = point(x, y).expect("generated point");
        let transform = Transform { xx: Fixed16::from_bits(a), xy: Fixed16::from_bits(b), ..Transform::IDENTITY };
        let exact = i128::from(a) * i128::from(x) + i128::from(b) * i128::from(y);
        let floor = exact.div_euclid(65_536);
        let observed = transform.apply(start).map(|p| i128::from(p.x.to_emu()));
        let expected = if floor.abs() <= 1_i128 << 47 { Ok(floor) } else { Err(GeometryOutOfRange) };
        prop_assert_eq!(observed, expected);
    }

    #[test]
    fn every_lattice_point_is_enclosed(
        x in -1_000_000_i64..1_000_000, y in -1_000_000_i64..1_000_000,
        coefficients in any::<[i32; 4]>(), w in 1_i64..9, h in 1_i64..9,
        dx in -1000_i64..1000, dy in -1000_i64..1000,
    ) {
        let [a, b, c, d] = coefficients;
        let start = point(x, y).expect("small origin");
        let end = point(x + w, y + h).expect("small edge");
        let rect = Rect::new(start, end).expect("positive dimensions");
        let shift = point(dx, dy).expect("small translation");
        let matrix = Transform {
            xx: Fixed16::from_bits(a), xy: Fixed16::from_bits(b),
            yx: Fixed16::from_bits(c), yy: Fixed16::from_bits(d),
            tx: shift.x, ty: shift.y,
        };
        let bounds = matrix.transform_bounds(rect).expect("maximum image is below 2^37");
        let mut xs = Vec::new();
        let mut ys = Vec::new();
        for u in x..x+w {
            for v in y..y+h {
                let floor = |i: i32, j: i32, offset: i64| {
                    let total = i128::from(i) * i128::from(u) + i128::from(j) * i128::from(v);
                    total.div_euclid(65_536) + i128::from(offset)
                };
                xs.push(floor(a,b,dx));
                ys.push(floor(c,d,dy));
            }
        }
        for (samples, lower, upper) in [(xs, bounds.min().x, bounds.max().x), (ys, bounds.min().y, bounds.max().y)] {
            prop_assert_eq!(samples.iter().min().copied(), Some(i128::from(lower.to_emu())));
            prop_assert_eq!(samples.iter().max().copied(), Some(i128::from(upper.to_emu()) - 1));
        }
    }
}
