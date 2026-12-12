//! Portable history through the public project boundary.
use std::collections::HashSet;

use cabochon_enfilade::{HistoryError, ObjectId, Payload, ProviderId, Revision, Token};
use cabochon_store::{Batch, Edit, Metadata, Project, Receipt, StoreError, fresh};
use pretty_assertions::assert_eq;
use proptest::prelude::*;
use rstest::{fixture, rstest};
type Failure = Box<dyn std::error::Error>;

/// Build an object whose payload the test host cannot interpret.
fn create(
    object: ObjectId,
    revision: Revision,
    links: Vec<ObjectId>,
    bytes: Vec<u8>,
) -> Result<Edit, Failure> {
    let payload = Payload {
        provider: ProviderId::try_new("future.chart")?,
        bytes: bytes.into(),
    };
    Ok(Edit::create(
        object,
        revision,
        payload,
        Metadata::new(1, b"plot", links)?,
    ))
}

#[fixture]
fn archive() -> Result<(Project, ObjectId, Revision), Failure> {
    let mut project = Project::default();
    let object = fresh()?;
    let token = fresh()?;
    let batch = Batch::new(vec![create(object, token, vec![object], vec![0, 255])?]);
    project.publish(&batch)?;
    Ok((project, object, token))
}

#[rstest]
fn editing_restores_the_complete_envelope(
    archive: Result<(Project, ObjectId, Revision), Failure>,
) -> Result<(), Failure> {
    let (mut project, id, first) = archive?;
    let (second, third, fourth) = (fresh()?, fresh()?, fresh()?);
    let next = Metadata::new(2, b"render", vec![])?;
    let batch = Batch::new(vec![Edit::replace(
        id,
        first,
        second,
        (next, b"new".as_slice().into()),
    )])
    .requiring(id, first);
    project.publish(&batch)?;
    let before = project.export().to_owned();
    project.publish(&batch)?;
    assert_eq!(project.export(), before, "retry appended a duplicate");
    let downgrade = Edit::replace(
        id,
        second,
        fresh()?,
        (Metadata::new(1, b"old", vec![])?, vec![5].into()),
    );
    assert_eq!(
        matches!(
            project.publish(&Batch::new(vec![downgrade])),
            Err(StoreError::Metadata)
        ),
        true,
        "schema downgrade"
    );
    let deletion = Batch::new(vec![Edit::delete(id, second, third)]);
    let stale = deletion.clone().requiring(id, first);
    assert_eq!(
        matches!(
            project.publish(&stale),
            Err(StoreError::History(HistoryError::Conflict))
        ),
        true,
        "stale read"
    );
    assert_eq!(project.export(), before, "rejection modified the log");
    project.publish(&deletion)?;
    project.publish(&Batch::new(vec![Edit::restore(id, third, fourth, first)]))?;
    let reopened = Project::import(project.export())?;
    assert_eq!(reopened.head(id), Some(fourth), "restored identity");
    assert_eq!(
        reopened.metadata(fourth),
        project.metadata(first),
        "restored links"
    );
    assert_eq!(
        reopened.record(fourth).ok_or("revision")?.parent,
        Some(third),
        "history gap"
    );
    assert_eq!(
        reopened.record(third).ok_or("tombstone")?.payload.as_ref(),
        None,
        "revived tombstone"
    );
    assert_eq!(
        Receipt::from_bytes(batch.receipt().bytes()),
        batch.receipt(),
        "receipt identity"
    );
    Ok(())
}

#[rstest]
#[case("version", "future")]
#[case("future.chart", "invalid/type")]
#[case("AP8=", "AG8=")]
#[case("AP8=", "!@.$")]
#[case("schema", "unsupported")]
#[case("\"version\":1", "\"version\":2")]
#[case("}\n", "}[]\n")]
#[case("}\n", "}")]
fn reject_invalid_records(
    archive: Result<(Project, ObjectId, Revision), Failure>,
    #[case] from: &str,
    #[case] to: &str,
) -> Result<(), Failure> {
    let (project, ..) = archive?;
    let source = std::str::from_utf8(project.export())?;
    let damaged = source.replacen(from, to, 1);
    assert_eq!(source == damaged, false, "invalid probe: {from}");
    assert_eq!(
        Project::import(damaged.as_bytes()).is_err(),
        true,
        "accepted {from} corruption"
    );
    Ok(())
}

/// Generate cyclic graphs with shared targets and a missing external reference.
fn cycle(edges: &[Vec<u8>], blob: &[u8]) -> Result<(), Failure> {
    let ids = (1..=9)
        .map(|i| ObjectId::from_bytes([i; 16]))
        .collect::<Result<Vec<_>, _>>()?;
    let mut edits = vec![];
    let mut reach = HashSet::new();
    for (i, row) in edges.iter().enumerate() {
        let id = *ids.get(i).ok_or("object")?;
        let next = *ids.get(i + 1).ok_or("next")?;
        let mut links = vec![next, *ids.first().ok_or("root")?];
        links.extend(row.iter().filter_map(|j| ids.get(usize::from(*j)).copied()));
        reach.extend(links.iter().copied());
        let token = Revision::from_bytes(id.to_bytes())?;
        edits.push(create(id, token, links, blob.to_vec())?);
    }
    let mut project = Project::default();
    project.publish(&Batch::new(edits))?;
    let expected = project.export().to_owned();
    let root = *ids.first().ok_or("empty graph")?;
    for _ in 0..3 {
        project = Project::import(project.export())?;
        assert_eq!(project.export(), expected, "project bytes");
        assert_eq!(project.reachable(root), reach, "reference closure");
        let token = project.head(root).ok_or("head")?;
        let payload = project
            .record(token)
            .and_then(|r| r.payload.as_ref())
            .ok_or("payload")?;
        assert_eq!(payload.bytes.as_ref(), blob, "unknown provider payload");
    }
    Ok(())
}

proptest! {
    #[test]
    fn portable_graph(edges in prop::collection::vec(prop::collection::vec(0u8..9,0..10),1..9),blob in prop::collection::vec(any::<u8>(),0..512)){
        cycle(&edges,&blob).map_err(|e|TestCaseError::fail(e.to_string()))?;
    }
}

#[rstest]
#[case("missing")]
#[case("duplicate")]
#[case("unused")]
#[case("location")]
#[case("nil")]
#[case("token")]
fn reject_malformed_links(
    archive: Result<(Project, ObjectId, Revision), Failure>,
    #[case] damage: &str,
) -> Result<(), Failure> {
    let (project, ..) = archive?;
    let (header, body) = std::str::from_utf8(project.export())?
        .split_once('\n')
        .ok_or("header")?;
    let mut value: serde_json::Value = serde_json::from_str(body)?;
    let blobs = value
        .get_mut("payloads")
        .and_then(serde_json::Value::as_array_mut)
        .ok_or("payloads")?;
    let nil = serde_json::json!("00000000-0000-0000-0000-000000000000");
    match damage {
        "missing" => blobs.clear(),
        "duplicate" => blobs.push(blobs.first().ok_or("blob")?.clone()),
        "unused" => blobs.push(serde_json::json!([nil, ""])),
        "location" => {
            *value
                .pointer_mut("/envelopes/0/operation/create/1/location")
                .ok_or("location")? = nil;
        }
        "nil" => *value.pointer_mut("/envelopes/0/object").ok_or("object")? = nil,
        "token" => {
            *value
                .pointer_mut("/envelopes/0/revision")
                .ok_or("revision")? = nil;
        }
        _ => return Err("test case".into()),
    }
    let changed = format!("{header}\n{value}\n");
    assert_eq!(
        matches!(
            Project::import(changed.as_bytes()),
            Err(StoreError::Metadata)
        ),
        true,
        "accepted {damage}"
    );
    Ok(())
}

#[rstest]
fn reject_replay_in_archive(
    archive: Result<(Project, ObjectId, Revision), Failure>,
) -> Result<(), Failure> {
    let (project, ..) = archive?;
    let (header, body) = std::str::from_utf8(project.export())?
        .split_once('\n')
        .ok_or("header")?;
    let doubled = format!("{header}\n{body}{body}");
    assert_eq!(
        matches!(
            Project::import(doubled.as_bytes()),
            Err(StoreError::Collision)
        ),
        true,
        "duplicated transaction"
    );
    Ok(())
}
