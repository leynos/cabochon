//! Preserve a newer producer's fields without interpreting provider data.
use std::cell::OnceCell;

use cabochon_enfilade::{ObjectId, Payload, ProviderId, Revision, Token};
use cabochon_store::{Batch, Edit, Metadata, Project};
use pretty_assertions::assert_eq;
use rstest::fixture;
use rstest_bdd_macros::{given, scenario, then, when};

type Failure = Box<dyn std::error::Error>;

#[fixture]
fn archive() -> OnceCell<String> {
    // Filled by the simulated producer.
    OnceCell::new()
}

#[fixture]
fn reopened() -> OnceCell<Project> {
    // The reader has no chart provider.
    OnceCell::new()
}

#[given("a project made by a newer chart provider")]
fn create(archive: &OnceCell<String>) -> Result<(), Failure> {
    let id = ObjectId::from_bytes([1; 16])?;
    let revision = Revision::from_bytes([2; 16])?;
    let metadata = Metadata::new(27, b"chart", vec![id])?;
    let payload = Payload {
        provider: ProviderId::try_new("future.chart")?,
        bytes: vec![255, 0, 1].into(),
    };
    let mut project = Project::default();
    project.publish(&Batch::new(vec![Edit::create(
        id, revision, payload, metadata,
    )]))?;
    let future = std::str::from_utf8(project.export())?
        .replace(
            "\"object\":",
            "\"style\":{\"tint\":123456789012345678901234567890},\"object\":",
        )
        .replace("\"schema\":", "\"features\":[null,true],\"schema\":");
    assert_eq!(
        future.contains("tint") && future.contains("features"),
        true,
        "missing fixture extensions"
    );
    archive.set(future).map_err(|_| "already created".into())
}

#[when("the project is opened and saved without that provider")]
fn open(archive: &OnceCell<String>, reopened: &OnceCell<Project>) -> Result<(), Failure> {
    let project = Project::import(archive.get().ok_or("missing input")?.as_bytes())?;
    reopened.set(project).map_err(|_| "already reopened".into())
}

#[then("the unknown fields and original payload survive exactly")]
fn verify(archive: &OnceCell<String>, reopened: &OnceCell<Project>) -> Result<(), Failure> {
    let project = reopened.get().ok_or("missing project")?;
    let revision = Revision::from_bytes([2; 16])?;
    let data = project
        .record(revision)
        .and_then(|p| p.payload.as_ref())
        .ok_or("lost data")?;
    assert_eq!(data.bytes.as_ref(), [255, 0, 1], "changed provider content");
    assert_eq!(
        project.export(),
        archive.get().ok_or("source")?.as_bytes(),
        "lost extension"
    );
    Ok(())
}

#[scenario(path = "tests/features/opaque.feature")]
fn round_trip(archive: OnceCell<String>, reopened: OnceCell<Project>) {}
