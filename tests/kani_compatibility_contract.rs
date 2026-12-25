//! Reject configuration routes that the pinned Kani child cannot override.

#[path = "architecture/rules.rs"]
mod rules;

use cap_std::{ambient_authority, fs_utf8::Dir};
use rstest::rstest;
use toml::Value;

/// Rust compiler, documentation and dynamic loader routing are inherited
/// from the proof runner rather than supplied through Cargo configuration.
fn protected(key: &str) -> bool {
    matches!(
        key,
        "RUSTC_WRAPPER"
            | "RUSTC_WORKSPACE_WRAPPER"
            | "RUSTDOC"
            | "RUSTFLAGS"
            | "CARGO_ENCODED_RUSTFLAGS"
            | "LD_LIBRARY_PATH"
            | "LD_PRELOAD"
            | "CARGO_BUILD_RUSTC_WRAPPER"
            | "CARGO_BUILD_RUSTC_WORKSPACE_WRAPPER"
            | "CARGO_BUILD_RUSTDOC"
    ) || profile_override(key)
}

/// Only uppercase Cargo profile environment variables route a backend.
fn profile_override(key: &str) -> bool {
    key.starts_with("CARGO_PROFILE_") && key.ends_with("_CODEGEN_BACKEND")
}

/// The tool maps one unambiguous profile segment to an environment variable.
fn backend_allowed(path: &[&str], value: &Value) -> bool {
    match path {
        ["unstable"] => value.is_bool(),
        ["profile", name] => value.is_str() && profile_name(name),
        _ => false,
    }
}

/// Match the tool's profile grammar, including custom release profiles.
fn profile_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}

/// Examine positions instead of matching comments, strings or similar keys.
fn inspect<'a>(document: &'a Value, path: &mut Vec<&'a str>, errors: &mut Vec<String>) {
    let Some(table) = document.as_table() else {
        return;
    };
    for (key, value) in table {
        let forbidden = match (path.as_slice(), key.as_str()) {
            (_, "codegen-backend") => !backend_allowed(path, value),
            ([], "include")
            | (["build"], "rustc-wrapper" | "rustc-workspace-wrapper" | "rustdoc") => true,
            (["env"], variable) => protected(variable),
            _ => false,
        };
        path.push(key);
        if forbidden {
            errors.push(path.join("."));
        }
        inspect(value, path, errors);
        path.pop();
    }
}

/// Keep input errors distinct from a policy finding.
fn violations(source: &str) -> Result<Vec<String>, toml::de::Error> {
    let value: Value = toml::from_str(source)?;
    let mut errors = Vec::new();
    inspect(&value, &mut Vec::new(), &mut errors);
    errors.sort();
    Ok(errors)
}

#[rstest]
#[case(
    "profile.dev.package.unit.codegen-backend='llvm'",
    "profile.dev.package.unit.codegen-backend"
)]
#[case(
    "profile.'bad.name'.codegen-backend='llvm'",
    "profile.bad.name.codegen-backend"
)]
#[case("unstable.codegen-backend='llvm'", "unstable.codegen-backend")]
#[case("profile.dev.codegen-backend=true", "profile.dev.codegen-backend")]
#[case("include=['other']", "include")]
#[case("env.RUSTFLAGS='flags'", "env.RUSTFLAGS")]
#[case("build.rustc-wrapper='wrapper'", "build.rustc-wrapper")]
#[case(
    "build.rustc-workspace-wrapper='wrapper'",
    "build.rustc-workspace-wrapper"
)]
#[case("build.rustdoc='tool'", "build.rustdoc")]
fn rejects_routing(#[case] source: &str, #[case] key: &str) {
    assert_eq!(
        violations(source).expect("parse probe"),
        [key],
        "wrong Kani configuration finding"
    );
}

#[test]
fn accepts_overridable_backend() {
    let source = "unstable.codegen-backend=true\nprofile.proof_2-fast.codegen-backend='llvm'";
    assert!(
        violations(source).expect("valid probe").is_empty(),
        "valid profile refused"
    );
}

#[test]
fn workspace_configuration_is_compatible() -> Result<(), Box<dyn std::error::Error>> {
    let metadata = rules::workspace()?;
    let root = Dir::open_ambient_dir(&metadata.workspace_root, ambient_authority())?;
    let mut inputs = vec![camino::Utf8Path::new(".cargo/config.toml")];
    for member in metadata.workspace_packages() {
        inputs.push(
            member
                .manifest_path
                .strip_prefix(&metadata.workspace_root)?,
        );
    }
    for path in inputs {
        let errors = violations(&root.read_to_string(path)?)?;
        if !errors.is_empty() {
            return Err(format!(
                "make kani C13: remove incompatible routing in {path} at {errors:?}"
            )
            .into());
        }
    }
    Ok(())
}

#[test]
fn proof_commands_preserve_the_runner_backend() {
    let (_, rest) = include_str!("../Makefile")
        .split_once("\nkani:")
        .expect("Kani target");
    let (recipe, _) = rest.split_once("\n\n").expect("Kani recipe");
    for source in [recipe, include_str!("../.github/workflows/formal.yml")] {
        let found = source
            .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .find(|s| profile_override(s));
        assert_eq!(
            found, None,
            "make kani C13 forbids profile backend overrides"
        );
    }
}
