//! Exercise physical units through the public interchange surface.

use std::cell::Cell;

use cabochon_lapidary::Emu;
use googletest::{expect_that, gtest, matchers::eq};
use rstest::{fixture, rstest};
use rstest_bdd_macros::{given, scenario, then, when};

/// Begin with no imported coordinate so a skipped step cannot pass.
#[fixture]
fn coordinate() -> Cell<Option<Emu>> {
    let initial = None;
    Cell::new(initial)
}

#[given("a point in a source document")]
fn source(coordinate: &Cell<Option<Emu>>) -> Result<(), cabochon_lapidary::LengthParseError> {
    coordinate.set(Some(Emu::parse("1pt")?));
    Ok(())
}

#[when("the coordinate is exported and read again")]
fn exchange(coordinate: &Cell<Option<Emu>>) -> Result<(), Box<dyn std::error::Error>> {
    let original = coordinate.take().ok_or("missing source point")?;
    let encoded = original.to_string();
    pretty_assertions::assert_eq!(encoded, "12700emu", "expected canonical EMU notation");
    coordinate.set(Some(Emu::parse(&encoded)?));
    Ok(())
}

#[then("the destination places it at 12700 EMU")]
fn destination(coordinate: &Cell<Option<Emu>>) {
    assert_eq!(
        coordinate.get().map(Emu::to_emu),
        Some(12_700),
        "point shifted on import"
    );
}

#[scenario(path = "tests/features/length.feature")]
fn point_interchange(coordinate: Cell<Option<Emu>>) {}

#[gtest]
#[rstest]
#[case("72pt")]
#[case("96px")]
#[case("25.4mm")]
fn inch_equivalents(#[case] text: &str) {
    expect_that!(Emu::parse(text).map(Emu::to_emu), eq(Ok(914_400)));
}
