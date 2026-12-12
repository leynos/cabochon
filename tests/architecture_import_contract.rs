//! Inspect module imports and qualified paths, resolving Cargo package aliases.

#[path = "architecture/inspector.rs"]
mod inspector;
#[path = "architecture/modules.rs"]
mod modules;
#[path = "architecture/ownership.rs"]
mod ownership;
#[path = "architecture/rules.rs"]
mod rules;

use std::collections::{BTreeMap, BTreeSet};

use camino::Utf8Path;
use cap_std::{ambient_authority, fs_utf8::Dir};
use inspector::{Aliases, evaluate};
use rstest::rstest;

/// Keep parse and gathering errors separate from actionable findings.
type Error = Box<dyn std::error::Error>;

/// Gather ordinary Rust modules without following directory symlinks.
fn sources(root: &Dir, path: &Utf8Path) -> Result<BTreeMap<String, String>, Error> {
    let mut output = BTreeMap::new();
    for result in root.read_dir(path)? {
        let entry = result?;
        let name = entry.file_name()?;
        let child = path.join(&name);
        if entry.file_type()?.is_dir() {
            output.extend(sources(root, &child)?);
        } else if child.extension() == Some("rs") {
            output.insert(child.as_str().to_owned(), root.read_to_string(&child)?);
        }
    }
    Ok(output)
}

#[test]
fn workspace_imports_match_module_ownership() -> Result<(), Error> {
    let metadata = rules::workspace()?;
    let root = Dir::open_ambient_dir(&metadata.workspace_root, ambient_authority())?;
    let mut failed = Vec::new();
    for package in metadata.workspace_packages() {
        let dir = package
            .manifest_path
            .parent()
            .ok_or("missing package root")?
            .strip_prefix(&metadata.workspace_root)?;
        let source = root.open_dir(dir.join("src"))?;
        let aliases = package
            .dependencies
            .iter()
            .map(|dep| {
                let name = dep.rename.as_ref().unwrap_or(&dep.name);
                (name.replace('-', "_"), dep.name.clone())
            })
            .collect();
        for (file, text) in sources(&source, Utf8Path::new("."))? {
            let module = file.trim_start_matches("./").trim_end_matches(".rs");
            for issue in evaluate(package.name.as_str(), module, &aliases, &text)? {
                failed.push(format!("{} {file}: {issue}", package.name));
            }
        }
    }
    if failed.is_empty() {
        return Ok(());
    }
    failed.sort();
    Err(failed.join("\n").into())
}

/// A stale row would silently stop protecting a renamed adapter.
#[test]
fn owning_modules_exist() -> Result<(), Error> {
    let root = Dir::open_ambient_dir(env!("CARGO_MANIFEST_DIR"), ambient_authority())?;
    for package in ownership::members() {
        let owners = ownership::permitted(package)?
            .iter()
            .flat_map(|(_, owners)| owners.iter());
        let missing: Vec<_> = owners
            .map(|owner| format!("crates/{package}/src/{owner}"))
            .filter(|module| {
                !root.exists(format!("{module}/mod.rs")) && !root.exists(format!("{module}.rs"))
            })
            .collect();
        if !missing.is_empty() {
            return Err(format!("update the ownership table: missing {missing:?}").into());
        }
    }
    Ok(())
}

#[rstest]
#[case("use serde::Serialize;", "serde")]
#[case("fn f(){serde_json::to_string(&42);}", "serde_json")]
#[case("use {other::X,wire::Y};", "serde")]
#[case("use vstd::prelude::*;", "vstd")]
#[case("#[expect(clippy::float_arithmetic)] fn f(){}", "float_arithmetic")]
#[case(
    "impl S{#[cfg(test)] fn t(){} fn f(){serde_json::to_string(&42);}}",
    "serde_json"
)]
#[case(
    "trait T{#[cfg(test)] fn t(); fn f(){serde_json::to_string(&42);}}",
    "serde_json"
)]
#[case("struct S{#[cfg(test)] a:u8,b:serde::Value}", "serde")]
#[case("enum E{#[cfg(test)] A,B(serde::Value)}", "serde")]
#[case(
    "fn f(){#[cfg(test)] let a=1;serde_json::to_string(&42);}",
    "serde_json"
)]
#[case(
    "fn f(){match 1{#[cfg(test)] 0=>{},_=>serde_json::flush()}}",
    "serde_json"
)]
#[case("fn f(#[cfg(test)] a:u8,b:serde::Value){}", "serde")]
#[case("fn f(){S{#[cfg(test)] a:1,b:serde::VALUE};}", "serde")]
fn rejects_misplaced_dependency(#[case] source: &str, #[case] expected: &str) {
    let aliases = Aliases::from([
        ("wire".into(), "serde".into()),
        ("serde".into(), "serde".into()),
        ("serde_json".into(), "serde_json".into()),
        ("vstd".into(), "vstd".into()),
    ]);
    let violations =
        evaluate("cabochon-lapidary", "geometry", &aliases, source).expect("parse probe");
    assert!(
        violations.iter().any(|v| v.contains(expected)),
        "missed {expected} in {violations:?}"
    );
}

#[test]
fn accepts_adapter_and_exempts_unit_tests() {
    let aliases = Aliases::from([
        ("serde".into(), "serde".into()),
        ("vstd".into(), "vstd".into()),
    ]);
    for (module, source) in [
        ("document", "use serde::Serialize;"),
        ("kernel", "use vstd::prelude::*;"),
        ("scene", "#[cfg(test)] mod tests { use serde::Serialize; }"),
        (
            "scene",
            "impl S { fn f() {} #[cfg(test)] fn t() { serde::f(); } }",
        ),
        ("scene", "struct S { #[cfg(test)] a: serde::Value }"),
    ] {
        assert!(
            evaluate("cabochon-lapidary", module, &aliases, source)
                .expect("parse")
                .is_empty(),
            "unexpected violation for {source}"
        );
    }
}

#[rstest]
#[case("use serde::Serialize;", true)]
#[case("#![cfg(test)] use serde::Serialize;", false)]
fn module_configuration_controls_import_checks(
    #[case] source: &str,
    #[case] forbidden: bool,
) -> Result<(), Error> {
    let temp = tempfile::tempdir()?;
    let root = Dir::open_ambient_dir(
        Utf8Path::from_path(temp.path()).ok_or("fixture path")?,
        ambient_authority(),
    )?;
    root.write("tests.rs", source)?;
    let files = sources(&root, Utf8Path::new("."))?;
    let aliases = Aliases::from([("serde".into(), "serde".into())]);
    let mut findings = BTreeSet::new();
    for text in files.values() {
        findings.extend(evaluate("cabochon-lapidary", "scene", &aliases, text)?);
    }
    if findings.is_empty() == forbidden {
        return Err(format!("unexpected diagnostics for {source}: {findings:?}").into());
    }
    Ok(())
}

#[rstest]
#[case("cabochon-burin", "backend/krilla")]
#[case("cabochon-fonts", "lib")]
fn rendering_dependencies_have_one_home(#[case] package: &str, #[case] module: &str) {
    let aliases = Aliases::from([("engine".to_owned(), "vello_cpu".to_owned())]);
    let findings = evaluate(package, module, &aliases, "use engine::Pixmap;").expect("parse probe");
    assert!(
        !findings.is_empty(),
        "unexpected Vello access in {package}/{module}"
    );
}

#[rstest]
#[case("document", true)]
#[case("document/wire/tree", true)]
#[case("documentation", false)]
#[case("scene/document", false)]
fn a_module_owns_only_what_lies_beneath_it(#[case] module: &str, #[case] owned: bool) {
    assert_eq!(
        modules::owns("document", module),
        owned,
        "wrong owner for {module}"
    );
}

#[rstest]
#[case("fn preview(png: Vec<u8>)->Vec<u8>{png}", true)]
#[case("use png;", false)]
#[case("fn decode(){png::Decoder::new(bytes);}", false)]
fn bare_values_are_not_dependency_paths(#[case] source: &str, #[case] clean: bool) {
    let aliases = Aliases::from([("png".to_owned(), "png".to_owned())]);
    let issues = evaluate("cabochon-burin", "semantic", &aliases, source).expect("parse probe");
    assert_eq!(
        issues.is_empty(),
        clean,
        "unexpected import findings for {source}"
    );
}

#[rstest]
#[case("kdl", "model", "use dep::KdlNode;")]
#[case("cap-std", "parse", "use dep::fs_utf8;")]
#[case("camino", "model", "use dep::Utf8Path;")]
#[case("serde", "parse", "use dep::Serialize;")]
#[case("usvg", "model", "use dep::Tree;")]
#[case("fluent-bundle", "icon", "use dep::FluentResource;")]
#[case("usvg", "icon", "#[expect(clippy::float_arithmetic)] fn f(){}")]
fn reject_resource_leaks(#[case] name: &str, #[case] module: &str, #[case] source: &str) {
    let aliases = Aliases::from([("dep".into(), name.into())]);
    let issues = evaluate("cabochon-escutcheon", module, &aliases, source).expect("parse probe");
    assert!(!issues.is_empty(), "accepted {source} in {module}");
}

#[rstest]
#[case("use crate::shell::headless::HeadlessShell;")]
#[case("use crate::shell::{headless as host, HostShell};")]
#[case("fn probe() { crate::shell::headless::start(); }")]
fn isolate_headless(#[case] source: &str) {
    let issues =
        evaluate("cabochon-clerestory", "session", &Aliases::new(), source).expect("valid probe");
    assert!(!issues.is_empty(), "accepted adapter dependency {source}");
}

#[rstest]
#[case("clap")]
#[case("serde_json")]
#[case("tracing-subscriber")]
#[case("logos")]
#[case("rustix")]
fn reject_application_leaks(#[case] name: &str) {
    let aliases = Aliases::from([("dep".into(), name.into())]);
    let issues =
        evaluate("cabochon-hello-window", "app", &aliases, "use dep::Thing;").expect("parse probe");
    assert!(
        !issues.is_empty(),
        "accepted {name} in the application model"
    );
}

#[rstest]
#[case("winit", "lib")]
#[case("accesskit", "event_loop/input")]
#[case("softbuffer", "event_loop/mod")]
fn reject_desktop_leaks(#[case] name: &str, #[case] module: &str) {
    let aliases = Aliases::from([("dep".into(), name.into())]);
    let findings = evaluate(
        "cabochon-clerestory-hosted",
        module,
        &aliases,
        "use dep::Thing;",
    )
    .expect("valid probe");
    assert!(!findings.is_empty(), "accepted {name} inside {module}");
}
