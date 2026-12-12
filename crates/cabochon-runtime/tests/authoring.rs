//! Compare independent currency authoring routes over a common public host.

#[path = "authoring/behaviour.rs"]
mod behaviour;
use std::io::Write;

use cabochon_runtime::{Access, Kind, Registration, Registry};
use pretty_assertions::assert_eq;
use rstest::rstest;

#[path = "authoring/direct.rs"]
mod direct;
#[path = "authoring/syntax.rs"]
mod syntax;

#[path = "authoring/dynamic.rs"]
mod dynamic;

/// Candidate declarations are static inputs to the linked registry.
struct Definition {
    dynamic: Option<Box<dynamic::Methods>>,
    provider: &'static str,
    base: &'static str,
    read: &'static str,
    write: &'static str,
    views: Vec<Presentation>,
}

/// A named exact conversion from the base amount.
#[derive(Debug, Eq, PartialEq)]
struct Presentation {
    name: &'static str,
    code: &'static str,
    numerator: u32,
    denominator: u32,
}

/// Application boundary for this test executable.
type Error = Box<dyn std::error::Error>;

impl Presentation {
    /// Keep the same field order as an authored view.
    const fn new(name: &'static str, code: &'static str, numerator: u32, denominator: u32) -> Self {
        Self {
            name,
            code,
            numerator,
            denominator,
        }
    }

    /// The comparison requires exact output in minor units.
    fn display(&self, minor: i64) -> Result<String, Error> {
        let scaled = i128::from(minor) * i128::from(self.numerator);
        let divisor = i128::from(self.denominator);
        if scaled.checked_rem(divisor) != Some(0) {
            return Err("non-integral conversion".into());
        }
        let converted = scaled.checked_div(divisor).ok_or("invalid rate")?;
        let sign = if converted < 0 { "-" } else { "" };
        let amount = converted.abs();
        let whole = amount.div_euclid(100);
        let fraction = amount.rem_euclid(100);
        Ok(format!("{} {sign}{whole}.{fraction:02}", self.code))
    }
}

impl Definition {
    /// Link the two typed operations only after validating base and views.
    fn registry(&self) -> Result<Registry, Error> {
        if self.base != "GBP" || self.views.is_empty() {
            return Err("unsupported base or missing views".into());
        }
        let mut names = std::collections::BTreeSet::new();
        for view in &self.views {
            if !names.insert(view.name) || view.denominator == 0 {
                return Err("duplicate view or zero denominator".into());
            }
        }
        Ok(Registry::from_entries([
            Registration {
                provider: self.provider,
                selector: self.read,
                access: Access::Read,
                input: Kind::Unit,
                result: Kind::Currency,
            },
            Registration {
                provider: self.provider,
                selector: self.write,
                access: Access::Write,
                input: Kind::Currency,
                result: Kind::Unit,
            },
        ])?)
    }
}

/// Compact selector declaration sample.
const COMPACT: &str = include_str!("authoring/currency.selectors");
/// Objective Rust-shaped sample.
const OBJECTIVE: &str = include_str!("authoring/currency.objective");

#[path = "authoring/host.rs"]
mod host;
use cabochon_enfilade::{Change, History, Mutation, ObjectId, Payload, ProviderId, Revision};
use cabochon_provider_testkit::{Driver, Fixture, Request, verify};
use cabochon_runtime::Denial;
use host::{Amount, Host, token};
use serde::{Deserialize, Serialize};

/// Only the host reads expected results.
#[derive(Deserialize)]
struct Example {
    object: String,
    provider: String,
    revision: String,
    base: String,
    minor: i64,
    extension: Extension,
    edit: Edit,
    embed: Placement,
    presentations: Vec<Expected>,
}

/// Opaque bytes from a future provider.
#[derive(Deserialize)]
struct Extension {
    future: Vec<u8>,
}

/// Host-controlled replacement publication.
#[derive(Deserialize)]
struct Edit {
    minor: i64,
    revision: String,
}

/// The document holds a reference, never a cached amount.
#[derive(Deserialize, Serialize, Debug, PartialEq, Eq)]
struct Placement {
    document: String,
    #[serde(rename = "placement")]
    id: String,
    source: String,
    presentation: String,
    follow: String,
}

/// Example outputs independent of any authored rate.
#[derive(Deserialize)]
struct Expected {
    name: String,
    before: String,
    after: String,
}

impl Example {
    /// The edit cannot change the base.
    fn amount(&self, minor: i64) -> Amount {
        Amount {
            base: self.base.clone(),
            minor,
        }
    }

    /// Independent expected selector signatures.
    fn fixture(&self) -> Result<Fixture<<Host as Driver>::Descriptor, Amount>, Error> {
        Ok(Fixture {
            descriptor: vec![
                (
                    "amount.read".into(),
                    Access::Read,
                    Kind::Unit,
                    Kind::Currency,
                ),
                (
                    "amount.replace".into(),
                    Access::Write,
                    Kind::Currency,
                    Kind::Unit,
                ),
            ],
            object: token(&self.object)?,
            before: self.amount(self.minor),
            after: self.amount(self.edit.minor),
            extension: self.extension.future.clone(),
        })
    }
}

impl Placement {
    /// Publish the placement in a new document under a distinct revision.
    fn insert(&self, journal: &mut History, host: &Host) -> Result<(), Error> {
        self.resolve(host)?;
        let object = token(&self.document)?;
        if object == host.object {
            return Err("document is the source".into());
        }
        let payload = Payload {
            provider: ProviderId::try_new("cabochon.document")?,
            bytes: serde_json::to_vec(self)?.into(),
        };
        journal.publish(vec![Change {
            object,
            revision: token::<Revision>("06060606060606060606060606060606")?,
            mutation: Mutation::Create(payload),
        }])?;
        Ok(())
    }

    /// Reopen by document identity without retaining a presentation result.
    fn reopen(journal: &History, document: &str) -> Result<Self, Error> {
        let revision = journal.head(token(document)?).ok_or("missing document")?;
        let payload = journal
            .record(revision)
            .and_then(|r| r.payload.as_ref())
            .ok_or("deleted document")?;
        Ok(serde_json::from_slice(&payload.bytes)?)
    }

    /// Resolve the named view each time the placement is opened.
    fn resolve(&self, host: &Host) -> Result<String, Error> {
        if token::<ObjectId>(&self.source)? != host.object || self.follow != "head" {
            return Err("unknown source or tracking mode".into());
        }
        let view = host
            .definition
            .views
            .iter()
            .find(|v| v.name == self.presentation)
            .ok_or("missing presentation")?;
        view.display(host.read()?.value.minor)
    }
}

/// The sample remains independent of all three definitions.
fn example() -> serde_json::Result<Example> {
    serde_json::from_str(include_str!("../../../tests/fixtures/currency-v1.json"))
}

/// Check both views through the same backed object.
fn check_views(host: &Host, expected: &[Expected], after: bool) -> Result<(), Error> {
    let current = host.read()?;
    assert_eq!(host.definition.views.len(), expected.len(), "view count");
    for (view, sample) in host.definition.views.iter().zip(expected) {
        assert_eq!(view.name, sample.name, "view identity");
        let text = view.display(current.value.minor)?;
        let wanted = if after { &sample.after } else { &sample.before };
        writeln!(std::io::stdout().lock(), "{} = {text}", view.name)?;
        assert_eq!(&text, wanted, "presentation of {}", sample.name);
    }
    Ok(())
}

/// The host mediates edits even when authoring code declares both selectors.
fn negative_cases(host: &mut Host) -> Result<(), Error> {
    for (access, denial) in [
        (Access::Read, Denial::ReadOnly),
        (Access::Write, Denial::MissingTransaction),
    ] {
        let error = host
            .probe(access)
            .err()
            .ok_or("unauthorized edit succeeded")?;
        assert_eq!(
            error.downcast_ref::<Denial>(),
            Some(&denial),
            "wrong broker decision"
        );
    }
    assert_eq!(host.entries(), 0, "denied call reached provider");
    let before = host.read()?;
    let wrong = Amount {
        base: "EUR".into(),
        minor: 100,
    };
    let error = host
        .write(Request::Commit, before.revision, &wrong)
        .err()
        .ok_or("changed base")?;
    assert_eq!(error.to_string(), "wrong base", "provider error");
    assert_eq!(host.read()?.value, before.value, "failed write leaked");
    Ok(())
}

#[rstest]
#[case::rust(Ok(direct::currency()))]
#[case::compact(syntax::parse(COMPACT))]
#[case::objective(syntax::parse(OBJECTIVE))]
fn shared_contract(
    #[case] definition: Result<Definition, syntax::Diagnostic>,
) -> Result<(), Error> {
    exercise(definition?)
}

#[rstest]
fn dynamic_contract() -> Result<(), Error> {
    let definition = dynamic::load(dynamic::SOURCE)?;
    exercise(definition)
}

/// Apply the same fixture and broker observations to every candidate.
fn exercise(definition: Definition) -> Result<(), Error> {
    let sample = example()?;
    let mut host = Host::seed(definition, &sample)?;
    assert_eq!(
        host.definition.provider, sample.provider,
        "provider identity"
    );
    negative_cases(&mut host)?;
    check_views(&host, &sample.presentations, false)?;
    let mut document = History::default();
    sample.embed.insert(&mut document, &host)?;
    assert_eq!(
        sample.embed.resolve(&host)?,
        "EUR 15.00",
        "initial placement"
    );
    verify(&mut host, &sample.fixture()?).map_err(|e| format!("{e:?}"))?;
    check_views(&host, &sample.presentations, true)?;
    assert_eq!(
        host.read()?.revision,
        token(&sample.edit.revision)?,
        "committed revision"
    );
    let reopened = Placement::reopen(&document, &sample.embed.document)?;
    assert_eq!(reopened, sample.embed, "placement identity");
    assert_eq!(
        reopened.resolve(&host)?,
        "EUR 18.00",
        "inserted a flattened value"
    );
    Ok(())
}

#[rstest]
#[case("provider x GBP !", "invalid token at byte 15")]
#[case("provider x GBP", "invalid declaration at byte 14")]
#[case("@implementation p : GBP - (Unit)", "invalid declaration at byte 27")]
fn located_failure(#[case] source: &'static str, #[case] expected: &str) {
    let actual = syntax::parse(source).err().expect("malformed source");
    assert_eq!(actual.to_string(), expected, "diagnostic");
}

#[rstest]
fn duplicate_selector() {
    let mut definition = direct::currency();
    definition.write = definition.read;
    let error = definition.registry().err().expect("ambiguous binding");
    assert_eq!(
        error.to_string(),
        "duplicate selector registration",
        "registration failure"
    );
}
