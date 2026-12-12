//! Drive the real application in a new directory for every scenario.

#[path = "application/behaviour.rs"]
mod behaviour;
use std::process::Command;

use camino::Utf8Path;
use cap_std::{ambient_authority, fs_utf8::Dir};
use pretty_assertions::assert_eq;
use rstest::{fixture, rstest};
use tempfile::TempDir;

type Error = Box<dyn std::error::Error>;

/// Own the directory until the last assertion.
struct Workspace {
    /// Handle for creating resources and examining exports.
    dir: Dir,
    /// Cleanup and child working directory.
    temp: TempDir,
}

#[fixture]
fn workspace() -> Result<Workspace, Error> {
    let temp = tempfile::tempdir()?;
    let path = Utf8Path::from_path(temp.path()).ok_or("temp path")?;
    Ok(Workspace {
        dir: Dir::open_ambient_dir(path, ambient_authority())?,
        temp,
    })
}

impl Workspace {
    /// Execute with a fixed locale unless explicitly overridden.
    fn invoke(&self, args: &[&str], success: bool) -> Result<String, Error> {
        let output = Command::new(env!("CARGO_BIN_EXE_cabochon-hello-window"))
            .current_dir(self.temp.path())
            .args(args)
            .output()?;
        let stderr = String::from_utf8(output.stderr)?;
        assert_eq!(
            output.status.success(),
            success,
            "status for {args:?}: {stderr}"
        );
        if success {
            Ok(String::from_utf8(output.stdout)?)
        } else {
            Ok(stderr)
        }
    }

    /// Run a bounded input script without relying on an ambient desktop.
    fn script(&self, text: &str, locale: &str) -> Result<String, Error> {
        self.dir.write("events", text)?;
        self.invoke(
            &[
                "run",
                "--shell",
                "headless",
                "--script",
                "events",
                "--export-dir",
                "bundle",
                "--fonts",
                "bundled",
                "--locale",
                locale,
            ],
            true,
        )
    }

    /// Content paths and semantic data must agree across representations.
    fn check_bundle(&self) -> Result<(), Error> {
        let dir = self.dir.open_dir("bundle")?;
        assert_eq!(dir.entries()?.count(), 8, "top-level artefacts");
        for path in ["content.pdf", "content-print.pdf", "clipboard/content.pdf"] {
            assert_eq!(dir.read(path)?.starts_with(b"%PDF"), true, "missing {path}");
        }
        for path in ["content.png", "thumbnail.png", "clipboard/content.png"] {
            assert_eq!(
                dir.read(path)?.starts_with(b"\x89PNG"),
                true,
                "missing {path}"
            );
        }
        let json = |file: &str| -> Result<serde_json::Value, Error> {
            Ok(serde_json::from_slice(&dir.read(file)?)?)
        };
        let manifest = json("export.json")?;
        let controls = json("accessibility.json")?;
        let hits = json("hit-map.json")?;
        let regions = manifest
            .get("hits")
            .and_then(serde_json::Value::as_array)
            .ok_or("hit regions")?;
        assert_eq!(regions.len(), 2, "document buttons");
        assert_eq!(
            manifest
                .pointer("/fonts/0/family")
                .and_then(serde_json::Value::as_str),
            Some("Noto Sans"),
            "primary face"
        );
        assert_eq!(
            controls
                .pointer("/controls/0/name")
                .and_then(serde_json::Value::as_str),
            Some("Export"),
            "button name"
        );
        assert_eq!(
            controls.pointer("/controls/0/region"),
            regions.first(),
            "control target"
        );
        assert_eq!(
            hits.pointer("/contents/0/region"),
            regions.first(),
            "hit target"
        );
        json("clipboard/geometry.json")?;
        Ok(())
    }
}

#[rstest]
#[case("en-GB")]
#[case("en-XA")]
#[case("ar-XB")]
fn localized_script(workspace: Result<Workspace, Error>, #[case] tag: &str) -> Result<(), Error> {
    let text = workspace?.script(include_str!("fixtures/hello.script"), tag)?;
    assert_eq!(
        text.matches("command=app.about outcome=Dialog(About)")
            .count(),
        2,
        "routes differ"
    );
    assert_eq!(
        text.contains("command=app.quit outcome=Quit"),
        true,
        "failed to quit"
    );
    assert_eq!(
        text.contains("windows=0 frames=15"),
        true,
        "wrong surface lifecycle"
    );
    Ok(())
}

#[rstest]
fn direct_export(workspace: Result<Workspace, Error>) -> Result<(), Error> {
    let fixture = workspace?;
    fixture.dir.create_dir("bundle")?;
    let args = ["export", "--out", "bundle", "--locale", "en-GB"];
    fixture.invoke(&args, true)?;
    fixture.check_bundle()?;
    fixture.dir.write("bundle/foreign", "unchanged")?;
    assert_eq!(
        fixture.invoke(&args, false)?.contains("--force"),
        true,
        "accepted non-empty directory"
    );
    assert_eq!(
        fixture.dir.read_to_string("bundle/foreign")?,
        "unchanged",
        "foreign bytes changed"
    );
    #[cfg(target_os = "linux")]
    {
        fixture.invoke(
            &["export", "--out", "bundle", "--force", "--locale", "en-GB"],
            true,
        )?;
        fixture.check_bundle()?;
    }
    assert_eq!(fixture.dir.entries()?.count(), 1, "staging leak");
    Ok(())
}

#[rstest]
#[case("key Ctrl+E\ninvalid", "line 2")]
#[case("menu bad", "line 1")]
#[case(&"key Tab\n".repeat(257),"256 lines")]
#[case(&"x".repeat(65537),"64 KiB")]
fn script_rejection(
    workspace: Result<Workspace, Error>,
    #[case] source: &str,
    #[case] cause: &str,
) -> Result<(), Error> {
    let fixture = workspace?;
    fixture.dir.write("events", source)?;
    let message = fixture.invoke(
        &[
            "run",
            "--shell",
            "headless",
            "--fonts",
            "bundled",
            "--script",
            "events",
            "--export-dir",
            "bundle",
        ],
        false,
    )?;
    assert_eq!(
        message.contains(cause),
        true,
        "expected {cause} in {message}"
    );
    assert_eq!(fixture.dir.entries()?.count(), 1, "partial script executed");
    Ok(())
}

#[rstest]
fn missing_destination(workspace: Result<Workspace, Error>) -> Result<(), Error> {
    let fixture = workspace?;
    fixture.dir.write(
        "events",
        "key Ctrl+E\nkey Escape\nkey Ctrl+P\nkey Escape\nclose",
    )?;
    let output = fixture.invoke(
        &[
            "run", "--shell", "headless", "--script", "events", "--fonts", "bundled",
        ],
        true,
    )?;
    assert_eq!(
        output.contains("outcome=Dialog(Alert)"),
        true,
        "missing export alert"
    );
    assert_eq!(
        output.contains("outcome=Panel(\"print\")"),
        true,
        "missing print preview"
    );
    Ok(())
}

#[rstest]
fn view_commands(workspace: Result<Workspace, Error>) -> Result<(), Error> {
    let fixture = workspace?;
    let text = fixture.script(
        concat!(
            "key Ctrl+I\nkey Ctrl+I\nkey Ctrl+K\nkey Escape\n",
            "key Ctrl+Plus\nkey Escape\nmenu 1\nitem 1 3\nkey Escape\n",
            "menu 2\nitem 2 1\nkey Escape\nkey Ctrl+Q\n"
        ),
        "en-GB",
    )?;
    for panel in ["appearance", "zoom", "diagnostics", "palette"] {
        assert_eq!(
            text.contains(&format!("Panel({panel:?})")),
            true,
            "missing {panel} in {text}"
        );
    }
    assert_eq!(
        text.matches("outcome=Inspector").count(),
        2,
        "inspector toggle"
    );
    Ok(())
}

#[rstest]
fn fallback_export(workspace: Result<Workspace, Error>) -> Result<(), Error> {
    let fixture = workspace?;
    fixture.script(
        "key Shift+Tab\ntext \"你好\"\nkey Tab\nkey Ctrl+E\nclose",
        "en-GB",
    )?;
    let manifest: serde_json::Value =
        serde_json::from_slice(&fixture.dir.read("bundle/export.json")?)?;
    assert_eq!(
        manifest
            .pointer("/fallbacks/0")
            .and_then(serde_json::Value::as_u64),
        Some(3),
        "missing actual fallback"
    );
    let bytes = fixture.dir.read("bundle/content.pdf")?;
    let message = fixture.invoke(
        &[
            "run",
            "--shell",
            "headless",
            "--script",
            "events",
            "--export-dir",
            "bundle",
            "--fonts",
            "bundled",
        ],
        false,
    )?;
    assert_eq!(
        message.contains("application command failed"),
        true,
        "export failure suppressed"
    );
    assert_eq!(
        fixture.dir.read("bundle/content.pdf")?,
        bytes,
        "changed existing export"
    );
    Ok(())
}

#[rstest]
fn destination_is_a_file(workspace: Result<Workspace, Error>) -> Result<(), Error> {
    let fixture = workspace?;
    fixture.dir.write("keep", "precious")?;
    let text = fixture.invoke(&["export", "--out", "keep", "--force"], false)?;
    assert_eq!(text.contains("not a directory"), true, "unexpected failure");
    assert_eq!(
        fixture.dir.read_to_string("keep")?,
        "precious",
        "replaced regular file"
    );
    Ok(())
}

#[rstest]
fn system_policy(workspace: Result<Workspace, Error>) -> Result<(), Error> {
    let fixture = workspace?;
    let output = fixture.invoke(
        &["run", "--shell", "headless", "--fonts", "bundled+system"],
        true,
    )?;
    assert_eq!(output.contains("frames=1"), true, "no presentation");
    let result = fixture.invoke(
        &[
            "run", "--shell", "headless", "--script", ".", "--fonts", "bundled",
        ],
        false,
    )?;
    assert_eq!(
        result.contains("invalid script name"),
        true,
        "accepted directory script"
    );
    Ok(())
}

#[rstest]
fn preserve_working_directory(workspace: Result<Workspace, Error>) -> Result<(), Error> {
    let fixture = workspace?;
    fixture.dir.write("keep", "precious")?;
    let here = fixture.temp.path().to_str().ok_or("working directory")?;
    let text = fixture.invoke(&["export", "--out", here, "--force"], false)?;
    assert_eq!(
        text.contains("working directory"),
        true,
        "unexpected failure"
    );
    assert_eq!(
        fixture.dir.read_to_string("keep")?,
        "precious",
        "lost working files"
    );
    Ok(())
}

#[rstest]
fn directory_script(workspace: Result<Workspace, Error>) -> Result<(), Error> {
    let fixture = workspace?;
    fixture.dir.create_dir("events")?;
    let text = fixture.invoke(&["run", "--shell", "headless", "--script", "events"], false)?;
    assert_eq!(
        text.contains("regular script"),
        true,
        "read directory as script"
    );
    Ok(())
}
