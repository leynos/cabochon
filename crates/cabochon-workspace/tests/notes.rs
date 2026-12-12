//! Reopen the note graph, placements and undo cursor after each command.
mod support;
use std::cell::OnceCell;

use pretty_assertions::assert_eq;
use rstest::{fixture, rstest};
use rstest_bdd_macros::{given, scenario, then, when};
use serde_json::{Value, json};
use support::{Failure, Project, edit};

#[derive(Default)]
struct Graph(OnceCell<(Project, Value, Value)>);

#[fixture]
fn graph() -> Graph {
    // Keep the whole project alive through the import step.
    Graph::default()
}

#[given("two notes with reciprocal links")]
fn links(graph: &Graph) -> Result<(), Failure> {
    let p = Project::new()?;
    let a = p.create("Source")?;
    let b = p.create("Target")?;
    let left = p.edit(&a, json!({"kind":"link","target":b.get("id")}))?;
    let right = p.edit(&b, json!({"kind":"link","target":a.get("id")}))?;
    graph
        .0
        .set((p, left, right))
        .map_err(|_| "already initialized".into())
}

#[when("the destination moves to a new folder and title")]
fn rename(graph: &Graph) -> Result<(), Failure> {
    let (p, _, b) = graph.0.get().ok_or("graph")?;
    p.edit(
        b,
        json!({"kind":"locate","folder":"Research/Reading","title":"Moved"}),
    )?;
    Ok(())
}

#[then("the imported note graph still contains both links")]
fn imported(graph: &Graph) -> Result<(), Failure> {
    let (p, a, b) = graph.0.get().ok_or("graph")?;
    let other = Project::new()?;
    other.bytes("import", &p.archive()?)?;
    let tree = other.run(json!({"op":"tree"}))?;
    assert_eq!(tree.pointer("/1/title"), Some(&json!("Moved")), "new title");
    assert_eq!(
        tree.pointer("/1/folder"),
        Some(&json!("Research/Reading")),
        "new path"
    );
    for (from, to) in [(a, b), (b, a)] {
        let shown = other.run(json!({"op":"show","id":from.get("id")}))?;
        assert_eq!(shown.pointer("/note/links/0"), to.get("id"), "lost edge");
    }
    assert_eq!(other.archive()?, p.archive()?, "portable log");
    Ok(())
}

#[scenario(path = "tests/features/notes.feature")]
fn relocation(graph: Graph) -> Result<(), Failure> { Ok(()) }

#[rstest]
fn reversible() -> Result<(), Failure> {
    let p = Project::new()?;
    let source = p.create("Data")?;
    let note = p.create("Note")?;
    let insert = json!({"kind":"insert","source":source.get("id"),"view":"full","width":320});
    let first = p.edit(&note, insert.clone())?;
    let second = p.edit(&first, insert)?;
    let placement = first.pointer("/note/embeds/0/id");
    let moved = p.edit(
        &second,
        json!({"kind":"move","placement":placement,"index":1}),
    )?;
    assert_eq!(
        moved.pointer("/note/embeds/1/id"),
        placement,
        "instance order"
    );
    let changed = p.edit(
        &moved,
        json!({"kind":"view","placement":placement,"view":"summary"}),
    )?;
    assert_eq!(
        changed.pointer("/note/embeds/1/view"),
        Some(&json!("summary")),
        "intent"
    );
    let mut current = p.edit(&changed, json!({"kind":"remove","placement":placement}))?;
    assert_eq!(current.pointer("/note/embeds/1"), None, "removal");
    for prior in [&changed, &moved, &second, &first, &note] {
        current = p.edit(&current, json!({"kind":"undo"}))?;
        assert_eq!(
            current.get("note"),
            prior.get("note"),
            "undo must preserve placement keys"
        );
    }
    p.reject("", edit(&current, json!({"kind":"undo"})), "earlier")?;
    Ok(())
}

#[rstest]
fn unavailable() -> Result<(), Failure> {
    let p = Project::new()?;
    let data = p.create("Data")?;
    let mut note = p.create("Page")?;
    for (source, pin) in [
        (data.get("id").cloned(), None),
        (data.get("id").cloned(), data.get("revision")),
        (Some(json!("ab".repeat(16))), None),
        (Some(json!("0a".repeat(16))), None),
    ] {
        note = p.edit(
            &note,
            json!({"kind":"insert","source":source,"pin":pin,"width":300,"view":"full"}),
        )?;
    }
    let before = p.archive()?;
    let offline = p.run(json!({"op":"show","id":note.get("id"),"disabled":["cabochon.note"]}))?;
    assert_eq!(
        offline.pointer("/views/0/state"),
        Some(&json!("unavailable")),
        "disabled"
    );
    assert_eq!(offline.get("note"), note.get("note"), "flattened");
    assert_eq!(p.archive()?, before, "inspection mutated data");
    p.edit(&data, json!({"kind":"text","text":"updated"}))?;
    let active = p.run(json!({"op":"show","id":note.get("id")}))?;
    assert_eq!(
        active.pointer("/views/0/value"),
        Some(&json!("updated")),
        "follow head"
    );
    assert_eq!(
        active.pointer("/views/1/value"),
        Some(&json!("initial")),
        "pin"
    );
    for (index, state) in ["available", "stale", "unavailable", "opaque"]
        .iter()
        .enumerate()
    {
        assert_eq!(
            active.pointer(&format!("/views/{index}/state")),
            Some(&json!(state)),
            "state {index}"
        );
    }
    Ok(())
}

#[rstest]
fn refusal() -> Result<(), Failure> {
    let p = Project::new()?;
    let a = p.create("A")?;
    let b = p.create("B")?;
    p.reject(
        "read-only",
        edit(&a, json!({"kind":"text","text":"secret"})),
        "permission",
    )?;
    p.reject(
        "",
        edit(&a, json!({"kind":"locate","folder":"","title":"B"})),
        "location",
    )?;
    p.reject(
        "",
        edit(
            &a,
            json!({"kind":"insert","view":"x","width":0,"source":b.get("id")}),
        ),
        "limits",
    )?;
    p.reject(
        "",
        edit(&a, json!({"kind":"move","placement":b.get("id"),"index":2})),
        "limits",
    )?;
    p.reject("", json!({"op":"show","id":"bad"}), "invalid")?;
    let linked = p.edit(&a, json!({"kind":"link","target":b.get("id")}))?;
    let repeated = p.edit(&linked, json!({"kind":"link","target":b.get("id")}))?;
    assert_eq!(repeated.pointer("/note/links/1"), None, "duplicate link");
    let unlinked = p.edit(&repeated, json!({"kind":"unlink","target":b.get("id")}))?;
    assert_eq!(unlinked.pointer("/note/links"), Some(&json!([])), "unlink");
    p.reject("", edit(&repeated, json!({"kind":"undo"})), "reload")?;
    Ok(())
}

#[rstest]
fn invalid_input() -> Result<(), Failure> {
    let p = Project::new()?;
    p.reject("unknown", json!({}), "invalid")?;
    p.reject(
        "",
        json!({"op":"create","folder":"","title":"Big","text":"x".repeat(65537)}),
        "limits",
    )?;
    p.reject(
        "",
        json!({"op":"create","folder":"","title":"Title","text":"x".repeat(131_072)}),
        "limits",
    )?;
    let rejected = std::process::Command::new(env!("CARGO_BIN_EXE_cabochon-workspace"))
        .arg(p.0.path())
        .args(["export", "extra"])
        .output()?;
    assert_eq!(
        rejected.status.success(),
        false,
        "unexpected extra argument"
    );
    Ok(())
}

#[rstest]
fn foreign_project() -> Result<(), Failure> {
    use support::imported::replace;
    let p = Project::new()?;
    let source = p.create("Data")?;
    let page = p.create("Notes")?;
    let identity = |v: &Value| {
        v.get("id")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or("id")
    };
    let id = identity(&source)?;
    let note_id = identity(&page)?;
    let page_with_embed = p.edit(
        &page,
        json!({"kind":"insert","source":id,"view":"full","width":80,"pin":page.get("revision")}),
    )?;
    assert_eq!(
        page_with_embed.pointer("/views/0/state"),
        Some(&json!("unavailable")),
        "foreign pin"
    );
    let mut body = page_with_embed.get("note").ok_or("body")?.clone();
    *body.pointer_mut("/embeds/0/pin").ok_or("pin")? = json!("bad");
    replace(&p, &note_id, &body)?;
    let inspect = json!({"op":"show","id":note_id});
    assert_eq!(
        p.run(inspect.clone())?.pointer("/views/0/state"),
        Some(&json!("malformed")),
        "bad pin"
    );
    *body.pointer_mut("/embeds/0/pin").ok_or("pin")? = Value::Null;
    replace(&p, &note_id, &body)?;
    replace(&p, &id, &json!({}))?;
    assert_eq!(
        p.run(inspect)?.pointer("/views/0/state"),
        Some(&json!("malformed")),
        "broken source"
    );
    let mut original = source.get("note").ok_or("source")?.clone();
    *original.pointer_mut("/location/id").ok_or("key")? = json!(note_id);
    let bad = replace(&p, &id, &original)?;
    let undo = |head: &str| json!({"op":"edit","id":id,"expected":head,"change":{"kind":"undo"}});
    p.reject("", undo(&bad), "invalid")?;
    *original.pointer_mut("/location/id").ok_or("key")? = json!(id);
    *original.pointer_mut("/previous").ok_or("previous")? = json!(bad);
    let indirect = replace(&p, &id, &original)?;
    p.reject("", undo(&indirect), "invalid")?;
    *original.pointer_mut("/previous").ok_or("previous")? = json!(page.get("revision"));
    let cross = replace(&p, &id, &original)?;
    p.reject("", undo(&cross), "earlier")?;
    p.reject("", json!({"op":"show","id":"0a".repeat(16)}), "invalid")?;
    let location = page.pointer("/note/location").ok_or("location")?;
    replace(&p, &"0a".repeat(16), &json!({"entries":vec![location;257]}))?;
    p.reject(
        "",
        json!({"op":"create","text":"","folder":"","title":"Next"}),
        "limits",
    )?;
    Ok(())
}

#[rstest]
fn summary() -> Result<(), Failure> {
    let p = Project::new()?;
    let note = p.create("Note")?;
    let source =
        p.run(json!({"op":"create","folder":"","title":"Source","text":"é".repeat(120)}))?;
    let short = p.edit(
        &note,
        json!({"kind":"insert","source":source.get("id"),"view":"summary","width":256}),
    )?;
    assert_eq!(
        short.pointer("/views/0/value"),
        Some(&json!("é".repeat(80))),
        "split Unicode"
    );
    let unknown = p.edit(
        &short,
        json!({"kind":"view","placement":short.pointer("/note/embeds/0/id"),"view":"unknown"}),
    )?;
    assert_eq!(
        unknown.pointer("/views/0/state"),
        Some(&json!("unavailable")),
        "invented view"
    );
    Ok(())
}

#[path = "notes/editors.rs"]
mod editors;

#[path = "notes/pages.rs"]
mod pages;

#[path = "notes/evaluation.rs"]
mod evaluation;

#[path = "notes/formula.rs"]
mod formula;
