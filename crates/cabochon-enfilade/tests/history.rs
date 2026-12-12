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
fn last_conflict_cannot_publish_first_change(creation: Result<Change, Box<dyn std::error::Error>>) {
    let first = creation.expect("fixture");
    let mut history = History::default();
    let mut second = first.clone();
    second.object = ObjectId::from_bytes([3; 16]).expect("new identity");
    assert_eq!(
        history.publish(vec![first.clone(), second]),
        Err(HistoryError::RevisionCollision),
        "shared token accepted"
    );
    assert_eq!(history.head(first.object), None, "partial publication");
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

#[rstest]
fn identity_and_revision_are_not_interchangeable() {
    let bytes = std::array::from_fn(|i| u8::try_from(i).expect("16 bytes"));
    assert_eq!(
        ObjectId::from_bytes(bytes).map(|id| id.to_bytes()),
        Ok(bytes),
        "object byte order"
    );
    assert_eq!(
        Revision::from_bytes(bytes).map(|id| id.to_bytes()),
        Ok(bytes),
        "revision byte order"
    );
    assert!(
        Revision::from_bytes([0; 16]).is_err(),
        "zero revision accepted"
    );
    assert!(
        ObjectId::from_bytes([0; 16]).is_err(),
        "zero identity accepted"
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

#[rstest]
fn retired_identity_cannot_be_reassigned(creation: Result<Change, Box<dyn std::error::Error>>) {
    let first = creation.expect("fixture");
    let object = first.object;
    let original = first.revision;
    let mut history = History::default();
    history.publish(vec![first.clone()]).expect("create");
    let tombstone = Revision::from_bytes([3; 16]).expect("deletion");
    apply(
        &mut history,
        object,
        tombstone,
        Mutation::Delete { expected: original },
    )
    .expect("delete");
    let retired = history.record(tombstone).expect("tombstone");
    assert_eq!(retired.parent, Some(original), "deleted ancestry");
    assert!(retired.payload.is_none(), "deleted content still live");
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
            "tombstone violation"
        );
        assert_eq!(
            history.head(object),
            Some(tombstone),
            "rejection changed head"
        );
        assert!(history.record(next).is_none(), "rejection left a record");
    }
    apply(
        &mut history,
        object,
        next,
        Mutation::Restore {
            expected: tombstone,
            source: original,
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
        &history.record(original).expect("original").payload,
        "lost bytes"
    );
    let diagnostic = format!("{restored:?}");
    assert!(
        !diagnostic.contains("255"),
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
fn duplicate_targets_are_rejected(creation: Result<Change, Box<dyn std::error::Error>>) {
    let first = creation.expect("fixture");
    let mut history = History::default();
    let mut second = first.clone();
    second.revision = Revision::from_bytes([3; 16]).expect("distinct token");
    assert_eq!(
        history.publish(vec![first.clone(), second]),
        Err(HistoryError::DuplicateChange),
        "duplicate subject"
    );
    assert_eq!(history.head(first.object), None, "partial creation");
}

proptest::proptest! {
    #[test]
    fn immutable_history_preserves_every_payload(values in proptest::collection::vec(proptest::collection::vec(proptest::prelude::any::<u8>(),0..128),1..50)){
        let first=creation::default().expect("fixture");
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
