//! Establish independent PDF placement and Unicode read-back before export.

#[path = "pdf/recording.rs"]
mod recording;
use kurbo::{
    PathEl::{ClosePath, LineTo, MoveTo},
    Point,
};
use pretty_assertions::assert_eq;
use recording::observe;
use rstest::rstest;

type Error = Box<dyn std::error::Error>;

#[rstest]
fn handwritten_page() -> Result<(), Error> {
    let observed = observe(include_bytes!("pdf/known.pdf").to_vec())?;
    let [clip] = observed.clips.as_slice() else {
        return Err("expected one clipping path".into());
    };
    assert_eq!(
        clip.elements(),
        &[
            MoveTo(Point::new(10., 20.)),
            LineTo(Point::new(70., 20.)),
            LineTo(Point::new(70., 90.)),
            LineTo(Point::new(10., 90.)),
            ClosePath
        ],
        "clip vertices in page coordinates"
    );
    let [path] = observed.paths.as_slice() else {
        return Err("expected one triangle".into());
    };
    assert_eq!(
        path.elements(),
        &[
            MoveTo(Point::new(15., 30.)),
            LineTo(Point::new(45., 40.)),
            LineTo(Point::new(30., 60.)),
            ClosePath
        ],
        "path vertices in page coordinates"
    );
    assert_eq!(
        observed.glyphs,
        vec![(String::from("A"), Point::new(14., 67.))],
        "Helvetica baseline"
    );
    Ok(())
}

#[rstest]
fn reject_garbage() {
    assert!(observe(Vec::new()).is_err(), "missing PDF header accepted");
}

use krilla::{
    Document,
    geom::PathBuilder,
    page::PageSettings,
    text::{Font, GlyphId, KrillaGlyph},
};

/// Keep glyph numbers tied to the hashed font fixtures, independent of shaping.
fn sample() -> Result<Vec<u8>, Error> {
    let mut doc = Document::new();
    let mut page = doc.start_page_with(PageSettings::from_wh(200., 100.).ok_or("invalid sample")?);
    let mut surface = page.surface();
    let mut pb = PathBuilder::new();
    pb.move_to(3.003_906_3, 5.5);
    pb.line_to(55.25, 25.125);
    pb.line_to(3.75, 30.5);
    pb.close();
    surface.draw_path(&pb.finish().ok_or("invalid sample")?);
    let font = Font::new(cabochon_fonts::LATIN.to_vec().into(), 0).ok_or("invalid sample")?;
    let glyph = KrillaGlyph::new(GlyphId::new(66), 0.6, 0., 0., 0., 0..1, None);
    surface.draw_glyphs(
        krilla::geom::Point::from_xy(12.003_906, 31.5),
        &[glyph],
        font.clone(),
        "a",
        12.,
        false,
    );
    let lig = KrillaGlyph::new(GlyphId::new(293), 0.8, 0., 0., 0., 0..3, None);
    surface.draw_glyphs(
        krilla::geom::Point::from_xy(45.25, 42.375),
        &[lig],
        font,
        "ffi",
        12.,
        false,
    );
    let hebrew = Font::new(cabochon_fonts::HEBREW.to_vec().into(), 0).ok_or("invalid sample")?;
    let letters = [
        KrillaGlyph::new(GlyphId::new(5), 0.5, 0., 0., 0., 2..4, None),
        KrillaGlyph::new(GlyphId::new(1), 0.7, 0., 0., 0., 0..2, None),
    ];
    surface.draw_glyphs(
        krilla::geom::Point::from_xy(61.75, 51.125),
        &letters,
        hebrew,
        "אב",
        12.,
        false,
    );
    surface.finish();
    page.finish();
    doc.finish()
        .map_err(|e| format!("PDF generation failed: {e:?}").into())
}

/// Compare observed page points with exact binary fractions supplied to Krilla.
fn within(actual: Point, expected: Point) -> Result<(), Error> {
    if actual.distance(expected) > 0.01 || !actual.is_finite() {
        return Err(format!("{actual:?} outside 0.01 pt of {expected:?}").into());
    }
    Ok(())
}

#[rstest]
fn fractional_positions_and_visual_order() -> Result<(), Error> {
    let observed = observe(sample()?)?;
    let [path] = observed.paths.as_slice() else {
        return Err("expected triangle".into());
    };
    let [MoveTo(a), LineTo(b), LineTo(c), ClosePath] = path.elements() else {
        return Err("triangle changed".into());
    };
    within(*a, Point::new(3.003_906_25, 5.5))?;
    within(*b, Point::new(55.25, 25.125))?;
    within(*c, Point::new(3.75, 30.5))?;
    let expected = [
        ("a", Point::new(12.003_906_25, 31.5)),
        ("ffi", Point::new(45.25, 42.375)),
        ("ב", Point::new(61.75, 51.125)),
        ("א", Point::new(67.75, 51.125)),
    ];
    assert_eq!(observed.glyphs.len(), expected.len(), "glyph count changed");
    for ((text, pos), (label, origin)) in observed.glyphs.iter().zip(expected) {
        assert_eq!(text, label, "wrong ToUnicode entry or paint order");
        within(*pos, origin)?;
    }
    Ok(())
}
#[path = "pdf/export.rs"]
mod export;

#[path = "pdf/parity.rs"]
mod parity;
#[path = "../../cabochon-burin/examples/render_all/sample.rs"]
mod sample;

#[path = "pdf/generated.rs"]
mod generated;
