//! Compare incremental publication with independent raster and damage oracles.
use std::cell::OnceCell;

use cabochon_lapidary::damage;
use pretty_assertions::assert_eq;
use rstest_bdd_macros::{given, scenario, then, when};

use super::*;

/// Compare the half-open union of all snapped rectangles to actual writes.
fn check_writes(
    damage: &Damage,
    mapping: DeviceMapping,
    writes: &[std::ops::Range<usize>],
) -> Result<(), Error> {
    let mut permitted = vec![false; 240 * 160];
    for area in &damage.regions {
        let rect = mapping.snap_out(*area).dilated_by_one();
        for y in rect.top.max(0)..rect.bottom.min(160) {
            for x in rect.left.max(0)..rect.right.min(240) {
                let index = usize::try_from(y * 240 + x)?;
                *permitted.get_mut(index).ok_or("invalid projection")? = true;
            }
        }
    }
    let expected = permitted
        .iter()
        .enumerate()
        .filter_map(|(i, write)| write.then_some(i));
    if !writes.iter().cloned().flatten().eq(expected) {
        return Err("publication escaped or missed physical damage".into());
    }
    Ok(())
}

/// Vary transformed text, images, layer policy, and clipping together.
fn document(x: i32, clip: i32, label: &str) -> Result<Scene, Error> {
    build(&Variation {
        x,
        clip,
        region: 5,
        label: label.into(),
        rotated: true,
        printable: true,
        embedded: true,
    })
}

/// Never supply the implementation with a full repaint hint.
fn exercise(edits: &[(i32, i32, &str)]) -> Result<(), Error> {
    let layout = ParleyTextLayout::new(vec![
        cabochon_fonts::LATIN.into(),
        cabochon_fonts::HEBREW.into(),
    ])?;
    let mapping = DeviceMapping {
        origin: Point::ORIGIN,
        scale: Scale120::new(120).ok_or("scale")?,
    };
    let mut display = InteractiveSurface::new(240, 160)?;
    let mut prior = resolve(&document(150, 120, "Test")?, &layout)?;
    display.redraw(&prior, &Damage::default(), &mapping)?;
    for &(x, clip, label) in edits {
        let next = resolve(&document(x, clip, label)?, &layout)?;
        let actual = display.redraw(&next, &Damage::default(), &mapping)?;
        check_writes(&damage(&prior, &next), mapping, &actual.writes)?;
        let mut fresh = InteractiveSurface::new(240, 160)?;
        fresh.redraw(&next, &Damage::default(), &mapping)?;
        if display.pixels() != fresh.pixels() {
            return Err(format!("stale pixels at {x} with clip {clip}").into());
        }
        prior = next;
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(16))]
    #[test]
    fn edit_sequence(edits in prop::collection::vec((-100..350i32,42..140i32,prop::sample::select(vec!["Test","office","AB אב","A\u{301}"])),1..=8)){
        exercise(&edits).map_err(|e|TestCaseError::fail(e.to_string()))?;
    }
}

/// One named sequence spans on-page, edge, entirely outside and back.
#[derive(Default)]
struct Changes {
    /// Edits in application order.
    positions: OnceCell<Vec<(i32, i32, &'static str)>>,
}

#[rstest::fixture]
fn changes() -> Changes {
    // A replay owns its own publication sequence.
    Changes::default()
}

#[given("a rotated embedded label with an image and clipped marker")]
fn initial(changes: &Changes) -> Result<(), Error> {
    document(150, 120, "Test")?.validate()?;
    assert_eq!(changes.positions.get(), None, "unexpected edits");
    Ok(())
}

#[when("the label crosses both page edges and returns with different text")]
fn move_label(changes: &Changes) -> Result<(), Error> {
    changes
        .positions
        .set(vec![
            (50, 120, "Test"),
            (-80, 120, "Test"),
            (300, 80, "AB"),
            (350, 80, "AB"),
            (120, 90, "office"),
            (120, 90, "office"),
        ])
        .map_err(|_| "repeated edit".into())
}

#[then("every frame matches fresh pixels and only snapped damage is written")]
fn published(changes: &Changes) -> Result<(), Error> {
    exercise(changes.positions.get().ok_or("missing edits")?)
}

#[scenario(path = "tests/features/editing.feature")]
fn clipping(changes: Changes) -> Result<(), Error> { Ok(()) }

#[rstest]
fn reject_displaced_text_and_dropped_marker() -> Result<(), Error> {
    let v = Variation {
        x: 108,
        clip: 90,
        region: 15,
        label: "Blue אב".into(),
        rotated: true,
        printable: true,
        embedded: false,
    };
    let page = build(&v)?;
    let engine = ParleyTextLayout::new(vec![
        cabochon_fonts::LATIN.into(),
        cabochon_fonts::HEBREW.into(),
    ])?;
    let scene = resolve(&page, &engine)?;
    let out = sample::render(&page)?;
    let mut marks = observe(out.pdf)?;
    vector(&scene, &marks, true)?;
    let (_, pos) = marks.glyphs.first_mut().ok_or("glyph")?;
    *pos = kurbo::Affine::translate((1., 0.)) * *pos;
    assert_eq!(
        baselines(&scene, &marks).is_err(),
        true,
        "one point shift accepted"
    );
    let mut printed = observe(out.print)?;
    vector(&scene, &printed, true)?;
    printed.paths.clear();
    assert_eq!(
        vector(&scene, &printed, true).is_err(),
        true,
        "lost marker accepted"
    );
    let (_, _, mut data) = pixels(&out.raster)?;
    marker(&v, &data, 1)?;
    data.rotate_right(240 * 4 * 2);
    assert_eq!(
        marker(&v, &data, 1).is_err(),
        true,
        "two-pixel shift accepted"
    );
    Ok(())
}
