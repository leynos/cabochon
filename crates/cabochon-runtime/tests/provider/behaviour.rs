//! Exercise the kit as an external provider author would.

use std::cell::RefCell;

use rstest::fixture;
use rstest_bdd_macros::{given, scenario, then, when};

use super::{Driver, Error, Fixture, Methods, Provider, sample, verify};

/// Disposable host and independent contract expectations.
type Example = RefCell<(Provider, Fixture<Methods, u8>)>;

#[fixture]
fn example() -> Result<Example, Error> {
    let seeded = sample()?;
    Ok(RefCell::new(seeded))
}

#[given("an editable byte with an opaque extension")]
fn seeded(example: &Example) -> Result<(), Error> {
    let view = example.borrow().0.read()?;
    assert_eq!(view.extension, [0, 255], "extension must exist at setup");
    Ok(())
}

#[when("the external provider suite runs")]
fn exercise(example: &Example) -> Result<(), Error> {
    let (provider, fixture) = &mut *example.borrow_mut();
    verify(provider, fixture).map_err(|e| e.to_string().into())
}

#[then("only the committed edit survives")]
fn committed(example: &Example) -> Result<(), Error> {
    let view = example.borrow().0.read()?;
    assert_eq!(view.value, 9, "wrong edit visible");
    assert_eq!(view.extension, [0, 255], "lost opaque extension");
    Ok(())
}

#[scenario(path = "tests/features/provider.feature")]
fn conformance(example: Result<Example, Error>) -> Result<(), Error> { Ok(()) }
