//! Exercise injected fonts, visual ordering and physical glyph placement.

use cabochon_burin::{FontLoadError, ParleyTextLayout};
use cabochon_fonts::{ARABIC, CHINESE, HEBREW, LATIN};
use cabochon_lapidary::{
    Emu,
    FontKey,
    TextLayout,
    TextLayoutError,
    scene::{Colour, FontRequest, LanguageTag, TextDirection, TextRun},
};
use rstest::{fixture, rstest};
use unicode_segmentation::UnicodeSegmentation;

/// Build the same isolated font collection for each test.
#[fixture]
fn session() -> Result<ParleyTextLayout, FontLoadError> {
    ParleyTextLayout::new(vec![
        LATIN.into(),
        ARABIC.into(),
        HEBREW.into(),
        CHINESE.into(),
    ])
}

/// Shape at one physical unit per normalized layout unit.
fn label(text: &str) -> TextRun {
    TextRun {
        text: text.into(),
        font: FontRequest {
            family: "Noto Sans".into(),
            size: Emu::from(1024),
        },
        language: LanguageTag("en".into()),
        direction: TextDirection::Ltr,
        colour: Colour {
            red: 0,
            green: 0,
            blue: 0,
            alpha: 65535,
        },
    }
}

#[rstest]
fn no_face_covers_a_split_cluster(session: Result<ParleyTextLayout, FontLoadError>) {
    let engine = session.expect("register static faces");
    assert_eq!(
        engine.layout(&label("a\u{5b0}")),
        Err(TextLayoutError::NoFontCovers),
        "a Latin letter and Hebrew mark lack a shared face"
    );
}

#[rstest]
fn fallback_changes_the_whole_cluster() {
    let engine = ParleyTextLayout::new(vec![HEBREW.into(), LATIN.into()])
        .expect("register primary and fallback");
    let mut run = label(" \u{305}");
    run.font.family = "Noto Sans Hebrew".into();
    let result = engine
        .layout(&run)
        .expect("Latin covers space and overline");
    assert_eq!(result.glyphs.len(), 2, "both base and mark must survive");
    for glyph in result.glyphs {
        assert_eq!(glyph.cluster, 0, "the mark must stay in the base cluster");
        assert_eq!(
            glyph.font,
            FontKey(1),
            "only Latin covers the complete cluster"
        );
    }
}

#[rstest]
#[case("a\u{301}")]
#[case("لا")]
#[case("aאב 12")]
#[case("a你")]
#[case("")]
fn visual_carets(session: Result<ParleyTextLayout, FontLoadError>, #[case] text: &str) {
    let engine = session.expect("register faces");
    let result = engine.layout(&label(text)).expect("shape covered text");
    let stops = result.caret_stops;
    assert!(
        stops.iter().map(|stop| stop.origin.x).is_sorted(),
        "carets out of visual order for {text}"
    );
    let offsets: std::collections::BTreeSet<_> =
        stops.iter().map(|stop| stop.offset as usize).collect();
    let boundaries = text
        .grapheme_indices(true)
        .map(|(offset, _)| offset)
        .chain([text.len()])
        .collect();
    assert_eq!(offsets, boundaries, "incorrect grapheme stops for {text}");
}

#[rstest]
#[case("👩‍💻")]
#[case("♫")]
fn uncovered_text_has_no_invented_glyphs(
    session: Result<ParleyTextLayout, FontLoadError>,
    #[case] text: &str,
) {
    let engine = session.expect("register static faces");
    assert_eq!(
        engine.layout(&label(text)),
        Err(TextLayoutError::NoFontCovers),
        "no face covers {text}"
    );
}

#[rstest]
fn reject_invalid_faces() {
    assert!(
        matches!(ParleyTextLayout::new(vec![]), Err(FontLoadError::Count)),
        "empty collection accepted"
    );
    assert!(
        matches!(
            ParleyTextLayout::new(vec![LATIN.into(), LATIN.into()]),
            Err(FontLoadError::Invalid(FontKey(1)))
        ),
        "duplicate family accepted"
    );
    assert!(
        matches!(
            ParleyTextLayout::new(vec![b"invalid".as_slice().into()]),
            Err(FontLoadError::Invalid(FontKey(0)))
        ),
        "invalid bytes accepted"
    );
}

#[rstest]
fn placement_uses_ink_and_available_faces(session: Result<ParleyTextLayout, FontLoadError>) {
    let engine = session.expect("register static faces");
    let result = engine.layout(&label("a你")).expect("shape two scripts");
    assert!(
        result.ink_bounds.is_some(),
        "visible glyphs must have bounds"
    );
    assert_eq!(
        result.glyphs.iter().map(|g| g.font).collect::<Vec<_>>(),
        [FontKey(0), FontKey(3)],
        "unexpected fallback"
    );
    assert_eq!(
        engine
            .font_data(FontKey(3))
            .as_ref()
            .map(|f| f.bytes.as_ref()),
        Some(CHINESE),
        "wrong face retained"
    );
    let space = engine.layout(&label(" ")).expect("shape a space");
    assert!(space.ink_bounds.is_none(), "space must have no ink");
    assert_eq!(
        engine.layout(&label("a\nb")),
        Err(TextLayoutError::InvalidLayout),
        "line breaks require distinct runs"
    );
}

proptest::proptest! {
    #[test]
    fn bidi_order_matches_unicode(text in "[abcאבג123]{1,28}",rtl in proptest::bool::ANY){
        use unicode_bidi::{Level,ParagraphBidiInfo};
        let engine=session().expect("register static faces");
        let mut run=label(&text);
        let level=if rtl {run.direction=TextDirection::Rtl;Level::rtl()}else{Level::ltr()};
        let oracle=ParagraphBidiInfo::new(&text,Some(level));
        let visual=oracle.reorder_line(0..text.len());
        let result=engine.layout(&run).expect("shape generated scripts");
        let actual:String=result.glyphs.iter().filter_map(|g|text.get(g.cluster as usize..)?.chars().next()).collect();
        proptest::prop_assert_eq!(actual,visual.as_ref(),"visual ordering differs");
        for glyph in result.glyphs{
            let ch=text.get(glyph.cluster as usize..).and_then(|s|s.chars().next()).expect("source character");
            let expected=if ch.is_ascii(){FontKey(0)}else{FontKey(2)};
            proptest::prop_assert_eq!(glyph.font,expected,"unexpected face");
        }
        proptest::prop_assert!(result.caret_stops.iter().map(|c|c.origin.x).is_sorted(),"caret order");
    }
}

#[rstest]
fn reject_invalid_language(session: Result<ParleyTextLayout, FontLoadError>) {
    let mut run = label("a");
    run.language = LanguageTag("!!".into());
    let engine = session.expect("register fonts");
    assert_eq!(
        engine.layout(&run),
        Err(TextLayoutError::InvalidLayout),
        "invalid language tag silently ignored"
    );
}
