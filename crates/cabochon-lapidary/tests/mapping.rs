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

#[rstest]
#[case(120, Point { x: Emu::from_emu(100).expect("x"), y: Emu::from_emu(-200).expect("y") })]
#[case(180, Point { x: Emu::from_emu(-300).expect("x"), y: Emu::from_emu(700).expect("y") })]
fn independent_origins_keep_axes_separate(#[case] steps: u32, #[case] origin: Point) {
    let scene_point = Point {
        x: Emu::from_emu(19_150).expect("scene x"),
        y: Emu::from_emu(-9_625).expect("scene y"),
    };
    let device = DeviceMapping {
        origin,
        scale: Scale120::new(steps).expect("positive scale"),
    };
    let page = PageMapping { origin };
    let expected_x = exact_pixel(scene_point.x.to_emu(), origin.x.to_emu(), steps);
    let expected_y = exact_pixel(scene_point.y.to_emu(), origin.y.to_emu(), steps);
    let pixel = device.scene_to_device(scene_point);
    assert_eq!(
        pixel.pixel(),
        (
            i64::try_from(expected_x).expect("small x pixel"),
            i64::try_from(expected_y).expect("small y pixel")
        ),
        "per-axis device position must use the matching origin"
    );
    assert_eq!(
        device.device_to_scene(pixel),
        Ok(scene_point),
        "inverse must preserve both independently shifted axes"
    );
    assert_eq!(
        device.to_backend_units(scene_point),
        Ok(BackendPoint {
            x: ((i128::from(scene_point.x.to_emu() - origin.x.to_emu()) * i128::from(steps) * 256)
                .div_euclid(1_143_000))
            .try_into()
            .expect("small backend coordinate"),
            y: ((i128::from(scene_point.y.to_emu() - origin.y.to_emu()) * i128::from(steps) * 256)
                .div_euclid(1_143_000))
            .try_into()
            .expect("small backend coordinate"),
        }),
        "backend units must use the matching origin"
    );
    let page_x = (i128::from(scene_point.x.to_emu() - origin.x.to_emu()) * 256).div_euclid(12_700);
    let page_y = (i128::from(scene_point.y.to_emu() - origin.y.to_emu()) * 256).div_euclid(12_700);
    assert_eq!(
        page.to_page_units(scene_point),
        Ok(BackendPoint {
            x: i32::try_from(page_x).expect("small page x"),
            y: i32::try_from(page_y).expect("small page y")
        }),
        "page units must use the matching origin"
    );
    let bounds = Rect::new(
        scene_point,
        Point {
            x: Emu::from_emu(28_675).expect("max x"),
            y: Emu::from_emu(100).expect("max y"),
        },
    )
    .expect("positive rect");
    let upper_x = i128::from(bounds.max().x.to_emu() - origin.x.to_emu()) * i128::from(steps);
    let upper_y = i128::from(bounds.max().y.to_emu() - origin.y.to_emu()) * i128::from(steps);
    assert_eq!(
        device.snap_out(bounds),
        PixelRect {
            left: i64::try_from(expected_x).expect("small left pixel"),
            top: i64::try_from(expected_y).expect("small top pixel"),
            right: i64::try_from(-(-upper_x).div_euclid(1_143_000)).expect("small right pixel"),
            bottom: i64::try_from(-(-upper_y).div_euclid(1_143_000)).expect("small bottom pixel"),
        },
        "snapped rectangle must retain independent origins on all edges"
    );
}

#[rstest]
fn dilation_saturates_at_signed_limits() {
    let bounds = PixelRect {
        left: i64::MIN,
        top: i64::MIN,
        right: i64::MAX,
        bottom: i64::MAX,
    };
    assert_eq!(
        bounds.dilated_by_one(),
        bounds,
        "dilation must saturate at integer limits"
    );
}

/// Compare the production split against the unsplit rational reference.
fn exact_pixel(raw: i64, origin: i64, steps: u32) -> i128 {
    (i128::from(raw - origin) * i128::from(steps)).div_euclid(1_143_000)
}

proptest! {
    #[test]
    fn exact_projection_preserves_scene_points(
        raw_x in -Emu::LIMIT..=Emu::LIMIT,
        origin_x in -Emu::LIMIT..=Emu::LIMIT,
        raw_y in -Emu::LIMIT..=Emu::LIMIT,
        origin_y in -Emu::LIMIT..=Emu::LIMIT,
        steps in 1u32..=u32::MAX
    ){
        let mapping=DeviceMapping{
            origin:Point {x:Emu::from_emu(origin_x).expect("origin x"),y:Emu::from_emu(origin_y).expect("origin y")},
            scale:Scale120::new(steps).expect("positive")
        };
        let p=Point {x:Emu::from_emu(raw_x).expect("scene x"),y:Emu::from_emu(raw_y).expect("scene y")};
        let projected=mapping.scene_to_device(p);
        prop_assert_eq!(i128::from(projected.pixel().0),exact_pixel(raw_x,origin_x,steps),"wrong containing x pixel");
        prop_assert_eq!(i128::from(projected.pixel().1),exact_pixel(raw_y,origin_y,steps),"wrong containing y pixel");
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
