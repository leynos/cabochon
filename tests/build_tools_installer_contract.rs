//! Hermetic contracts for the pinned build-tool installer and its Make route.

#![cfg(target_os = "linux")]

use std::{io, process::Output};

#[path = "build_tools_installer_contract/fixture.rs"]
mod fixture;

use fixture::{InstallerFixture, LINKER_VERSION};
use googletest::{
    GoogleTestSupport,
    matchers::{contains_substring, eq, not},
    verify_that,
};
use rstest::{fixture, rstest};

/// Allocate each scenario's fake checkout and command record independently.
#[fixture]
fn installer_fixture() -> io::Result<InstallerFixture> {
    let fixture = InstallerFixture::new()?;
    Ok(fixture)
}

#[derive(Clone, Copy)]
enum InvalidPin {
    Toolchain,
    LinkerVersion,
    Checksum,
}

impl InvalidPin {
    fn replacement(self) -> (&'static str, &'static str) {
        match self {
            Self::Toolchain => ("rust-toolchain.toml", "[toolchain]\nchannel = \"stable\"\n"),
            Self::LinkerVersion => ("tools/mold/VERSION", "latest\n"),
            Self::Checksum => ("tools/mold/SHA256SUMS", "no matching archive\n"),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FailureStep {
    Download,
    Checksum,
    Extract,
    Rustup,
}

impl FailureStep {
    fn environment_key(self) -> &'static str {
        match self {
            Self::Download => "FAKE_CURL_FAIL",
            Self::Checksum => "FAKE_SHA256SUM_FAIL",
            Self::Extract => "FAKE_TAR_FAIL",
            Self::Rustup => "FAKE_RUSTUP_FAIL",
        }
    }
}

/// Include subprocess stderr in a successful-status failure diagnostic.
fn successful(output: &Output) -> googletest::Result<()> {
    verify_that!(output.status.success(), eq(true))
        .with_failure_message(|| String::from_utf8_lossy(&output.stderr).into_owned())
}

/// Scenario: each supported Linux architecture selects and verifies its archive.
#[rstest]
#[case::x86_64("x86_64")]
#[case::aarch64("aarch64")]
fn installer_checks_local_fixture_for_supported_architectures(
    installer_fixture: io::Result<InstallerFixture>,
    #[case] arch: &str,
) -> googletest::Result<()> {
    let fixture = installer_fixture?;
    let output = fixture.run_installer(&[("FAKE_UNAME_MACHINE", arch)])?;
    successful(&output)?;
    let archive = format!("mold-{}-{arch}-linux.tar.gz", LINKER_VERSION.trim());
    let log = fixture.log()?;
    verify_that!(
        log.as_str(),
        contains_substring(format!(
            "https://fixture.invalid/releases/v{}/{archive}",
            LINKER_VERSION.trim()
        ))
    )?;
    for event in [
        "sha256sum --check --status",
        "tar --extract --gzip --strip-components=1",
        "--file ",
        "rustup toolchain install nightly-",
        "--profile minimal",
        "--component rustfmt",
        "--component llvm-tools-preview",
    ] {
        verify_that!(log.as_str(), contains_substring(event))?;
    }
    verify_that!(
        log.as_str(),
        contains_substring(format!("--directory {}", fixture.prefix()))
    )?;
    verify_that!(
        log.as_str(),
        not(contains_substring("rustc-codegen-cranelift"))
    )?;
    Ok(())
}

/// Scenario: an unsupported architecture fails before download or installation.
#[rstest]
fn installer_rejects_unsupported_architecture(
    installer_fixture: io::Result<InstallerFixture>,
) -> googletest::Result<()> {
    let fixture = installer_fixture?;
    let output = fixture.run_installer(&[("FAKE_UNAME_MACHINE", "riscv64")])?;
    verify_that!(output.status.success(), eq(false))?;
    verify_that!(
        String::from_utf8_lossy(&output.stderr).as_ref(),
        contains_substring("No pinned `mold` binary")
    )?;
    verify_that!(fixture.log()?, eq(""))?;
    Ok(())
}

/// Scenario: invalid pins or a missing checksum stop before invoking tools.
#[rstest]
#[case::toolchain(InvalidPin::Toolchain)]
#[case::mold_version(InvalidPin::LinkerVersion)]
#[case::checksum(InvalidPin::Checksum)]
fn installer_rejects_invalid_pins_and_checksums(
    installer_fixture: io::Result<InstallerFixture>,
    #[case] pin: InvalidPin,
) -> googletest::Result<()> {
    let fixture = installer_fixture?;
    let (file, value) = pin.replacement();
    fixture.write_file(file, value)?;
    let output = fixture.run_installer(&[])?;
    verify_that!(output.status.success(), eq(false))?;
    verify_that!(fixture.log()?, eq(""))?;
    Ok(())
}

/// Scenario: a well-formed but incorrect digest prevents archive extraction.
#[rstest]
fn installer_rejects_checksum_mismatch_before_extraction(
    installer_fixture: io::Result<InstallerFixture>,
) -> googletest::Result<()> {
    let fixture = installer_fixture?;
    let archive = format!("mold-{}-x86_64-linux.tar.gz", LINKER_VERSION.trim());
    fixture.write_file(
        "tools/mold/SHA256SUMS",
        &format!("{}  {archive}\n", "0".repeat(64)),
    )?;
    let output = fixture.run_installer(&[])?;
    verify_that!(output.status.success(), eq(false))?;
    verify_that!(
        String::from_utf8_lossy(&output.stderr).as_ref(),
        contains_substring("Checksum mismatch")
    )?;
    let log = fixture.log()?;
    verify_that!(log.as_str(), contains_substring("curl "))?;
    verify_that!(log.as_str(), contains_substring("sha256sum "))?;
    verify_that!(log.as_str(), not(contains_substring("tar ")))?;
    verify_that!(log.as_str(), not(contains_substring("rustup ")))?;
    Ok(())
}

/// Scenario: download, checksum, extraction and rustup failures propagate.
#[rstest]
#[case::download(FailureStep::Download)]
#[case::checksum(FailureStep::Checksum)]
#[case::extract(FailureStep::Extract)]
#[case::rustup(FailureStep::Rustup)]
fn installer_propagates_tool_failures(
    installer_fixture: io::Result<InstallerFixture>,
    #[case] failure: FailureStep,
) -> googletest::Result<()> {
    let fixture = installer_fixture?;
    let output = fixture.run_installer(&[(failure.environment_key(), "yes")])?;
    verify_that!(output.status.success(), eq(false))?;
    let log = fixture.log()?;
    verify_that!(log.as_str(), contains_substring("curl "))?;
    if failure != FailureStep::Download {
        verify_that!(log.as_str(), contains_substring("sha256sum "))?;
    }
    if failure == FailureStep::Rustup {
        verify_that!(log.as_str(), contains_substring("tar "))?;
        verify_that!(log.as_str(), contains_substring("rustup "))?;
    } else {
        verify_that!(log.as_str(), not(contains_substring("rustup ")))?;
    }
    Ok(())
}

/// Scenario: the Linux installer fails closed when rustup is unavailable.
#[rstest]
fn installer_rejects_missing_rustup(
    installer_fixture: io::Result<InstallerFixture>,
) -> googletest::Result<()> {
    let mut fixture = installer_fixture?;
    fixture.remove_rustup()?;
    let output = fixture.run_installer(&[])?;
    verify_that!(output.status.success(), eq(false))?;
    verify_that!(
        String::from_utf8_lossy(&output.stderr).as_ref(),
        contains_substring("rustup is required")
    )?;
    let log = fixture.log()?;
    verify_that!(log.as_str(), contains_substring("tar "))?;
    verify_that!(log.as_str(), not(contains_substring("rustup ")))?;
    Ok(())
}

/// Scenario: non-Linux installation skips the linker download but installs Rust.
#[rstest]
fn installer_skips_linux_assets_on_other_hosts(
    installer_fixture: io::Result<InstallerFixture>,
) -> googletest::Result<()> {
    let fixture = installer_fixture?;
    let output = fixture.run_installer(&[("FAKE_UNAME_SYSTEM", "Darwin")])?;
    successful(&output)?;
    let log = fixture.log()?;
    verify_that!(log.as_str(), not(contains_substring("curl ")))?;
    verify_that!(log.as_str(), not(contains_substring("tar ")))?;
    verify_that!(
        log.as_str(),
        contains_substring("rustup toolchain install nightly-")
    )?;
    Ok(())
}

/// Scenario: Make runs installation before its prerequisite check.
#[rstest]
fn make_installer_runs_install_then_check_and_propagates_failure(
    installer_fixture: io::Result<InstallerFixture>,
) -> googletest::Result<()> {
    let fixture = installer_fixture?;
    fixture.make_route_probes()?;
    let success = fixture.run_make_route(&[])?;
    successful(&success)?;
    verify_that!(fixture.make_route_log()?, eq("install\ncheck\n"))?;

    fixture.clear_make_route_log()?;
    let install_failure = fixture.run_make_route(&[("MAKE_PROBE_INSTALL_STATUS", "7")])?;
    verify_that!(install_failure.status.success(), eq(false))?;
    verify_that!(fixture.make_route_log()?, eq("install\n"))?;

    fixture.clear_make_route_log()?;
    let check_failure = fixture.run_make_route(&[("MAKE_PROBE_CHECK_STATUS", "8")])?;
    verify_that!(check_failure.status.success(), eq(false))?;
    verify_that!(fixture.make_route_log()?, eq("install\ncheck\n"))?;
    Ok(())
}

/// A minimal LLVM installation is sufficient, but its tools remain mandatory.
#[rstest]
#[case::llvm_only("llvm-tools-host", true)]
#[case::missing_llvm("rustc-codegen-cranelift-host", false)]
fn preflight_checks_llvm_tools(
    #[case] tools: &str,
    #[case] accepted: bool,
) -> googletest::Result<()> {
    let manifest: toml::Value = toml::from_str(include_str!("../rust-toolchain.toml"))?;
    let toolchain = manifest
        .get("toolchain")
        .ok_or_else(|| io::Error::other("toolchain table missing"))?;
    let channel = toolchain
        .get("channel")
        .and_then(toml::Value::as_str)
        .ok_or_else(|| io::Error::other("nightly pin missing"))?;
    let components = toolchain
        .get("components")
        .and_then(toml::Value::as_array)
        .ok_or_else(|| io::Error::other("components missing"))?;
    for component in components {
        let name = component
            .as_str()
            .ok_or_else(|| io::Error::other("non-string component"))?;
        verify_that!(name, not(contains_substring("cranelift")))?;
    }
    let result = std::process::Command::new("bash")
        .args([
            "-c",
            r#"
rustup() {
    case "$1 $2" in
        "toolchain list") echo "$PIN" ;;
        "component list") printf '%s\n' rustfmt-host clippy-host rust-analyzer-host "$TOOLS" ;;
        *) exit 2 ;;
    esac
}
export -f rustup
exec bash scripts/check-build-tools.sh
"#,
        ])
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .env("CHECK_MOULD", "no")
        .env("CHECK_CLANG", "no")
        .env("PIN", channel)
        .env("TOOLS", tools)
        .output()?;
    verify_that!(result.status.success(), eq(accepted))?;
    if !accepted {
        verify_that!(
            String::from_utf8_lossy(&result.stderr).as_ref(),
            contains_substring("Component llvm-tools-preview is missing")
        )?;
    }
    Ok(())
}
