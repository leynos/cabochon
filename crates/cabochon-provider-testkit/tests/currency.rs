//! Verify the shared example independently of the provider implementations.

use std::collections::BTreeSet;

use rstest::{fixture, rstest};
use serde_json::{Value, json};

/// One unmodified, language-neutral input for every binding.
#[fixture]
fn example() -> serde_json::Result<Value> {
    let bytes = include_bytes!("../../../tests/fixtures/currency-v1.json");
    serde_json::from_slice(bytes)
}

#[rstest]
fn identities_and_placement(example: serde_json::Result<Value>) {
    let contract = example.expect("parse contract");
    assert_eq!(
        contract.get("version"),
        Some(&json!(1)),
        "wrong fixture generation"
    );
    let mut tokens = BTreeSet::new();
    for path in [
        "/object",
        "/revision",
        "/edit/revision",
        "/embed/document",
        "/embed/placement",
    ] {
        let token = contract
            .pointer(path)
            .and_then(Value::as_str)
            .expect("identity");
        let bytes = u128::from_str_radix(token, 16).expect("hexadecimal identity");
        assert_ne!(bytes, 0, "reserved token at {path}");
        assert_eq!(
            token,
            format!("{bytes:032x}"),
            "non-canonical token at {path}"
        );
        assert!(tokens.insert(bytes), "repeated token at {path}");
    }
    assert_eq!(
        contract.pointer("/embed/source"),
        contract.get("object"),
        "detached source"
    );
    assert_eq!(
        contract.pointer("/embed/follow"),
        Some(&json!("head")),
        "frozen placement"
    );
    assert_eq!(
        contract.pointer("/embed/presentation"),
        contract.pointer("/presentations/1/name"),
        "wrong presentation"
    );
}

#[rstest]
#[case("/minor", "before")]
#[case("/edit/minor", "after")]
fn exact_conversions(example: serde_json::Result<Value>, #[case] path: &str, #[case] phase: &str) {
    let contract = example.expect("parse contract");
    let amount = contract
        .pointer(path)
        .and_then(Value::as_i64)
        .expect("minor units");
    let views = contract
        .get("presentations")
        .and_then(Value::as_array)
        .expect("presentations");
    assert_eq!(views.len(), 2, "missing presentation");
    for view in views {
        let numerator = view
            .get("numerator")
            .and_then(Value::as_i64)
            .expect("numerator");
        let denominator = view
            .get("denominator")
            .and_then(Value::as_i64)
            .expect("denominator");
        assert!(denominator > 0, "non-positive denominator");
        let code = view.get("code").and_then(Value::as_str).expect("currency");
        let text = view
            .get(phase)
            .and_then(Value::as_str)
            .expect("displayed value");
        let displayed = text.strip_prefix(&format!("{code} ")).expect("code prefix");
        let (whole, fraction) = displayed.split_once('.').expect("decimal point");
        assert_eq!(fraction.len(), 2, "wrong decimal places in {text}");
        let minor = format!("{whole}{fraction}")
            .parse::<i64>()
            .expect("display digits");
        assert_eq!(
            i128::from(amount) * i128::from(numerator),
            i128::from(minor) * i128::from(denominator),
            "inexact {text}"
        );
    }
}

#[rstest]
fn selector_and_decision_expectations(example: serde_json::Result<Value>) {
    let contract = example.expect("parse contract");
    assert_eq!(contract.get("base"), Some(&json!("GBP")), "unexpected base");
    assert_eq!(
        contract.pointer("/presentations/0/code"),
        contract.get("base"),
        "missing base presentation"
    );
    assert_eq!(
        contract.pointer("/presentations/1/code"),
        Some(&json!("EUR")),
        "missing converted presentation"
    );
    assert_eq!(
        contract.pointer("/embed/presentation"),
        Some(&json!("euro")),
        "wrong placement choice"
    );
    let methods = json!([
        {"name":"amount.read","input":"unit","result":"currency","access":"read"},
        {"name":"amount.replace","input":"currency","result":"unit","access":"write"}
    ]);
    assert_eq!(
        contract.get("selectors"),
        Some(&methods),
        "selector contract drifted"
    );
    let outcomes = json!({
        "discoveryOnly":"missingGrant","readOnlyWrite":"readOnly",
        "withoutTransaction":"missingTransaction","stale":"conflict",
        "aborted":"before","committed":"after"
    });
    assert_eq!(
        contract.get("outcomes"),
        Some(&outcomes),
        "incorrect transition oracle"
    );
    assert_ne!(
        contract.get("minor"),
        contract.pointer("/edit/minor"),
        "edit must change the amount"
    );
}
