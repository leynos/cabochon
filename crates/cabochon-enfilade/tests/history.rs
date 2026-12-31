//! Exercise complete publication batches through Enfilade's public API.

use cabochon_enfilade::{
    Change,
    History,
    HistoryError,
    Mutation,
    ObjectId,
    Payload,
    ProviderId,
    Revision,
    Token,
};
use rstest::{fixture, rstest};

/// Use non-zero tokens independent of host randomness.
#[fixture]
fn creation() -> Result<Change, Box<dyn std::error::Error>> {
    Ok(Change {
        object: ObjectId::from_bytes([1; 16])?,
        revision: Revision::from_bytes([2; 16])?,
        mutation: Mutation::Create(Payload {
            provider: ProviderId::try_new("example.currency")?,
            bytes: vec![0, 255, 3].into(),
        }),
    })
}

#[rstest]
#[case::shared_revision(true, HistoryError::RevisionCollision)]
#[case::shared_object(false, HistoryError::DuplicateChange)]
fn conflicting_creations_leave_no_heads_or_records(
    creation: Result<Change, Box<dyn std::error::Error>>,
    #[case] share_revision: bool,
    #[case] expected: HistoryError,
) {
    let first = creation.expect("fixture");
    let mut history = History::default();
    let mut second = first.clone();
    if share_revision {
        second.object = ObjectId::from_bytes([3; 16]).expect("new identity");
    } else {
        second.revision = Revision::from_bytes([3; 16]).expect("distinct revision");
    }
    assert_eq!(
        history.publish(vec![first.clone(), second.clone()]),
        Err(expected),
        "the error must identify the conflicting key"
    );
    for change in [first, second] {
        assert_eq!(
            history.head(change.object),
            None,
            "published a partial head"
        );
        assert_eq!(
            history.record(change.revision),
            None,
            "retained a partial record"
        );
    }
}

#[rstest]
#[case("")]
#[case("provider/key")]
#[case("document title")]
#[case("test🙂")]
fn reject_unbounded_or_ambiguous_names(#[case] name: &str) {
    assert!(
        ProviderId::try_new(name).is_err(),
        "invalid provider name accepted"
    );
    assert!(
        ProviderId::try_new("a".repeat(97)).is_err(),
        "long label accepted"
    );
    assert!(
        ProviderId::try_new("a".repeat(96)).is_ok(),
        "maximum label rejected"
    );
}

/// Apply a single transition with a deterministic fresh token.
fn apply(
    history: &mut History,
    object: ObjectId,
    revision: Revision,
    mutation: Mutation,
) -> Result<(), HistoryError> {
    history.publish(vec![Change {
        object,
        revision,
        mutation,
    }])
}

/// Build a tombstone while retaining the original payload as a restore source.
fn retired_history() -> Result<(History, Change, Revision), Box<dyn std::error::Error>> {
    let first = creation()?;
    let tombstone = Revision::from_bytes([3; 16])?;
    let mut history = History::default();
    history.publish(vec![first.clone()])?;
    apply(
        &mut history,
        first.object,
        tombstone,
        Mutation::Delete {
            expected: first.revision,
        },
    )?;
    Ok((history, first, tombstone))
}

#[rstest]
fn retired_identity_cannot_be_reassigned() {
    let (mut history, first, tombstone) = retired_history().expect("retired fixture");
    let object = first.object;
    let next = Revision::from_bytes([4; 16]).expect("next token");
    let operations = [
        (first.mutation, HistoryError::IdentityCollision),
        (
            Mutation::Delete {
                expected: tombstone,
            },
            HistoryError::Retired,
        ),
        (
            Mutation::Replace {
                expected: tombstone,
                bytes: vec![1].into(),
            },
            HistoryError::Retired,
        ),
        (
            Mutation::Restore {
                expected: tombstone,
                source: tombstone,
            },
            HistoryError::InvalidSource,
        ),
    ];
    for (operation, error) in operations {
        assert_eq!(
            apply(&mut history, object, next, operation),
            Err(error),
            "retired operation accepted"
        );
        assert_eq!(
            history.head(object),
            Some(tombstone),
            "rejection changed head"
        );
        assert!(history.record(next).is_none(), "rejection left a record");
    }
}

#[rstest]
fn restoring_a_retired_identity_extends_its_history() {
    let (mut history, first, tombstone) = retired_history().expect("retired fixture");
    let retired = history.record(tombstone).expect("tombstone");
    assert_eq!(retired.parent, Some(first.revision), "deleted ancestry");
    assert!(retired.payload.is_none(), "deleted content still live");
    let next = Revision::from_bytes([4; 16]).expect("next token");
    apply(
        &mut history,
        first.object,
        next,
        Mutation::Restore {
            expected: tombstone,
            source: first.revision,
        },
    )
    .expect("restore");
    let restored = history.record(next).expect("new head");
    assert_eq!(
        restored.parent,
        Some(tombstone),
        "restore must advance history"
    );
    pretty_assertions::assert_eq!(
        &restored.payload,
        &history.record(first.revision).expect("original").payload,
        "lost bytes"
    );
    assert!(
        !format!("{restored:?}").contains("255"),
        "payload appeared in diagnostics"
    );
}

#[rstest]
fn foreign_revision_is_not_an_ancestor(creation: Result<Change, Box<dyn std::error::Error>>) {
    let first = creation.expect("fixture");
    let object = first.object;
    let expected = first.revision;
    let mut other = first.clone();
    let source = Revision::from_bytes([4; 16]).expect("foreign token");
    other.object = ObjectId::from_bytes([3; 16]).expect("second identity");
    other.revision = source;
    let mut history = History::default();
    history.publish(vec![first, other]).expect("create both");
    let next = Revision::from_bytes([5; 16]).expect("next token");
    assert_eq!(
        apply(
            &mut history,
            object,
            next,
            Mutation::Restore { expected, source }
        ),
        Err(HistoryError::InvalidSource),
        "copied from another object"
    );
    assert_eq!(
        apply(&mut history, object, source, Mutation::Delete { expected }),
        Err(HistoryError::RevisionCollision),
        "overwrote another history"
    );
}

#[rstest]
#[case::delete(false)]
#[case::restore(true)]
fn stale_delete_and_restore_leave_the_head_unchanged(
    creation: Result<Change, Box<dyn std::error::Error>>,
    #[case] restore: bool,
) {
    let first = creation.expect("fixture");
    let mut history = History::default();
    history.publish(vec![first.clone()]).expect("create");
    let current = Revision::from_bytes([3; 16]).expect("fresh revision");
    apply(
        &mut history,
        first.object,
        current,
        Mutation::Replace {
            expected: first.revision,
            bytes: vec![9].into(),
        },
    )
    .expect("replace");
    let before = history.record(current).expect("current record").clone();
    let failed = Revision::from_bytes([4; 16]).expect("new revision");
    let mutation = if restore {
        Mutation::Restore {
            expected: first.revision,
            source: first.revision,
        }
    } else {
        Mutation::Delete {
            expected: first.revision,
        }
    };
    assert_eq!(
        apply(&mut history, first.object, failed, mutation),
        Err(HistoryError::Conflict),
        "stale operation must conflict"
    );
    assert_eq!(
        history.head(first.object),
        Some(current),
        "conflict changed head"
    );
    assert_eq!(
        history.record(current),
        Some(&before),
        "conflict changed current record"
    );
    assert!(
        history.record(failed).is_none(),
        "conflict allocated a revision"
    );
}

#[rstest]
fn replace_preserves_the_registered_provider(creation: Result<Change, Box<dyn std::error::Error>>) {
    let first = creation.expect("fixture");
    let mut history = History::default();
    history.publish(vec![first.clone()]).expect("create");
    let replacement = Revision::from_bytes([3; 16]).expect("fresh revision");
    apply(
        &mut history,
        first.object,
        replacement,
        Mutation::Replace {
            expected: first.revision,
            bytes: vec![42].into(),
        },
    )
    .expect("replace");
    let original = history
        .record(first.revision)
        .expect("original")
        .payload
        .as_ref()
        .expect("live");
    let updated = history
        .record(replacement)
        .expect("replacement")
        .payload
        .as_ref()
        .expect("live");
    assert_eq!(
        updated.provider, original.provider,
        "replacement changed provider"
    );
    assert_eq!(
        updated.bytes.as_ref(),
        [42],
        "replacement ignored new bytes"
    );
    assert_eq!(
        original.bytes.as_ref(),
        [0, 255, 3],
        "replacement mutated original bytes"
    );
}

#[rstest]
fn stage_failure_rolls_back_an_earlier_valid_change(
    creation: Result<Change, Box<dyn std::error::Error>>,
) {
    let first = creation.expect("fixture");
    let mut history = History::default();
    history.publish(vec![first.clone()]).expect("create");
    let new_object = ObjectId::from_bytes([3; 16]).expect("new object");
    let new_revision = Revision::from_bytes([4; 16]).expect("new revision");
    let failed_revision = Revision::from_bytes([5; 16]).expect("failed revision");
    let valid = Change {
        object: new_object,
        revision: new_revision,
        mutation: first.mutation.clone(),
    };
    let invalid = Change {
        object: first.object,
        revision: failed_revision,
        mutation: Mutation::Restore {
            expected: first.revision,
            source: new_revision,
        },
    };
    assert_eq!(
        history.publish(vec![valid, invalid]),
        Err(HistoryError::InvalidSource),
        "invalid second change must abort the batch"
    );
    assert_eq!(
        history.head(new_object),
        None,
        "first change published before validation completed"
    );
    assert!(
        history.record(new_revision).is_none(),
        "first change left a record"
    );
    assert!(
        history.record(failed_revision).is_none(),
        "failed change left a record"
    );
    assert_eq!(
        history.head(first.object),
        Some(first.revision),
        "batch failure changed existing head"
    );
}

proptest::proptest! {
    #[test]
    fn immutable_history_preserves_every_payload(values in proptest::collection::vec(proptest::collection::vec(proptest::prelude::any::<u8>(),0..128),1..50)){
        let first=creation().expect("fixture");
        let object=first.object;
        let mut head=first.revision;
        let mut history=History::default();
        history.publish(vec![first]).expect("create");
        let mut versions=Vec::new();
        for (index,bytes) in values.iter().enumerate(){
            let raw=u8::try_from(index+3).expect("small index");
            let revision=Revision::from_bytes([raw;16]).expect("non-zero");
            let change=Mutation::Replace{expected:head,bytes:bytes.clone().into()};
            apply(&mut history,object,revision,change).expect("fresh replacement");
            versions.push((revision,head));
            head=revision;
        }
        for ((token,previous),bytes) in versions.into_iter().zip(&values){
            let record=history.record(token).expect("retained version");
            proptest::prop_assert_eq!(record.parent,Some(previous),"lost ancestry");
            let payload=record.payload.as_ref().expect("live");
            proptest::prop_assert_eq!(payload.bytes.as_ref(),bytes.as_slice(),"changed provider bytes");
        }
    }
}
