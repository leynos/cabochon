//! A command cannot dispatch just because it appears in a menu.

use std::cell::OnceCell;

use cabochon_escutcheon::{
    CompileDiagnostics,
    DiagnosticCode,
    ResourcePath,
    SourceSpan,
    parse_manifest,
};
use rstest::fixture;
use rstest_bdd_macros::{given, scenario, then, when};

type Error = Box<dyn std::error::Error>;

#[derive(Default)]
struct Check {
    /// A File menu referencing a missing command.
    text: OnceCell<String>,
    /// Diagnostics returned by the compiler.
    errors: OnceCell<CompileDiagnostics>,
}

#[fixture]
fn check() -> Check {
    Check {
        text: OnceCell::new(),
        errors: OnceCell::new(),
    }
}

#[given("a File menu that refers to an undeclared command")]
fn missing(check: &Check) -> Result<(), Error> {
    check
        .text
        .set(include_str!("fixtures/broken/dangling-command/test.escutcheon.kdl").into())
        .map_err(|_| "already set".into())
}

#[when("the manifest is compiled")]
fn compile(check: &Check) -> Result<(), Error> {
    let result = parse_manifest(
        &ResourcePath::new("test.escutcheon.kdl")?,
        check.text.get().ok_or("missing source")?,
    );
    let Err(errors) = result else {
        return Err("accepted missing command".into());
    };
    check
        .errors
        .set(errors)
        .map_err(|_| "already compiled".into())
}

#[then("the checker identifies the command at line 3 column 10")]
fn located(check: &Check) -> Result<(), Error> {
    let [diagnostic] = check.errors.get().ok_or("no errors")?.0.as_slice() else {
        return Err("wrong error count".into());
    };
    pretty_assertions::assert_eq!(
        diagnostic.span,
        SourceSpan {
            line: 3,
            column: 10
        },
        "wrong location"
    );
    pretty_assertions::assert_eq!(diagnostic.code, DiagnosticCode::Reference, "wrong cause");
    pretty_assertions::assert_eq!(
        diagnostic.message,
        "unknown resource file.frobnicate",
        "missing name"
    );
    Ok(())
}

#[scenario(path = "tests/features/resources.feature")]
fn undeclared(check: Check) {}
