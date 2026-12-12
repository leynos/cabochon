//! Compose a dynamic amount trait and presentation trait for the same host.

use rhai::{AST, Engine, FnPtr, Map, serde::from_dynamic};
use serde::Deserialize;

use super::{Definition, Error, Presentation, host::Amount};

/// The trait implementation owns no broker, grant or storage handle.
pub(super) struct Methods {
    engine: Engine,
    ast: AST,
    query: FnPtr,
    edit: FnPtr,
}

/// Checked conversion from dynamic data into the linked vocabulary.
#[derive(Deserialize)]
struct Descriptor {
    provider: String,
    base: String,
    read: String,
    write: String,
    views: Vec<(String, String, u32, u32)>,
}

/// Restrict the spike to the host's linked names without leaking strings.
fn linked(name: &str) -> Result<&'static str, Error> {
    [
        "cabochon.currency",
        "amount.read",
        "amount.replace",
        "GBP",
        "EUR",
        "sterling",
        "euro",
    ]
    .into_iter()
    .find(|key| *key == name)
    .ok_or_else(|| "unlinked name".into())
}

/// Require a callable method rather than trusting a claimed trait name.
fn method(map: &mut Map, key: &str) -> Result<FnPtr, Error> {
    map.remove(key)
        .and_then(rhai::Dynamic::try_cast::<FnPtr>)
        .ok_or_else(|| format!("missing method {key}").into())
}

/// Load only repository test inputs. The resource limits are per evaluation.
pub(super) fn load(source: &str) -> Result<Definition, Error> {
    if source.len() > 4096 {
        return Err("source too long".into());
    }
    let mut engine = Engine::new();
    engine
        .set_max_operations(4096)
        .set_max_call_levels(8)
        .set_max_expr_depths(32, 16)
        .set_max_string_size(256)
        .set_max_array_size(16)
        .set_max_map_size(16)
        .disable_symbol("eval")
        .disable_symbol("print")
        .disable_symbol("debug");
    let ast = engine.compile(source)?;
    let mut fields = engine.eval_ast::<Map>(&ast)?;
    let query = method(&mut fields, "query")?;
    let edit = method(&mut fields, "edit")?;
    let descriptor: Descriptor = from_dynamic(&fields.into())?;
    let views = descriptor
        .views
        .into_iter()
        .map(|(name, code, n, d)| Ok(Presentation::new(linked(&name)?, linked(&code)?, n, d)))
        .collect::<Result<Vec<_>, Error>>()?;
    Ok(Definition {
        provider: linked(&descriptor.provider)?,
        base: linked(&descriptor.base)?,
        read: linked(&descriptor.read)?,
        write: linked(&descriptor.write)?,
        views,
        dynamic: Some(Box::new(Methods {
            engine,
            ast,
            query,
            edit,
        })),
    })
}

impl Methods {
    /// Call the script only after successful dispatch.
    pub(super) fn read(&self, amount: &mut Amount) -> Result<(), Error> {
        amount.minor = self.query.call(&self.engine, &self.ast, (amount.minor,))?;
        Ok(())
    }

    /// The host checks the base before passing the proposed value to this method.
    pub(super) fn replace(&self, base: &str, value: &Amount) -> Result<i64, Error> {
        Ok(self.edit.call(
            &self.engine,
            &self.ast,
            (base.to_owned(), value.base.clone(), value.minor),
        )?)
    }
}

/// Repository-owned comparison sample.
pub(super) const SOURCE: &str = include_str!("currency.rhai");

use cabochon_provider_testkit::{Driver, Outcome, Request};
use pretty_assertions::assert_eq;
use rstest::rstest;

use super::{check_views, direct, example, host::Host};

#[rstest]
fn interoperates() -> Result<(), Error> {
    let sample = example()?;
    let mut host = Host::seed(direct::currency(), &sample)?;
    let original = host.read()?;
    host.definition = load(SOURCE)?;
    host.restart()?;
    assert_eq!(
        host.read()?.value,
        original.value,
        "dynamic read of Rust state"
    );
    let result = host.write(
        Request::Commit,
        original.revision,
        &sample.amount(sample.edit.minor),
    )?;
    assert_eq!(
        result,
        Outcome::Committed(super::token(&sample.edit.revision)?),
        "dynamic edit"
    );
    host.definition = direct::currency();
    host.restart()?;
    check_views(&host, &sample.presentations, true)?;
    assert_eq!(host.read()?.object, original.object, "source changed");
    Ok(())
}

#[rstest]
fn dispatch_uses_script_methods() -> Result<(), Error> {
    let sample = example()?;
    let changed = SOURCE
        .replace("{ minor }", "{ minor + 1 }")
        .replace("    minor\n", "    minor + 2\n");
    let mut host = Host::seed(load(&changed)?, &sample)?;
    let read = host.read()?;
    assert_eq!(read.value.minor, sample.minor + 1, "query bypassed");
    host.write(
        Request::Commit,
        read.revision,
        &sample.amount(sample.edit.minor),
    )?;
    host.definition = direct::currency();
    host.restart()?;
    assert_eq!(
        host.read()?.value.minor,
        sample.edit.minor + 2,
        "edit bypassed"
    );
    Ok(())
}

#[rstest]
#[case("#{}", "missing method query")]
#[case("loop {}", "Too many operations")]
fn diagnostics(#[case] source: &str, #[case] expected: &str) {
    let error = load(source).err().expect("invalid trait loaded");
    assert!(
        error.to_string().contains(expected),
        "expected {expected}, got {error}"
    );
}
