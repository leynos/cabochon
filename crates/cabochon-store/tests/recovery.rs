//! Interrupt the real coordinator before and after its durable decision.
use std::{
    cell::Cell,
    process::{Command, exit},
};

use cabochon_enfilade::{ObjectId, Payload, ProviderId, Revision, Token};
use cabochon_store::{Batch, Decision, Edit, LocalStore, Metadata, Project, Receipt, StoreError};
use cap_std::{ambient_authority, fs_utf8::Dir};
use pretty_assertions::assert_eq;
use rstest::{fixture, rstest};

type Failure = Box<dyn std::error::Error>;

/// Distinct participants with deterministic identities, revisions and links.
fn change(i: u8, initial: bool) -> Result<Edit, Failure> {
    let id = ObjectId::from_bytes([i; 16])?;
    let meta = Metadata::new(1, b"update", vec![ObjectId::from_bytes([3 - i; 16])?])?;
    let first = Revision::from_bytes([i + 10; 16])?;
    if initial {
        let payload = Payload {
            provider: ProviderId::try_new(format!("participant.{i}"))?,
            bytes: vec![0].into(),
        };
        Ok(Edit::create(id, first, payload, meta))
    } else {
        Ok(Edit::replace(
            id,
            first,
            Revision::from_bytes([i + 20; 16])?,
            (meta, vec![1].into()),
        ))
    }
}

#[fixture]
fn batch() -> Result<Batch, Failure> {
    // Both objects must exist before attempting a shared update.
    Ok(Batch::new(vec![change(1, true)?, change(2, true)?]))
}

/// An abrupt exit deliberately bypasses Rust destructors and shutdown hooks.
/// Only the parent test runs this child inside a private project directory.
#[test]
#[ignore = "subprocess driven by interrupted_update"]
fn writer_process() -> Result<(), Failure> {
    let root = Dir::open_ambient_dir(".", ambient_authority())?;
    let mode = root.read_to_string("interrupt-at")?;
    let mut store = LocalStore::open(".")?;
    let update = Batch::new(vec![change(1, false)?, change(2, false)?]);
    root.write("receipt", update.receipt().bytes())?;
    let outcome = store.commit(&update, || {
        if mode == "prepared" {
            exit(73);
        }
        true
    })?;
    assert_eq!(outcome, Decision::Committed, "missing decision");
    exit(74)
}

#[rstest]
#[case("prepared", 73, (Decision::Aborted, 0))]
#[case("published", 74, (Decision::Committed, 1))]
fn interrupted_update(
    batch: Result<Batch, Failure>,
    #[case] mode: &str,
    #[case] status: i32,
    #[case] expected: (Decision, u8),
) -> Result<(), Failure> {
    let (outcome, value) = expected;
    let directory = tempfile::tempdir()?;
    let path = directory.path().to_str().ok_or("tempdir")?;
    let root = Dir::open_ambient_dir(path, ambient_authority())?;
    let mut store = LocalStore::open(path)?;
    store.commit(&batch?, || true)?;
    drop(store);
    root.write("interrupt-at", mode)?;
    let child = Command::new("timeout")
        .arg("30")
        .arg(std::env::current_exe()?)
        .args(["--ignored", "--exact", "writer_process"])
        .current_dir(path)
        .output()?;
    assert_eq!(
        child.status.code(),
        Some(status),
        "child missed interruption {mode}: {child:?}"
    );
    let receipt = Receipt::from_bytes(
        root.read("receipt")?
            .try_into()
            .map_err(|_| "receipt size")?,
    );
    for _ in 0..2 {
        let recovered = LocalStore::open(path)?;
        assert_eq!(recovered.decision(receipt)?, Some(outcome), "wrong outcome");
        let view = recovered.snapshot()?;
        for i in [1, 2] {
            let id = ObjectId::from_bytes([i; 16])?;
            let record = view
                .head(id)
                .and_then(|r| view.record(r))
                .ok_or("missing object")?;
            assert_eq!(
                record
                    .payload
                    .as_ref()
                    .ok_or("unexpected tombstone")?
                    .bytes
                    .as_ref(),
                [value],
                "split publication"
            );
        }
    }
    Ok(())
}

#[rstest]
#[case(true, Decision::Committed)]
#[case(false, Decision::Aborted)]
fn grant_checked_once(
    batch: Result<Batch, Failure>,
    #[case] granted: bool,
    #[case] expected: Decision,
) -> Result<(), Failure> {
    let directory = tempfile::tempdir()?;
    let path = directory.path().to_str().ok_or("tempdir")?;
    let mut store = LocalStore::open(path)?;
    let request = batch?;
    let id = ObjectId::from_bytes([1; 16])?;
    let prior = store.snapshot()?;
    assert_eq!(
        store.decision(request.receipt())?,
        None,
        "invented decision"
    );
    assert_eq!(
        LocalStore::open(path).is_err(),
        true,
        "concurrent coordinator"
    );
    assert_eq!(
        store.commit(&request, || granted)?,
        expected,
        "first decision"
    );
    drop(store);
    let mut restarted = LocalStore::open(path)?;
    let called = Cell::new(false);
    let repeated = restarted.commit(&request, || {
        called.set(true);
        !granted
    })?;
    assert_eq!(repeated, expected, "retry changed decision");
    assert_eq!(called.get(), false, "replayed operation");
    assert_eq!(prior.head(id), None, "snapshot changed");
    assert_eq!(
        restarted.snapshot()?.head(id).is_some(),
        granted,
        "publication violated grant"
    );
    Ok(())
}

#[rstest]
#[case(true)]
#[case(false)]
fn conflicting_receipt(
    batch: Result<Batch, Failure>,
    #[case] granted: bool,
) -> Result<(), Failure> {
    let directory = tempfile::tempdir()?;
    let mut store = LocalStore::open(directory.path().to_str().ok_or("tempdir")?)?;
    let request = batch?;
    store.commit(&request, || granted)?;
    let changed = request.requiring(
        ObjectId::from_bytes([1; 16])?,
        Revision::from_bytes([11; 16])?,
    );
    assert_eq!(
        matches!(store.commit(&changed, || true), Err(StoreError::Collision)),
        true,
        "receipt reused for a different request"
    );
    Ok(())
}

#[rstest]
fn transfer(batch: Result<Batch, Failure>) -> Result<(), Failure> {
    let directory = tempfile::tempdir()?;
    let path = directory.path().to_str().ok_or("tempdir")?;
    let mut store = LocalStore::open(path)?;
    let mut source = Project::default();
    let request = batch?;
    source.publish(&request)?;
    let bytes = source.export();
    assert_eq!(
        matches!(store.install(bytes, || false), Err(StoreError::Denied)),
        true,
        "missing grant ignored"
    );
    assert_eq!(
        store.decision(request.receipt())?,
        None,
        "denied import published"
    );
    for _ in 0..2 {
        store.install(bytes, || true)?;
    }
    let update = Batch::new(vec![change(1, false)?, change(2, false)?]);
    store.commit(&update, || false)?;
    source.publish(&update)?;
    assert_eq!(
        matches!(
            store.install(source.export(), || true),
            Err(StoreError::Collision)
        ),
        true,
        "import revived abort"
    );
    assert_eq!(
        matches!(
            store.install(Project::default().export(), || true),
            Err(StoreError::Diverged)
        ),
        true,
        "rewound project"
    );
    let original = store.snapshot()?;
    drop(store);
    let reopened = LocalStore::open(path)?;
    assert_eq!(
        reopened.snapshot()?.export(),
        original.export(),
        "import lost on reopen"
    );
    assert_eq!(
        reopened.decision(request.receipt())?,
        Some(Decision::Committed),
        "import lost decision"
    );
    Ok(())
}

#[rstest]
fn interrupted_check(batch: Result<Batch, Failure>) -> Result<(), Failure> {
    let directory = tempfile::tempdir()?;
    let path = directory.path().to_str().ok_or("tempdir")?;
    let mut store = LocalStore::open(path)?;
    let request = batch?;
    let interrupted = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        store.commit(&request, || {
            std::panic::resume_unwind(Box::new("interrupted"))
        })
    }));
    assert_eq!(interrupted.is_err(), true, "check missed");
    assert_eq!(
        matches!(store.snapshot(), Err(StoreError::Reopen)),
        true,
        "read before recovery"
    );
    drop(store);
    assert_eq!(
        LocalStore::open(path)?.decision(request.receipt())?,
        Some(Decision::Aborted),
        "prepared write escaped"
    );
    Ok(())
}
