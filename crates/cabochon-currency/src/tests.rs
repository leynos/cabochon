//! Domain boundaries independent of the store and display adapters.
use pretty_assertions::assert_eq;
use proptest::prelude::*;
use rstest::{fixture, rstest};

use super::*;

#[fixture]
fn currency() -> Result<Definition, Error> {
    Definition::parse(include_str!("../currency.selectors"))
}

#[rstest]
#[case(0, "GBP 0.00")]
#[case(-1,"GBP -0.01")]
#[case(i64::MIN, "GBP -92233720368547758.08")]
#[case(i64::MAX, "GBP 92233720368547758.07")]
fn signed_hundredths(
    currency: Result<Definition, Error>,
    #[case] minor: i64,
    #[case] expected: &str,
) -> Result<(), Error> {
    assert_eq!(
        currency?.format("sterling", Minor(minor))?,
        expected,
        "amount signed or rounded incorrectly"
    );
    Ok(())
}

#[rstest]
#[case(1)]
#[case(i64::MAX-2)]
fn refuse_loss(currency: Result<Definition, Error>, #[case] value: i64) -> Result<(), Error> {
    assert_eq!(
        matches!(
            currency?.format("euro", Minor(value)),
            Err(Error::Conversion)
        ),
        true,
        "lossy conversion"
    );
    Ok(())
}

#[rstest]
#[case("GBP", "gbp")]
#[case("1/1", "1/0")]
#[case("1/1", "0/1")]
#[case("amount.read", "amount.replace")]
#[case("sterling", "euro")]
#[case("euro", "")]
#[case("provider", "£")]
#[case("EUR", "EURO")]
fn invalid_declaration(#[case] from: &str, #[case] to: &str) {
    let source = include_str!("../currency.selectors").replace(from, to);
    assert!(
        Definition::parse(&source).is_err(),
        "accepted change to {from}"
    );
}

#[rstest]
fn bounded_diagnostics() {
    let source = "x".repeat(4097);
    let error = Definition::parse(&source).expect_err("oversized source");
    insta::assert_snapshot!(error.to_string(),@"invalid currency declaration at byte 4096");
}

proptest! {
    #[test]
    fn exact_projection(value in any::<i64>(),factor in 1u32..=u32::MAX){
        let p=Presentation::new("local","GBP",factor,factor).expect("identity rate");
        prop_assert_eq!(p.convert(Minor(value)).ok(),Some(Minor(value)),"wide intermediate");
    }
}

#[rstest]
fn stable_names(currency: Result<Definition, Error>) -> Result<(), Error> {
    let spec = currency?;
    assert_eq!(
        spec.views().collect::<Vec<_>>(),
        vec!["euro", "sterling"],
        "unstable discovery"
    );
    assert_eq!(
        matches!(spec.format("absent", Minor(1)), Err(Error::MissingView)),
        true,
        "invented view"
    );
    assert_eq!(
        Presentation::new("", "GBP", 1, 1).is_err(),
        true,
        "empty presentation name"
    );
    Ok(())
}

#[rstest]
#[case(65537)]
#[case(32768)]
fn bounded_extensions(
    currency: Result<Definition, Error>,
    #[case] length: usize,
) -> Result<(), Box<dyn std::error::Error>> {
    let new = Update {
        parent: Parent::Create(vec![255; length]),
        balance: Balance {
            revision: cabochon_store::fresh()?,
            amount: Minor(0),
        },
    };
    let result = currency?.edit(
        &cabochon_store::Project::default(),
        cabochon_store::fresh()?,
        new,
    );
    assert_eq!(
        matches!(result, Err(Error::Malformed)),
        true,
        "provider payload exceeded budget"
    );
    Ok(())
}
