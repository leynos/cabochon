//! Compare two deliveries of the same application on a private Wayland display.
use std::process::Command;

use pretty_assertions::assert_eq;
use rstest::rstest;

type Error = Box<dyn std::error::Error>;

/// Run one process per event loop. Each hosted invocation owns its compositor.
fn invoke(shell: &str, locale: &str, args: &[&str]) -> Result<String, Error> {
    let binary = env!("CARGO_BIN_EXE_cabochon-hello-window");
    let mut process = if shell == "hosted" {
        let mut child = Command::new("bash");
        child.arg("../../scripts/test-hosted.sh").arg(binary);
        child
    } else {
        Command::new(binary)
    };
    let output = process
        .args([
            "run", "--shell", shell, "--locale", locale, "--fonts", "bundled",
        ])
        .args(args)
        .output()?;
    if !output.status.success() {
        return Err(String::from_utf8(output.stderr)?.into());
    }
    Ok(String::from_utf8(output.stdout)?)
}

#[rstest]
#[cfg_attr(not(coverage), ignore = "needs Wayland; run make test-hosted")]
fn first_frame() -> Result<(), Error> {
    let text = invoke("hosted", "en-GB", &["--exit-after-first-frame"])?;
    assert_eq!(
        text.lines().last(),
        Some("hello-window: shell=hosted windows=1 frames=1 accessibility_nodes=25 exit=0"),
        "no desktop frame"
    );
    Ok(())
}

/// Ignore desktop session bus chatter, retaining every command and tree.
fn transcript(text: &str) -> Vec<&str> {
    text.lines()
        .filter(|line| line.starts_with("command=") || line.starts_with("trees="))
        .collect()
}

#[rstest]
#[case("en-GB")]
#[case("en-XA")]
#[case("ar-XB")]
#[cfg_attr(not(coverage), ignore = "needs Wayland; run make test-hosted")]
fn compare_sessions(#[case] locale: &str) -> Result<(), Error> {
    let args = ["--script", "tests/fixtures/hello.script"];
    let reference = invoke("headless", locale, &args)?;
    let desktop = invoke("hosted", locale, &args)?;
    let expected = transcript(&reference);
    assert_eq!(expected.len(), 6, "missing desktop contract in {reference}");
    assert_eq!(
        transcript(&desktop),
        expected,
        "different tree or dispatch for {locale}"
    );
    Ok(())
}

#[rstest]
#[cfg_attr(not(coverage), ignore = "needs Wayland; run make test-hosted")]
fn desktop_actions() -> Result<(), Error> {
    let output = Command::new("bash")
        .args([
            "../../scripts/test-hosted.sh",
            "/usr/bin/python3",
            "-I",
            "../../scripts/check-accessibility.py",
            env!("CARGO_BIN_EXE_cabochon-hello-window"),
        ])
        .output()?;
    assert_eq!(
        output.status.success(),
        true,
        "AT-SPI failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout)?.contains("shell=hosted windows=1"),
        true,
        "no desktop report"
    );
    Ok(())
}

#[cfg(target_os = "linux")]
#[rstest]
#[cfg_attr(not(coverage), ignore = "needs Python; run make test-hosted")]
fn accessibility_action_diagnostics() -> Result<(), Error> {
    let script = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../scripts/test_check_accessibility.py"
    );
    let output = Command::new("/usr/bin/python3")
        .args(["-I", script])
        .output()?;
    assert_eq!(
        output.status.success(),
        true,
        "accessibility diagnostic regressions failed, stdout: {}, stderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(())
}

/// Native keyboard and pointer delivery must reach the same editor and
/// command route as replay. Export provides a durable, observable result.
#[rstest]
#[cfg_attr(not(coverage), ignore = "needs Xvfb; run make test-hosted")]
fn native_input() -> Result<(), Error> {
    let directory = tempfile::tempdir()?;
    let path = camino::Utf8Path::from_path(directory.path()).ok_or("temporary path")?;
    let root = cap_std::fs_utf8::Dir::open_ambient_dir(path, cap_std::ambient_authority())?;
    let output = Command::new("timeout")
        .current_dir(path)
        .env("XVFB_TEST_DISPLAY", "private")
        .args([
            "-k",
            "3",
            "35",
            "xvfb-run",
            "-a",
            "bash",
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../scripts/check-native-input.sh"
            ),
            env!("CARGO_BIN_EXE_cabochon-hello-window"),
        ])
        .output()?;
    assert_eq!(
        output.status.success(),
        true,
        "native events failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value =
        serde_json::from_slice(&root.read("bundle/accessibility.json")?)?;
    assert_eq!(
        report
            .pointer("/contents/0/label")
            .and_then(serde_json::Value::as_str),
        Some("a"),
        "field edit missing from menu export"
    );
    Ok(())
}

#[rstest]
#[cfg_attr(not(coverage), ignore = "needs Wayland; run make test-hosted")]
fn failed_application_command() -> Result<(), Error> {
    let directory = tempfile::tempdir()?;
    let path = camino::Utf8Path::from_path(directory.path()).ok_or("temporary path")?;
    let root = cap_std::fs_utf8::Dir::open_ambient_dir(path, cap_std::ambient_authority())?;
    root.write("preserve", "before")?;
    let result = invoke(
        "hosted",
        "en-GB",
        &[
            "--script",
            "tests/fixtures/refusal.script",
            "--export-dir",
            path.as_str(),
        ],
    );
    assert_eq!(
        result
            .err()
            .is_some_and(|e| e.to_string().contains("application command failed")),
        true,
        "command failure swallowed"
    );
    assert_eq!(root.read_to_string("preserve")?, "before", "lost file");
    Ok(())
}

#[rstest]
fn no_display() -> Result<(), Error> {
    let output = Command::new(env!("CARGO_BIN_EXE_cabochon-hello-window"))
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("WAYLAND_SOCKET")
        .args(["run", "--exit-after-first-frame", "--fonts", "bundled"])
        .output()?;
    assert_eq!(output.status.success(), false, "unexpected display");
    assert_eq!(
        String::from_utf8(output.stderr)?.contains("desktop event loop unavailable"),
        true,
        "missing display diagnostic"
    );
    Ok(())
}

#[rstest]
#[cfg_attr(not(coverage), ignore = "needs Wayland; run make test-hosted")]
fn rejected_edit() -> Result<(), Error> {
    let directory = tempfile::tempdir()?;
    let path = camino::Utf8Path::from_path(directory.path()).ok_or("temporary path")?;
    let root = cap_std::fs_utf8::Dir::open_ambient_dir(path, cap_std::ambient_authority())?;
    root.write(
        "events",
        format!("key Shift+Tab\ntext {}\nkey Ctrl+Q", "a".repeat(4097)),
    )?;
    let result = invoke(
        "hosted",
        "en-GB",
        &["--script", path.join("events").as_str()],
    );
    let message = result.err().ok_or("accepted oversized field")?.to_string();
    assert_eq!(
        message.contains("field"),
        true,
        "unexpected failure {message}"
    );
    Ok(())
}

#[rstest]
#[cfg_attr(not(coverage), ignore = "needs Wayland; run make test-hosted")]
fn wrong_window_resource() -> Result<(), Error> {
    let directory = tempfile::tempdir()?;
    let path = camino::Utf8Path::from_path(directory.path()).ok_or("temporary path")?;
    let root = cap_std::fs_utf8::Dir::open_ambient_dir(path, cap_std::ambient_authority())?;
    root.create_dir_all("locales/en-GB")?;
    root.create_dir("icons")?;
    root.write(
        "hello.escutcheon.kdl",
        include_str!("../resources/hello.escutcheon.kdl")
            .replace("window \"hello\"", "window \"other\""),
    )?;
    root.write(
        "icons/hello.svg",
        include_str!("../resources/icons/hello.svg"),
    )?;
    root.write(
        "locales/en-GB/hello.ftl",
        include_str!("../resources/locales/en-GB/hello.ftl"),
    )?;
    let result = invoke(
        "hosted",
        "en-GB",
        &["--resources", path.as_str(), "--exit-after-first-frame"],
    );
    let reason = result.expect_err("opened undeclared window");
    assert_eq!(
        reason.to_string().contains("unknown window"),
        true,
        "wrong startup failure {reason}"
    );
    Ok(())
}

#[cfg(target_os = "linux")]
#[rstest]
#[case(true, 2)]
#[case(false, 1)]
fn transcript_failure(#[case] diagnostics: bool, #[case] status: i32) -> Result<(), Error> {
    let dev = cap_std::fs_utf8::Dir::open_ambient_dir("/dev", cap_std::ambient_authority())?;
    let sink = || {
        dev.open_with("full", cap_std::fs_utf8::OpenOptions::new().write(true))
            .map(cap_std::fs_utf8::File::into_std)
    };
    let mut child = Command::new(env!("CARGO_BIN_EXE_cabochon-hello-window"));
    child.stdout(sink()?);
    if diagnostics {
        child.stderr(sink()?);
    }
    let result = child
        .args(["run", "--shell", "headless", "--fonts", "bundled"])
        .output()?;
    assert_eq!(result.status.code(), Some(status), "write failure lost");
    Ok(())
}

#[cfg(target_os = "linux")]
#[rstest]
fn invalid_destination_name() -> Result<(), Error> {
    let output = Command::new(env!("CARGO_BIN_EXE_cabochon-hello-window"))
        .args(["export", "--out", &"x".repeat(260)])
        .output()?;
    assert_eq!(output.status.success(), false, "overlong filename accepted");
    assert_eq!(
        String::from_utf8(output.stderr)?.contains("os error 36"),
        true,
        "metadata error discarded"
    );
    Ok(())
}
