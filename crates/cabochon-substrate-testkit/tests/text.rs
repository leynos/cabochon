//! Reference glyph, face and caret behaviour for the scene resolver.

use cabochon_lapidary::{
    Emu,
    FontKey,
    FontSet,
    Point,
    TextLayout,
    TextLayoutError,
    scene::{Colour, FontRequest, LanguageTag, TextDirection, TextRun},
};
use cabochon_substrate_testkit::MonospaceTextLayout;
use proptest::prelude::*;
use rstest::{fixture, rstest};

/// Two graphemes, with an acute accent encoded as a combining mark.
#[fixture]
fn sample() -> Result<TextRun, cabochon_lapidary::LengthOutOfRange> {
    Ok(TextRun {
        text: "a\u{301}b".into(),
        font: FontRequest {
            family: "synthetic".into(),
            size: Emu::from_emu(10)?,
        },
        direction: TextDirection::Ltr,
        language: LanguageTag("en".into()),
        colour: Colour {
            red: 0,
            green: 0,
            blue: 0,
            alpha: u16::MAX,
        },
    })
}

#[rstest]
#[case(TextDirection::Ltr,[0,3],[0,3,4])]
#[case(TextDirection::Rtl,[3,0],[4,3,0])]
fn visual_order(
    sample: Result<TextRun, cabochon_lapidary::LengthOutOfRange>,
    #[case] direction: TextDirection,
    #[case] glyphs: [u32; 2],
    #[case] stops: [u32; 3],
) {
    let mut run = sample.expect("test size");
    run.direction = direction;
    let shaped = MonospaceTextLayout.layout(&run).expect("two cells");
    assert_eq!(
        shaped.glyphs.iter().map(|g| g.cluster).collect::<Vec<_>>(),
        glyphs,
        "visual clusters"
    );
    assert_eq!(
        shaped
            .caret_stops
            .iter()
            .map(|s| s.offset)
            .collect::<Vec<_>>(),
        stops,
        "caret inside grapheme"
    );
    assert_eq!(
        shaped
            .caret_stops
            .iter()
            .map(|s| s.origin.x.to_emu())
            .collect::<Vec<_>>(),
        [0, 10, 20],
        "physical advances"
    );
    let bounds = shaped.ink_bounds.expect("ink");
    assert_eq!(bounds.min().y.to_emu(), -10, "ascent");
    assert_eq!(bounds.max().x.to_emu(), 20, "width");
    let mut fonts = FontSet::new();
    shaped
        .retain_fonts(&run.text, &MonospaceTextLayout, &mut fonts)
        .expect("face data");
    assert_eq!(fonts.len(), 1, "repeated face");
}

#[rstest]
fn reject_invalid_layouts(sample: Result<TextRun, cabochon_lapidary::LengthOutOfRange>) {
    let run = sample.expect("test size");
    let mut shaped = MonospaceTextLayout.layout(&run).expect("shape");
    let check = |result: &cabochon_lapidary::ShapedRun| {
        result.retain_fonts(&run.text, &MonospaceTextLayout, &mut FontSet::new())
    };
    shaped.glyphs.first_mut().expect("glyph").font = FontKey(12);
    assert_eq!(
        check(&shaped),
        Err(TextLayoutError::MissingFont(FontKey(12))),
        "unknown face"
    );
    shaped.glyphs.first_mut().expect("glyph").cluster = 2;
    assert_eq!(
        check(&shaped),
        Err(TextLayoutError::InvalidLayout),
        "cluster splits a scalar"
    );
    shaped.glyphs.clear();
    shaped.caret_stops.first_mut().expect("caret").offset = 2;
    assert_eq!(
        check(&shaped),
        Err(TextLayoutError::InvalidLayout),
        "caret splits a scalar"
    );
    shaped.caret_stops.clear();
    assert_eq!(
        check(&shaped),
        Err(TextLayoutError::InvalidLayout),
        "missing caret"
    );
}

#[rstest]
#[case(0, 1, TextLayoutError::InvalidLayout)]
#[case(Emu::LIMIT, 2, TextLayoutError::OutOfRange)]
#[case(1, 65_537, TextLayoutError::OutOfRange)]
fn rejects_unrepresentable_runs(
    sample: Result<TextRun, cabochon_lapidary::LengthOutOfRange>,
    #[case] size: i64,
    #[case] count: usize,
    #[case] error: TextLayoutError,
) {
    let mut run = sample.expect("test size");
    run.text = "x".repeat(count);
    run.font.size = Emu::from_emu(size).expect("font size");
    assert_eq!(MonospaceTextLayout.layout(&run), Err(error), "invalid run");
}

#[rstest]
fn empty_run(sample: Result<TextRun, cabochon_lapidary::LengthOutOfRange>) {
    let mut run = sample.expect("test size");
    run.text.clear();
    let shaped = MonospaceTextLayout.layout(&run).expect("shape empty");
    assert_eq!(shaped.ink_bounds, None, "empty ink");
    assert_eq!(shaped.caret_stops.len(), 1, "initial caret");
    assert_eq!(
        shaped.caret_stops.first().expect("caret").origin,
        Point::ORIGIN,
        "initial point"
    );
}

proptest! {
    #[test]
    fn complete_clusters(parts in prop::collection::vec(prop::sample::select(vec!["a","b\u{301}","👩‍💻","你","🇬🇧"]),0..64),rtl in any::<bool>()){
        let mut run=sample().expect("test size");
        run.text=parts.concat();
        if rtl {run.direction=TextDirection::Rtl;}
        let mut offsets=vec![0usize];
        for part in parts{
            offsets.push(offsets.last().copied().unwrap_or_default()+part.len());
        }
        if rtl {offsets.reverse();}
        let shaped=MonospaceTextLayout.layout(&run).expect("shape");
        let actual=shaped.caret_stops.iter().map(|s|s.offset as usize).collect::<Vec<_>>();
        prop_assert_eq!(actual,offsets,"visual boundary mismatch");
    }
}

use std::cell::RefCell;

use rstest_bdd_macros::{given, scenario, then, when};

/// Observe one layout result without retaining any font service.
type Label = RefCell<(TextRun, Option<cabochon_lapidary::ShapedRun>)>;
/// Errors in the example must fail the scenario.
type Error = Box<dyn std::error::Error>;

#[fixture]
fn label() -> Result<Label, Error> {
    let run = sample()?;
    Ok(RefCell::new((run, None)))
}

#[given("a label containing a joined emoji followed by a letter")]
fn joined(label: &Label) { label.borrow_mut().0.text = "👩‍💻Z".into(); }

#[when("the test adapter shapes the label")]
fn layout(label: &Label) -> Result<(), Error> {
    let (run, shaped) = &mut *label.borrow_mut();
    *shaped = Some(MonospaceTextLayout.layout(run)?);
    Ok(())
}

#[then("the first advance clears the entire emoji")]
fn stops(label: &Label) -> Result<(), Error> {
    let state = label.borrow();
    let shaped = state.1.as_ref().ok_or("missing layout")?;
    let offsets = shaped
        .caret_stops
        .iter()
        .map(|stop| stop.offset)
        .collect::<Vec<_>>();
    pretty_assertions::assert_eq!(offsets, [0, 11, 12], "caret within joined emoji");
    Ok(())
}

#[scenario(path = "tests/features/text.feature")]
fn joined_emoji(label: Result<Label, Error>) -> Result<(), Error> { Ok(()) }
