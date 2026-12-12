//! Project the same monetary cell through every output contract.
use std::cell::OnceCell;

use cabochon_burin::{
    AccessibilityWorkstation,
    ClipboardWorkstation,
    HitMapWorkstation,
    InteractiveSurface,
    ParleyTextLayout,
    PdfWorkstation,
    PrintWorkstation,
    RasterRequest,
    RasterWorkstation,
    ThumbnailWorkstation,
    Workstation,
};
use cabochon_currency::{Definition, Minor};
use cabochon_lapidary::{Damage, DeviceMapping, Point, ResolvedScene, Scale120, resolve};
use pretty_assertions::assert_eq;
use rstest::fixture;
use rstest_bdd_macros::{given, scenario, then, when};
type Failure = Box<dyn std::error::Error>;

/// A single resolved page shared across independently checked workstations.
#[derive(Default)]
struct Cell {
    scene: OnceCell<ResolvedScene>,
}

#[fixture]
fn cell() -> Cell {
    // Each scenario owns the selected cell.
    Cell::default()
}

#[given("a sterling balance of 1250 minor units in the euro view")]
fn select(cell: &Cell) -> Result<(), Failure> {
    let provider = Definition::parse(include_str!("../currency.selectors"))?;
    let source = provider.scene("euro", Minor(1250))?;
    let layout = ParleyTextLayout::new(vec![cabochon_fonts::LATIN.into()])?;
    cell.scene
        .set(resolve(&source, &layout)?)
        .map_err(|_| "duplicate scene".into())
}

#[when("the host displays and exports the cell")]
fn export(cell: &Cell) -> Result<(), Failure> {
    let scene = cell.scene.get().ok_or("cell")?;
    let scale = Scale120::new(120).ok_or("scale")?;
    let mapping = DeviceMapping {
        origin: Point::ORIGIN,
        scale,
    };
    let mut screen = InteractiveSurface::new(360, 48)?;
    screen.redraw(scene, &Damage::default(), &mapping)?;
    let request = RasterRequest {
        mapping,
        width: 360,
        height: 48,
    };
    let hit = HitMapWorkstation.render(scene, &request)?;
    assert_eq!(hit.identifiers, vec![1; 360 * 48], "dead area within cell");
    let clipboard = ClipboardWorkstation.render(scene, &scale)?;
    assert_eq!(
        clipboard.pdf,
        PdfWorkstation.render(scene, &())?,
        "clipboard document"
    );
    assert_eq!(
        clipboard.png,
        RasterWorkstation.render(scene, &request)?,
        "clipboard preview"
    );
    let job = PrintWorkstation.render(scene, &())?;
    assert_eq!(job.finishing.trim, scene.media(), "print bounds");
    assert_eq!(job.pdf.starts_with(b"%PDF-"), true, "missing print PDF");
    let thumbnail = ThumbnailWorkstation.render(scene, &180)?;
    assert_eq!(thumbnail.starts_with(b"\x89PNG"), true, "missing thumbnail");
    assert_eq!(
        screen.pixels().iter().any(|p| *p != 0),
        true,
        "empty display"
    );
    Ok(())
}

#[then("the accessible amount is EUR 15.00")]
fn amount(cell: &Cell) -> Result<(), Failure> {
    let scene = cell.scene.get().ok_or("cell")?;
    let bytes = AccessibilityWorkstation.render(scene, &())?;
    let tree: serde_json::Value = serde_json::from_slice(&bytes)?;
    assert_eq!(
        tree.pointer("/contents/0/label"),
        Some(&serde_json::json!("EUR 15.00")),
        "accessible text"
    );
    Ok(())
}

#[scenario(path = "tests/features/amount.feature")]
fn output(cell: Cell) -> Result<(), Failure> { Ok(()) }
