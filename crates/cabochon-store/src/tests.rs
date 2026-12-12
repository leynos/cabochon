//! Exercise adapter budgets independently of filesystem and history policy.
use cabochon_enfilade::{ObjectId, Revision};
use pretty_assertions::assert_eq;
use rstest::rstest;

use super::{Batch, Edit, Metadata, StoreError, fresh, wire};

type Failure = Box<dyn std::error::Error>;

#[rstest]
#[case(0, false)]
#[case(1, true)]
#[case(64, true)]
#[case(65, false)]
fn participants(#[case] count: usize, #[case] fits: bool) -> Result<(), Failure> {
    let edit = Edit::delete(fresh()?, fresh()?, fresh()?);
    assert_eq!(
        Batch::new(vec![edit; count]).validate().is_ok(),
        fits,
        "participant limit"
    );
    Ok(())
}

#[rstest]
#[case(1024, true)]
#[case(1025, false)]
fn fanout(#[case] count: usize, #[case] fits: bool) -> Result<(), Failure> {
    let id: ObjectId = fresh()?;
    let revision: Revision = fresh()?;
    let meta = Metadata::new(1, b"contract", vec![id; count]);
    assert_eq!(meta.is_ok(), fits, "link limit");
    let mut batch = Batch::new(vec![Edit::delete(id, revision, fresh()?)]);
    batch.reads = vec![(id, revision); count];
    assert_eq!(batch.validate().is_ok(), fits, "read set limit");
    Ok(())
}

#[rstest]
#[case(4_194_304, true)]
#[case(4_194_305, false)]
fn combined_payloads(#[case] count: usize, #[case] fits: bool) -> Result<(), Failure> {
    let edit = Edit::replace(
        fresh()?,
        fresh()?,
        fresh()?,
        (Metadata::new(1, b"x", vec![])?, vec![0; count].into()),
    );
    assert_eq!(
        Batch::new(vec![edit; 2]).validate().is_ok(),
        fits,
        "aggregate byte budget"
    );
    Ok(())
}

#[rstest]
fn diagnostic() -> Result<(), Failure> {
    let result = wire::decode(br#"{"version":"sensitive"}"#, 17);
    let Some(e @ StoreError::Invalid { record: 17, .. }) = result.err() else {
        return Err("record position missing".into());
    };
    insta::assert_snapshot!(e.to_string(), @"invalid project record 17 at version");
    Ok(())
}

#[rstest]
fn size_limits() -> Result<(), Failure> {
    let mut bytes = vec![b' '; super::LIMIT + 1];
    assert_eq!(
        matches!(super::Project::import(&bytes), Err(StoreError::Capacity)),
        true,
        "overlong log"
    );
    bytes.truncate(super::LIMIT);
    let mut project = super::Project {
        bytes,
        ..super::Project::default()
    };
    let edit = Edit::delete(fresh()?, fresh()?, fresh()?);
    assert_eq!(
        matches!(
            project.publish(&Batch::new(vec![edit])),
            Err(StoreError::Capacity)
        ),
        true,
        "append exceeded limit"
    );
    Ok(())
}

#[rstest]
fn invalid_edit() -> Result<(), Failure> {
    let mut edit = Edit::replace(
        fresh()?,
        fresh()?,
        fresh()?,
        (Metadata::new(1, b"a", vec![])?, vec![0].into()),
    );
    edit.meta.as_mut().ok_or("metadata")?.links = vec![fresh()?; 1025].into();
    assert_eq!(
        matches!(
            Batch::new(vec![edit.clone()]).validate(),
            Err(StoreError::Capacity)
        ),
        true,
        "unbounded links"
    );
    edit.meta = None;
    assert_eq!(
        matches!(
            wire::encode(&Batch::new(vec![edit])),
            Err(StoreError::Metadata)
        ),
        true,
        "missing descriptor"
    );
    Ok(())
}

#[rstest]
fn invalid_source() -> Result<(), Failure> {
    let edit = Edit::restore(fresh()?, fresh()?, fresh()?, fresh()?);
    let result = super::Project::default().publish(&Batch::new(vec![edit]));
    assert_eq!(
        matches!(
            result,
            Err(StoreError::History(
                cabochon_enfilade::HistoryError::InvalidSource
            ))
        ),
        true,
        "absent source"
    );
    Ok(())
}
