//! Real project operations, one host and one set of grants per process.
use std::{
    io::Write,
    process::{Command, Output, Stdio},
};

use pretty_assertions::assert_eq;
use rstest::rstest;
use serde_json::{Value, json};

use super::support::{Failure, Project};

fn invoke(p: &Project, allowed: &[&str], body: &Value) -> Result<Output, Failure> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_cabochon-workspace"))
        .arg(p.0.path())
        .arg("formula")
        .args(allowed)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    child
        .stdin
        .take()
        .ok_or("pipe")?
        .write_all(&serde_json::to_vec(body)?)?;
    Ok(child.wait_with_output()?)
}

fn run(p: &Project, allowed: &[&str], body: &Value) -> Result<Value, Failure> {
    let output = invoke(p, allowed, body)?;
    if !output.status.success() {
        return Err(String::from_utf8(output.stderr)?.into());
    }
    Ok(serde_json::from_slice(&output.stdout)?)
}

fn id(v: &Value) -> Result<&str, Failure> {
    v.get("id")
        .and_then(Value::as_str)
        .ok_or_else(|| "identity".into())
}

fn entity(p: &Project, title: &str, text: &str) -> Result<Value, Failure> {
    p.run(json!({"op":"create","title":title,"text":text,"folder":""}))
}

/// Apply the identical failure sequence to every provider and the note host.
#[rstest]
#[case("notes",json!("units=1250"),json!({"kind":"entity","name":"units"}))]
#[case("frame",json!({"columns":[{"kind":"integer","name":"Amount"}],"rows":[[1250]]}),json!({"kind":"cell","row":0,"column":0}))]
#[case("diagram",json!("flowchart LR\nA[1250] --> B"),json!({"kind":"vertex","name":"A"}))]
#[case("currency",Value::Null,json!({"kind":"balance"}))]
fn matrix(
    #[case] host: &str,
    #[case] initial: Value,
    #[case] address: Value,
) -> Result<(), Failure> {
    let p = Project::new()?;
    let source = match host {
        "currency" => {
            p.bytes("import", include_bytes!("../sterling.project"))?;
            json!({"id":"01".repeat(16)})
        }
        "notes" => entity(&p, "Units", initial.as_str().ok_or("text")?)?,
        _ => p.run(json!({"op":"focus","editor":format!("cabochon.{host}"),"initial":initial}))?,
    };
    let key = id(&source)?;
    let selection = json!({"id":key,"address":address});
    for context in ["notes", host] {
        let query = json!({"op":"tools","host":context,"selection":selection});
        let available = run(&p, &[key], &query)?;
        assert_eq!(
            available.pointer("/tools/0/name"),
            Some(&json!("Formula")),
            "missing tool"
        );
        assert_eq!(
            run(&p, &[], &query)?,
            json!({"tools":[]}),
            "unapproved query"
        );
    }
    let create = json!({"op":"create","formula":{"expression":"a * 2","sources":[selection]}});
    let relation = run(&p, &[key], &create)?;
    assert_eq!(relation.get("value"), Some(&json!(2500)), "result");
    let result = id(&relation)?;
    let inspect = json!({"op":"status","id":result});
    let before = p.archive()?;
    for offline in [vec![], vec![key]] {
        let status = json!({"op":"status","id":result,"offline":offline});
        assert_eq!(
            run(&p, &[], &status)?,
            json!({"state":"denied"}),
            "denied cache"
        );
    }
    let broken = json!({"op":"status","id":result,"offline":[key]});
    assert_eq!(
        run(&p, &[key], &broken)?,
        json!({"state":"broken"}),
        "provider outage"
    );
    let refresh = json!({"op":"refresh","id":result,"expected":relation.get("revision")});
    assert_eq!(
        run(&p, &[key], &refresh)?,
        json!({"state":"denied"}),
        "missing output capability"
    );
    assert_eq!(
        run(&p, &[key, result, "--withdraw"], &refresh)?,
        json!({"state":"denied"}),
        "late withdrawal"
    );
    assert_eq!(before, p.archive()?, "partial publication");
    let recovered = run(&p, &[key], &inspect)?;
    assert_eq!(recovered.get("value"), relation.get("value"), "cache lost");
    assert_eq!(
        recovered.get("revision"),
        relation.get("revision"),
        "revision advanced"
    );
    Ok(())
}

#[rstest]
fn across_documents() -> Result<(), Failure> {
    let p = Project::new()?;
    let note = entity(&p, "Budget", "units=8")?;
    let diagram = p.run(
        json!({"op":"focus","editor":"cabochon.diagram","initial":"flowchart TD\nA --> B[2]"}),
    )?;
    let left = id(&note)?;
    let right = id(&diagram)?;
    let sources = json!([{"id":left,"address":{"kind":"entity","name":"units"}},{"id":right,"address":{"kind":"vertex","name":"B"}}]);
    let create = json!({"op":"create","formula":{"sources":sources,"expression":"a + b"}});
    let link = run(&p, &[left, right], &create)?;
    let output = id(&link)?;
    let allowed = [left, right, output];
    let inspect = json!({"op":"status","id":output});
    let refresh = json!({"op":"refresh","id":output,"expected":link.get("revision")});
    assert_eq!(link.get("value"), Some(&json!(10)), "sum");
    let moved = p.edit(
        &note,
        json!({"kind":"locate","title":"Costs","folder":"Reports"}),
    )?;
    let stale = run(&p, &allowed, &inspect)?;
    assert_eq!(stale.get("state"), Some(&json!("stale")), "move");
    assert_eq!(stale.get("value"), None, "old result reported current");
    assert_eq!(
        stale.pointer("/last_success/value"),
        Some(&json!(10)),
        "verified history"
    );
    assert_eq!(
        run(&p, &[left], &inspect)?,
        json!({"state":"denied"}),
        "no stale disclosure"
    );
    p.edit(&moved, json!({"kind":"text","text":"units=18"}))?;
    assert_eq!(
        run(&p, &[left, output], &refresh)?,
        json!({"state":"denied"}),
        "missing right grant"
    );
    let revised = run(&p, &allowed, &refresh)?;
    assert_eq!(
        revised.get("transition"),
        Some(&json!(["refreshing", "current"])),
        "state"
    );
    assert_eq!(revised.get("value"), Some(&json!(20)), "changed sum");
    assert_eq!(revised.get("id"), link.get("id"), "identity");
    let before = p.archive()?;
    let conflict = invoke(&p, &allowed, &refresh)?;
    assert_eq!(
        String::from_utf8(conflict.stderr)?.contains("reload"),
        true,
        "stale edit"
    );
    assert_eq!(before, p.archive()?, "conflict published");
    Ok(())
}

#[rstest]
fn incompatible() -> Result<(), Failure> {
    let p = Project::new()?;
    let note = entity(&p, "Terms", "a=7\nb=3\nc=2\nc=4")?;
    let key = id(&note)?;
    let request = |name: &str| json!({"id":key,"address":{"kind":"entity","name":name}});
    for (host, selection) in [
        ("paint", request("a")),
        ("notes", request("c")),
        ("notes", request("")),
        ("notes", json!({"id":key,"address":{"kind":"image"}})),
        (
            "frame",
            json!({"id":key,"address":{"kind":"cell","row":0,"column":0}}),
        ),
    ] {
        let query = json!({"op":"tools","host":host,"selection":selection});
        assert_eq!(
            run(&p, &[key], &query)?,
            json!({"tools":[]}),
            "incompatible selection"
        );
    }
    let a = request("a");
    let b = request("b");
    let single = json!([a]);
    let pair = json!([a, b]);
    for (expression, sources, expected) in [("a", &single, 7), ("a - b", &pair, 4)] {
        let create = json!({"op":"create","formula":{"expression":expression,"sources":sources}});
        assert_eq!(
            run(&p, &[key], &create)?.get("value"),
            Some(&json!(expected)),
            "{expression}"
        );
    }
    for bad in [
        "a + b",
        "untrusted()",
        "a +",
        "a * 9223372036854775807",
        &"a".repeat(65),
    ] {
        let create = json!({"op":"create","formula":{"expression":bad,"sources":single}});
        assert_eq!(
            run(&p, &[key], &create)?,
            json!({"state":"broken"}),
            "invalid expression {bad}"
        );
    }
    let mixed = json!({"op":"create","formula":{"expression":"a + b","sources":[a,{"id":key,"address":{"kind":"balance"}}]}});
    assert_eq!(
        run(&p, &[key], &mixed)?,
        json!({"state":"broken"}),
        "mixed units"
    );
    let excessive = invoke(&p, &[key, key, key, key], &mixed)?;
    assert_eq!(excessive.status.success(), false, "excess consents");
    Ok(())
}

#[path = "formula/panel.rs"]
mod panel;

#[rstest]
fn forged_cache() -> Result<(), Failure> {
    let p = Project::new()?;
    let source = entity(&p, "Count", "n=5")?;
    let key = id(&source)?;
    let formula =
        json!({"sources":[{"id":key,"address":{"kind":"entity","name":"n"}}],"expression":"a"});
    let original = run(&p, &[key], &json!({"op":"create","formula":formula}))?;
    let forged = json!({"formula":formula,"result":999,"revisions":[source.get("revision")]});
    super::support::imported::replace(&p, id(&original)?, &forged)?;
    let report = run(&p, &[key], &json!({"op":"status","id":id(&original)?}))?;
    assert_eq!(
        report,
        json!({"state":"broken"}),
        "untrusted imported result"
    );
    p.edit(&source, json!({"kind":"text","text":"n=8"}))?;
    let changed = run(&p, &[key], &json!({"op":"status","id":id(&original)?}))?;
    assert_eq!(changed, json!({"state":"broken"}), "forged history");
    let graph = p.run(
        json!({"op":"focus","editor":"cabochon.diagram","initial":"flowchart LR\nA[2] --> A[3]"}),
    )?;
    let address = json!({"id":id(&graph)?,"address":{"kind":"vertex","name":"A"}});
    assert_eq!(
        run(
            &p,
            &[id(&graph)?],
            &json!({"op":"tools","host":"diagram","selection":address})
        )?,
        json!({"tools":[]}),
        "ambiguous vertex"
    );
    Ok(())
}

#[rstest]
fn balance_changed() -> Result<(), Failure> {
    let p = Project::new()?;
    p.bytes("import", include_bytes!("../sterling.project"))?;
    let key = "01".repeat(16);
    let formula = json!({"expression":"a","sources":[{"id":key,"address":{"kind":"balance"}}]});
    let link = run(&p, &[&key], &json!({"op":"create","formula":formula}))?;
    let output = id(&link)?;
    super::support::imported::replace(&p, &key, &json!({"base":"GBP","minor":1500}))?;
    let status = json!({"op":"status","id":output});
    let stale = run(&p, &[&key], &status)?;
    assert_eq!(
        stale,
        json!({"state":"stale","revision":link.get("revision")}),
        "no historical balance grant"
    );
    let refresh = json!({"op":"refresh","id":output,"expected":link.get("revision")});
    let current = run(&p, &[&key, output], &refresh)?;
    assert_eq!(current.get("value"), Some(&json!(1500)), "updated balance");
    let invalid = json!({"formula":formula,"revisions":[],"result":5});
    super::support::imported::replace(&p, output, &invalid)?;
    assert_eq!(
        run(&p, &[&key], &status)?,
        json!({"state":"broken"}),
        "missing source revision"
    );
    Ok(())
}

#[path = "formula/transfer.rs"]
mod transfer;
