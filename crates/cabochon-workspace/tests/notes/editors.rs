//! Exercise focused editing and independent embedded readers across restarts.
use pretty_assertions::assert_eq;
use rstest::rstest;
use serde_json::{Value, json};

use super::support::{Failure, Project};

fn update(value: &Value, change: impl serde::Serialize) -> Value {
    json!({"op":"focus","id":value.get("id"),"editor":value.get("editor"),"expected":value.get("revision"),"change":change})
}

#[rstest]
#[case("cabochon.frame",json!({"columns":[{"name":"Cost","kind":"integer"}],"rows":[[5]]}),json!({"kind":"set","value":8}))]
#[case("cabochon.diagram",json!("flowchart LR\nA[5] --> B"),json!("flowchart TD\nA[8] --> B"))]
#[case("cabochon.paint",json!([[[255,0,0,255]]]),json!({"x":0,"y":0,"rgba":[0,255,0,255]}))]
fn switch(
    #[case] editor: &str,
    #[case] initial: Value,
    #[case] change: Value,
) -> Result<(), Failure> {
    let p = Project::new()?;
    let first = p.run(json!({"op":"focus","editor":editor,"initial":initial}))?;
    let id = first.get("id");
    let mut page = p.create("Report")?;
    for view in ["full", "full", "summary", "unknown"] {
        page = p.edit(
            &page,
            json!({"kind":"insert","source":id,"view":view,"width":128}),
        )?;
    }
    let inspect = json!({"op":"show","id":page.get("id")});
    let request = update(&first, &change);
    p.reject("read-only", &request, "permission")?;
    let second = p.run(&request)?;
    assert_eq!(second.get("id"), id, "source replaced");
    assert_eq!(
        second.get("source") == first.get("source"),
        false,
        "no change"
    );
    p.reject("", &request, "reload")?;
    let focused = json!({"op":"focus","editor":editor,"id":id});
    assert_eq!(p.run(&focused)?, second, "focused content");
    p.reject(
        "",
        json!({"op":"focus","editor":editor,"id":id,"disabled":[editor]}),
        "unavailable",
    )?;
    let missing = p.run(json!({"op":"show","id":page.get("id"),"disabled":[editor]}))?;
    assert_eq!(
        missing.pointer("/views/0/state"),
        Some(&json!("unavailable")),
        "disabled provider"
    );
    assert_eq!(missing.get("note"), page.get("note"), "lost placements");
    let reopened = p.run(&inspect)?;
    for path in ["/views/0/value", "/views/1/value"] {
        assert_eq!(
            reopened.pointer(path),
            second.get("value"),
            "projection diverged"
        );
    }
    assert_eq!(
        reopened.pointer("/views/2/value"),
        second.get("summary"),
        "wrong summary"
    );
    assert_eq!(
        reopened.pointer("/views/3/state"),
        Some(&json!("unavailable")),
        "invented view"
    );
    let restored = p.run(update(&second, json!({"kind":"undo"})))?;
    assert_eq!(restored.get("source"), first.get("source"), "undo");
    assert_eq!(
        p.run(inspect)?.pointer("/views/0/value"),
        first.get("value"),
        "stale after undo"
    );
    Ok(())
}

#[rstest]
fn cells() -> Result<(), Failure> {
    let p = Project::new()?;
    let editor = "cabochon.frame";
    let initial = json!({"columns":[{"name":"Done","kind":"boolean"}],"rows":[[true]]});
    let first = p.run(json!({"op":"focus","editor":editor,"initial":initial}))?;
    let column = p.run(update(
        &first,
        json!({"kind":"column","column":{"name":"Task","kind":"text"},"fill":"Read"}),
    ))?;
    let row = p.run(update(
        &column,
        json!({"kind":"row","values":[false,"Write"]}),
    ))?;
    let selected = p.run(update(&row, json!({"kind":"select","cell":[1,1]})))?;
    p.reject(
        "",
        update(&selected, json!({"kind":"set","value":100})),
        "invalid",
    )?;
    p.reject(
        "",
        update(&selected, json!({"kind":"select","cell":[2,0]})),
        "limits",
    )?;
    let final_state = p.run(update(&selected, json!({"kind":"set","value":"Draw"})))?;
    assert_eq!(
        final_state.pointer("/value/rows"),
        Some(&json!([[true, "Read"], [false, "Draw"]])),
        "typed row"
    );
    Ok(())
}

#[rstest]
#[case("bad", 1, 1)]
#[case("flowchart LR", 2, 1)]
#[case("flowchart TD\nA ??? B", 2, 3)]
#[case("flowchart LR\n\nA -->", 3, 6)]
fn invalid_diagram(
    #[case] text: &str,
    #[case] line: u32,
    #[case] column: u32,
) -> Result<(), Failure> {
    let p = Project::new()?;
    let first = p.run(json!({"op":"focus","editor":"cabochon.diagram","initial":text}))?;
    assert_eq!(first.get("source"), Some(&json!(text)), "lost draft");
    assert_eq!(first.pointer("/value/line"), Some(&json!(line)), "line");
    assert_eq!(
        first.pointer("/value/column"),
        Some(&json!(column)),
        "column"
    );
    let valid = p.run(update(&first, "flowchart LR\nA[5] --> B[8]"))?;
    assert_eq!(
        valid.pointer("/value/edges/0/1"),
        Some(&json!(["B", 8])),
        "repair"
    );
    Ok(())
}

#[rstest]
fn refuse_invalid() -> Result<(), Failure> {
    let p = Project::new()?;
    let editor = "cabochon.frame";
    for data in [
        json!({"columns":[],"rows":[]}),
        json!({"columns":[{"kind":"text","name":""}],"rows":[[""]]}),
        json!({"columns":[{"kind":"text","name":"T"}],"rows":[[]]}),
    ] {
        p.reject(
            "",
            json!({"op":"focus","editor":editor,"initial":data}),
            "workspace:",
        )?;
    }
    p.reject(
        "",
        json!({"op":"focus","editor":editor,"initial":{},"change":{}}),
        "invalid",
    )?;
    p.reject(
        "",
        json!({"op":"focus","editor":"cabochon.paint","initial":[[],[]]}),
        "limits",
    )?;
    p.reject(
        "",
        json!({"op":"focus","editor":"cabochon.diagram","initial":"A".repeat(8193)}),
        "limits",
    )?;
    let note = p.create("Source")?;
    p.reject(
        "",
        json!({"op":"focus","editor":editor,"id":note.get("id"),"initial":{}}),
        "invalid",
    )?;
    let page = p.edit(
        &note,
        json!({"kind":"insert","source":"ab".repeat(16),"view":"full","width":320}),
    )?;
    let source = p.run(json!({"op":"focus","editor":"cabochon.paint","initial":[[[1,2,3,4]]]}))?;
    let damaged = p.edit(
        &page,
        json!({"kind":"insert","source":source.get("id"),"view":"full","width":320}),
    )?;
    super::support::imported::replace(
        &p,
        source.get("id").and_then(Value::as_str).ok_or("source")?,
        &json!({}),
    )?;
    let reopened = p.run(json!({"op":"show","id":damaged.get("id")}))?;
    assert_eq!(
        reopened.pointer("/views/1/state"),
        Some(&json!("malformed")),
        "corrupted source"
    );
    Ok(())
}
