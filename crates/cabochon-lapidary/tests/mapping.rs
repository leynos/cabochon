//! Check quantization at physical, display and page boundaries.

use cabochon_lapidary::{
    BackendPoint,
    DeviceMapping,
    DevicePoint,
    Emu,
    GeometryOutOfRange,
    PageMapping,
    PixelRect,
    Point,
    Rect,
    Scale120,
};
use proptest::prelude::*;
use rstest::rstest;

/// Place a coordinate on both axes to check shared limits.
fn diagonal(raw: i64) -> Result<Point, GeometryOutOfRange> {
    let x = Emu::from_emu(raw)?;
    Ok(Point { x, y: x })
}

#[rstest]
#[case(120, 256)]
#[case(150, 320)]
#[case(180, 384)]
#[case(240, 512)]
fn map_reference_pixel(#[case] scale: u32, #[case] expected: i32) {
    let mapping = DeviceMapping {
        origin: Point::ORIGIN,
        scale: Scale120::new(scale).expect("positive"),
    };
    let p = diagonal(9525).expect("one pixel");
    assert_eq!(
        mapping.to_backend_units(p),
        Ok(BackendPoint {
            x: expected,
            y: expected
        }),
        "reference scale"
    );
}

#[rstest]
#[case(120)]
#[case(150)]
#[case(180)]
#[case(240)]
fn snap_edges_before_adding_the_margin(#[case] steps: u32) {
    let mapping = DeviceMapping {
        origin: Point::ORIGIN,
        scale: Scale120::new(steps).expect("positive scale"),
    };
    let min = diagonal(-1).expect("negative");
    let max = diagonal(1).expect("positive");
    let rect = Rect::new(min, max).expect("straddles origin");
    let snapped = mapping.snap_out(rect);
    assert_eq!(
        snapped,
        PixelRect {
            left: -1,
            top: -1,
            right: 1,
            bottom: 1
        },
        "tiny intervals cover both pixels"
    );
    assert_eq!(
        snapped.dilated_by_one(),
        PixelRect {
            left: -2,
            top: -2,
            right: 2,
            bottom: 2
        },
        "antialiasing margin"
    );
    let exact = Rect::new(min, Point::ORIGIN).expect("ends on boundary");
    assert_eq!(mapping.snap_out(exact).bottom, 0, "exact edge expanded");
}

#[rstest]
#[case(-65_536, false)]
#[case(-65_535, true)]
#[case(65_535, true)]
#[case(65_536, false)]
fn renderer_requires_exact_integers(#[case] units: i64, #[case] accepted: bool) {
    let origin = diagonal(100).expect("origin");
    let page = PageMapping { origin };
    let device = DeviceMapping {
        origin,
        scale: Scale120::new(120).expect("reference scale"),
    };
    let p = diagonal(100 + units * 12_700).expect("page coordinate");
    let d = diagonal(100 + units * 9525).expect("device coordinate");
    assert_eq!(page.to_page_units(p).is_ok(), accepted, "point limit");
    assert_eq!(
        device.to_backend_units(d).is_ok(),
        accepted,
        "display limit"
    );
}

#[rstest]
fn pointer_coordinates_may_leave_the_domain() {
    assert_eq!(Scale120::new(0), None, "zero has no inverse");
    let mapping = DeviceMapping {
        origin: Point::ORIGIN,
        scale: Scale120::new(150).expect("positive scale"),
    };
    let p = DevicePoint::from_pixels(-1, 1);
    let expected = Point {
        x: Emu::from_emu(-7620).expect("negative"),
        y: Emu::from_emu(7620).expect("positive"),
    };
    assert_eq!(
        mapping.device_to_scene(p),
        Ok(expected),
        "pointer axes or scale confused"
    );
    for x in [i64::MAX, Emu::LIMIT] {
        assert_eq!(
            mapping.device_to_scene(DevicePoint::from_pixels(x, 0)),
            Err(GeometryOutOfRange),
            "invalid pointer accepted"
        );
    }
}

/// Compare the production split against the unsplit rational reference.
fn exact_pixel(raw: i64, origin: i64, steps: u32) -> i128 {
    (i128::from(raw - origin) * i128::from(steps)).div_euclid(1_143_000)
}

proptest! {
    #[test]
    fn exact_projection_preserves_scene_points(
        raw in -Emu::LIMIT..=Emu::LIMIT,
        origin in -Emu::LIMIT..=Emu::LIMIT,
        steps in 1u32..=u32::MAX
    ){
        let mapping=DeviceMapping{origin:diagonal(origin).expect("valid origin"),scale:Scale120::new(steps).expect("positive")};
        let p=diagonal(raw).expect("valid point");
        let projected=mapping.scene_to_device(p);
        prop_assert_eq!(i128::from(projected.pixel().0),exact_pixel(raw,origin,steps),"wrong containing pixel");
        prop_assert_eq!(mapping.device_to_scene(projected),Ok(p),"lost subpixel information");
    }

    #[test]
    fn backend_quantizes_once(raw in -900_000_000_i64..900_000_000,steps in 1u32..480){
        let p=diagonal(raw).expect("valid point");
        let mapping=DeviceMapping{origin:Point::ORIGIN,scale:Scale120::new(steps).expect("positive")};
        let page=PageMapping{origin:Point::ORIGIN};
        for (result,expected) in [
            (mapping.to_backend_units(p),exact_pixel(raw*256,0,steps)),
            (page.to_page_units(p),i128::from(raw*256).div_euclid(12_700)),
        ]{
            let valid=expected.unsigned_abs()<16_777_216;
            prop_assert_eq!(result.is_ok(),valid,"renderer range");
            if let Ok(point)=result {
                prop_assert_eq!(i128::from(point.x),expected,"double rounding");
            }
        }
    }
}
