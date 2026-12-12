//! Physical panel and independent reader across a runtime restart.
use pretty_assertions::assert_eq;

use super::*;

#[rstest]
#[cfg_attr(not(coverage), ignore = "requires private Weston")]
#[case("a * 3", "current")]
#[case("bad", "broken")]
fn native(#[case] expression: &str, #[case] expected: &str) -> Result<(), Failure> {
    let p = Project::new()?;
    let note = entity(&p, "Units", "count=12")?;
    let key = id(&note)?;
    let selection = json!({"id":key,"address":{"kind":"entity","name":"count"}});
    let input = json!({"host":"notes","formula":{"sources":[selection],"expression":expression}});
    let mut child = Command::new("bash")
        .args([
            "../../scripts/test-hosted.sh",
            env!("CARGO_BIN_EXE_cabochon-workspace"),
        ])
        .arg(p.0.path())
        .args(["formula-hosted", key])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    child
        .stdin
        .take()
        .ok_or("pipe")?
        .write_all(&serde_json::to_vec(&input)?)?;
    let out = child.wait_with_output()?;
    assert_eq!(
        out.status.success(),
        true,
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let report: Value = serde_json::from_slice(&out.stdout)?;
    assert_eq!(report.get("state"), Some(&json!(expected)), "panel output");
    if expected == "current" {
        let result = run(&p, &[key], &json!({"op":"status","id":id(&report)?}))?;
        assert_eq!(result.get("value"), Some(&json!(36)), "reopen");
    }
    Ok(())
}

#[rstest]
#[cfg_attr(not(coverage), ignore = "requires private Xvfb")]
fn keyboard() -> Result<(), Failure> {
    let p = Project::new()?;
    let note = entity(&p, "Amounts", "count=12")?;
    let key = id(&note)?;
    let selection = json!({"id":key,"address":{"kind":"entity","name":"count"}});
    let input = json!({"host":"notes","formula":{"sources":[selection],"expression":"a * 2"}});
    let dir = cap_std::fs::Dir::open_ambient_dir(p.0.path(), cap_std::ambient_authority())?;
    dir.write("request", serde_json::to_vec(&input)?)?;
    let out = Command::new("timeout")
        .current_dir(p.0.path())
        .env("XVFB_TEST_DISPLAY", "private")
        .args([
            "-k",
            "3",
            "35",
            "xvfb-run",
            "-n",
            "350",
            "-a",
            "bash",
            concat!(env!("CARGO_MANIFEST_DIR"), "/tests/formula-keys.sh"),
            env!("CARGO_BIN_EXE_cabochon-workspace"),
            key,
        ])
        .output()?;
    assert_eq!(
        out.status.success(),
        true,
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let report: Value = serde_json::from_slice(&out.stdout)?;
    assert_eq!(
        report.get("value"),
        Some(&json!(48)),
        "keyboard calculation"
    );
    Ok(())
}

#[rstest]
fn unavailable() -> Result<(), Failure> {
    let p = Project::new()?;
    for sources in [
        json!([]),
        json!([{"id":"01".repeat(16),"address":{"kind":"image"}}]),
    ] {
        let input = json!({"host":"paint","formula":{"sources":sources,"expression":"a"}});
        let response: Value =
            serde_json::from_slice(&p.bytes("formula-desktop", &serde_json::to_vec(&input)?)?)?;
        assert_eq!(response, json!({"tools":[]}), "unexpected action");
    }
    Ok(())
}

#[cfg(target_os = "linux")]
#[rstest]
fn diagnostic_failure() -> Result<(), Failure> {
    let sink = cap_std::fs::OpenOptions::new().write(true).clone();
    let dir = cap_std::fs::Dir::open_ambient_dir("/dev", cap_std::ambient_authority())?;
    let status = Command::new(env!("CARGO_BIN_EXE_cabochon-workspace"))
        .stderr(dir.open_with("full", &sink)?.into_std())
        .status()?;
    assert_eq!(status.code(), Some(2), "diagnostic lost");
    Ok(())
}
