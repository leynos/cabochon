//! Cross-process page rendering and native editor delivery.
use pretty_assertions::assert_eq;
use rstest::rstest;
use serde_json::{Value, json};

use super::support::{Failure, Project};

fn render(p: &Project, mode: &str, command: &Value) -> Result<Value, Failure> {
    Ok(serde_json::from_slice(
        &p.bytes(mode, &serde_json::to_vec(command)?)?,
    )?)
}

#[rstest]
fn page() -> Result<(), Failure> {
    let p = Project::new()?;
    let mut page =
        p.run(json!({"op":"create","folder":"","title":"Report","text":"Start\n\nFindings"}))?;
    for (editor, initial) in [
        (
            "cabochon.frame",
            json!({"columns":[{"kind":"integer","name":"Cost"}],"rows":[[321]]}),
        ),
        ("cabochon.diagram", json!("flowchart TD\nA[5] --> B")),
        ("cabochon.diagram", json!("bad")),
        ("cabochon.paint", json!([[[0, 255, 0, 255]]])),
    ] {
        let source = p.run(json!({"op":"focus","editor":editor,"initial":initial}))?;
        page = p.edit(
            &page,
            json!({"kind":"insert","source":source.get("id"),"view":"full","width":128}),
        )?;
    }
    let summary = p.create("Appendix")?;
    page = p.edit(
        &page,
        json!({"kind":"insert","source":summary.get("id"),"view":"summary","width":100}),
    )?;
    let show = json!({"op":"show","id":page.get("id")});
    let accessible = render(&p, "accessibility", &show)?;
    let contents = accessible
        .get("contents")
        .and_then(Value::as_array)
        .ok_or("reading order")?;
    let labels = contents
        .iter()
        .filter_map(|node| node.get("label")?.as_str())
        .collect::<Vec<_>>();
    for label in ["Report", "Findings", "Cost", "321", "A [5]  -->  B"] {
        assert_eq!(
            labels.contains(&label),
            true,
            "missing {label} in {labels:?}"
        );
    }
    assert_eq!(
        labels.iter().any(|s| s.contains("Line 1")),
        true,
        "diagnostic"
    );
    let bytes = p.bytes("pdf", &serde_json::to_vec(&show)?)?;
    assert_eq!(bytes.starts_with(b"%PDF-"), true, "page export");
    let disabled = json!({"op":"show","id":page.get("id"),"disabled":["cabochon.paint"]});
    let without = render(&p, "accessibility", &disabled)?;
    assert_eq!(
        without.to_string().contains("unavailable"),
        true,
        "placeholder"
    );
    assert_eq!(
        p.bytes("pdf", &serde_json::to_vec(&disabled)?)? == bytes,
        false,
        "missing image had no effect"
    );
    assert_eq!(p.run(show)?, page, "export mutated content");
    Ok(())
}

#[rstest]
fn reject_partial_page() -> Result<(), Failure> {
    let p = Project::new()?;
    let note =
        p.run(json!({"op":"create","folder":"","title":"Large","text":"line\n".repeat(100)}))?;
    p.reject("pdf", json!({"op":"show","id":note.get("id")}), "limits")?;
    p.reject("pdf", json!({"op":"tree"}), "invalid")?;
    p.reject("desktop", json!({"read":{"op":"tree"}}), "invalid")?;
    Ok(())
}

#[rstest]
#[case("cabochon.frame",json!({"columns":[{"name":"Total","kind":"integer"}],"rows":[[9]]}),r#"{"kind":"set","value":12}"#)]
#[case("cabochon.paint",json!([[[0,255,0,255]]]),r#"{"x":0,"y":0,"rgba":[1,2,3,255]}"#)]
#[case("cabochon.diagram",json!("bad"),"flowchart LR\nA --> B")]
#[cfg_attr(not(coverage), ignore = "requires a private Weston session")]
fn desktop(
    #[case] editor: &str,
    #[case] initial: Value,
    #[case] draft: &str,
) -> Result<(), Failure> {
    let p = Project::new()?;
    let first = p.run(json!({"op":"focus","editor":editor,"initial":initial}))?;
    let page = p.create("Note")?;
    let placed = p.edit(
        &page,
        json!({"kind":"insert","source":first.get("id"),"view":"full","width":128}),
    )?;
    let read = json!({"op":"focus","editor":editor,"id":first.get("id")});
    let saved = render(&p, "hosted", &json!({"read":read,"draft":draft}))?;
    assert_eq!(
        saved.get("source") == first.get("source"),
        false,
        "command omitted"
    );
    assert_eq!(p.run(&read)?, saved, "reopen editor");
    let note_read = json!({"op":"show","id":placed.get("id")});
    let reopened = render(&p, "hosted", &json!({"read":note_read}))?;
    assert_eq!(
        reopened.pointer("/views/0/value"),
        saved.get("value"),
        "application switch"
    );
    assert_eq!(
        reopened.get("note"),
        placed.get("note"),
        "placement identity"
    );
    let restored = render(&p, "hosted", &json!({"read":read,"undo":true}))?;
    assert_eq!(restored.get("source"), first.get("source"), "native undo");
    Ok(())
}

#[rstest]
#[cfg_attr(not(coverage), ignore = "requires a private Weston session")]
fn note_window() -> Result<(), Failure> {
    let p = Project::new()?;
    let note = p.create("Draft")?;
    let read = json!({"op":"show","id":note.get("id")});
    p.reject("hosted", json!({"read":read,"undo":true}), "workspace:")?;
    let updated = render(&p, "hosted", &json!({"read":read,"draft":"Revised"}))?;
    assert_eq!(
        updated.pointer("/note/text"),
        Some(&json!("Revised")),
        "hosted save"
    );
    assert_eq!(p.run(read)?, updated, "direct reopen");
    Ok(())
}

#[rstest]
#[cfg_attr(not(coverage), ignore = "requires a private Xvfb display")]
fn keyboard() -> Result<(), Failure> {
    let p = Project::new()?;
    let note = p.create("Draft")?;
    let dir = cap_std::fs::Dir::open_ambient_dir(p.0.path(), cap_std::ambient_authority())?;
    let request = json!({"read":{"op":"show","id":note.get("id")}});
    dir.write("request", serde_json::to_vec(&request)?)?;
    let result = std::process::Command::new("timeout")
        .current_dir(p.0.path())
        .env("XVFB_TEST_DISPLAY", "private")
        .args([
            "-k",
            "3",
            "35",
            "xvfb-run",
            "-n",
            "250",
            "-a",
            "bash",
            concat!(env!("CARGO_MANIFEST_DIR"), "/tests/keyboard.sh"),
            env!("CARGO_BIN_EXE_cabochon-workspace"),
        ])
        .output()?;
    assert_eq!(
        result.status.success(),
        true,
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        serde_json::from_slice::<Value>(&result.stdout)?,
        note,
        "read-only keyboard session"
    );
    Ok(())
}

#[rstest]
#[cfg_attr(not(coverage), ignore = "requires a private Weston session")]
fn disabled_after_save() -> Result<(), Failure> {
    let p = Project::new()?;
    let target = p.create("Target")?;
    let note = p.create("Source")?;
    let placed = p.edit(
        &note,
        json!({"kind":"insert","source":target.get("id"),"view":"full","width":300}),
    )?;
    let read = json!({"op":"show","id":placed.get("id"),"disabled":["cabochon.note"]});
    let updated = render(&p, "hosted", &json!({"read":read,"draft":"Saved"}))?;
    assert_eq!(
        updated.pointer("/views/0/state"),
        Some(&json!("unavailable")),
        "save restored disabled provider"
    );
    assert_eq!(p.run(read)?, updated, "changed after restart");
    Ok(())
}

#[rstest]
fn headless_refusal() -> Result<(), Failure> {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    let p = Project::new()?;
    let note = p.create("Source")?;
    let mut child = Command::new(env!("CARGO_BIN_EXE_cabochon-workspace"))
        .arg(p.0.path())
        .arg("desktop")
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("WAYLAND_SOCKET")
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let request = json!({"read":{"op":"show","id":note.get("id")}});
    child
        .stdin
        .take()
        .ok_or("pipe")?
        .write_all(&serde_json::to_vec(&request)?)?;
    let output = child.wait_with_output()?;
    assert_eq!(
        String::from_utf8(output.stderr)?.contains("cannot present"),
        true,
        "missing desktop"
    );
    Ok(())
}
