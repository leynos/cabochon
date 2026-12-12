//! Run the four representative tasks and check content-free aggregate evidence.
use pretty_assertions::assert_eq;
use rstest::rstest;
use serde_json::{Value, json};

use super::support::{Failure, Project, edit};

/// Retain only the oracle for the task's independently observed result.
fn check(request: &Value, path: &str, expected: &Value) -> Value {
    json!({"request":request,"check":{"pointer":path,"equals":expected}})
}

#[rstest]
fn workflows() -> Result<(), Failure> {
    let p = Project::new()?;
    let target = p.create("Private target")?;
    let note = p.create("Research")?;
    let linked = p.edit(&note, json!({"kind":"link","target":target.get("id")}))?;
    let moved = edit(
        &target,
        json!({"kind":"locate","title":"Relocated","folder":"Archive"}),
    );
    let read = json!({"op":"show","id":note.get("id")});
    let mut steps = vec![
        json!({"request":moved}),
        check(&read, "/note/links/0", target.get("id").ok_or("id")?),
    ];
    let mut page = linked;
    let mut recovery = vec![];
    for (editor, initial, change, path, expected) in [
        (
            "cabochon.frame",
            json!({"columns":[{"name":"Private field","kind":"integer"}],"rows":[[5]]}),
            json!({"kind":"set","value":8}),
            "/views/0/value/rows/0/0",
            json!(8),
        ),
        (
            "cabochon.diagram",
            json!("broken"),
            json!("flowchart LR\nA[5] --> B"),
            "/views/1/value/edges/0/0/1",
            json!(5),
        ),
        (
            "cabochon.paint",
            json!([[[0, 0, 0, 255]]]),
            json!({"x":0,"y":0,"rgba":[255,0,0,255]}),
            "/views/2/value/0/0/0",
            json!(255),
        ),
    ] {
        let source = p.run(json!({"op":"focus","editor":editor,"initial":initial}))?;
        let id = source.get("id");
        page = p.edit(
            &page,
            json!({"kind":"insert","source":id,"view":"full","width":128}),
        )?;
        steps.push(json!({"request":{"op":"focus","editor":editor,"id":id,"expected":source.get("revision"),"change":change}}));
        steps.push(check(&read, path, &expected));
        if editor == "cabochon.paint" {
            let pinned = p.create("Pinned")?;
            p.edit(&pinned,json!({"kind":"insert","source":id,"view":"full","width":128,"pin":source.get("revision")}))?;
            recovery.push(json!({"request":{"op":"show","id":pinned.get("id")}}));
            recovery.push(json!({"request":{"op":"show","id":note.get("id"),"disabled":[editor]}}));
            recovery.push(
                json!({"request":{"op":"focus","editor":editor,"id":id,"disabled":[editor]}}),
            );
            recovery.push(json!({"request":read}));
        }
    }
    steps.extend(recovery);
    let totals: Value =
        serde_json::from_slice(&p.bytes("evaluate", &serde_json::to_vec(&steps)?)?)?;
    insta::assert_snapshot!(totals.to_string(),@r#"{"workspace_completions_total":4,"workspace_provider_failures_total":2,"workspace_refusals_total":1,"workspace_stale_total":1,"workspace_switches_total":8,"workspace_tasks_total":4}"#);
    let restored = p.run(&read)?;
    assert_eq!(
        restored.pointer("/views/2/value/0/0/0"),
        Some(&json!(255)),
        "recovered paint"
    );
    assert_eq!(restored.get("note"), page.get("note"), "note mutated");
    assert_eq!(
        p.run(json!({"op":"tree"}))?.pointer("/2/title"),
        Some(&json!("Relocated")),
        "move missing"
    );
    Ok(())
}

#[rstest]
fn missed_task() -> Result<(), Failure> {
    let p = Project::new()?;
    p.reject("evaluate", json!([]), "limits")?;
    let step = check(&json!({"op":"tree"}), "/0", &json!("secret"));
    let totals: Value =
        serde_json::from_slice(&p.bytes("evaluate", &serde_json::to_vec(&[step])?)?)?;
    assert_eq!(
        totals.get("workspace_completions_total"),
        Some(&json!(0)),
        "unmet oracle counted"
    );
    assert_eq!(
        totals.get("workspace_tasks_total"),
        Some(&json!(1)),
        "missing denominator"
    );
    Ok(())
}
