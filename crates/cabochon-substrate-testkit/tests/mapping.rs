//! Verify that display scale cannot alter physical output.

use std::cell::Cell;

use cabochon_lapidary::{BackendPoint, DeviceMapping, Emu, PageMapping, Point, Scale120};
use rstest::fixture;
use rstest_bdd_macros::{given, scenario, then, when};

/// State belongs to one surface and its page export.
#[derive(Default)]
struct Projection {
    /// Source in scene coordinates.
    point: Cell<Option<Point>>,
    /// Output in 1/256 pixels.
    display: Cell<Option<BackendPoint>>,
    /// Output in 1/256 points.
    page: Cell<Option<BackendPoint>>,
}

/// An absent output makes skipped projections observable.
#[fixture]
fn projection() -> Projection {
    Projection {
        point: Cell::default(),
        ..Projection::default()
    }
}

#[given("a scene point one inch from the origin")]
fn source(projection: &Projection) -> Result<(), cabochon_lapidary::LengthOutOfRange> {
    projection.point.set(Some(Point {
        x: Emu::from_inches(1)?,
        y: Emu::ZERO,
    }));
    Ok(())
}

#[when("the host draws at 125 percent and exports to a page")]
fn project(projection: &Projection) -> Result<(), Box<dyn std::error::Error>> {
    let point = projection.point.get().ok_or("missing source")?;
    let display = DeviceMapping {
        origin: Point::ORIGIN,
        scale: Scale120::new(150).ok_or("invalid scale")?,
    };
    let page = PageMapping {
        origin: Point::ORIGIN,
    };
    projection
        .display
        .set(Some(display.to_backend_units(point)?));
    projection.page.set(Some(page.to_page_units(point)?));
    Ok(())
}

#[then("the display position is 120 pixels")]
fn pixels(projection: &Projection) {
    assert_eq!(
        projection.display.get(),
        Some(BackendPoint { x: 120 * 256, y: 0 }),
        "wrong display scale"
    );
}

#[then("the page position is 72 points")]
fn points(projection: &Projection) {
    assert_eq!(
        projection.page.get(),
        Some(BackendPoint { x: 72 * 256, y: 0 }),
        "zoom leaked into print"
    );
}

#[scenario(path = "tests/features/mapping.feature")]
fn independent_targets(projection: Projection) {}
