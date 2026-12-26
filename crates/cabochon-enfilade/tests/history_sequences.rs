//! Check publication sequences against a small independent head-state model.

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
use proptest::prelude::*;

#[derive(Clone, Copy, Debug)]
enum Action {
    Create,
    Replace,
    Delete,
    Restore,
}

proptest! {
    #[test]
    fn transitions_preserve_atomicity_and_ancestry(
        operations in proptest::collection::vec((
            prop_oneof![
                Just(Action::Create), Just(Action::Replace),
                Just(Action::Delete), Just(Action::Restore),
            ],
            any::<bool>(),
        ), 1..60),
    ) {
        let object = ObjectId::from_bytes([1; 16]).expect("object");
        let first_revision = Revision::from_bytes([2; 16]).expect("initial revision");
        let provider = ProviderId::try_new("example.currency").expect("provider");
        let initial_payload = Payload { provider: provider.clone(), bytes: vec![11].into() };
        let mut history = History::default();
        history.publish(vec![Change {
            object, revision: first_revision, mutation: Mutation::Create(initial_payload.clone()),
        }]).expect("initial publication");
        let mut head = first_revision;
        let mut is_live = true;
        let mut retained = vec![(first_revision, history.record(first_revision).expect("initial record").clone())];

        for (index, (action, request_stale)) in operations.into_iter().enumerate() {
            let token = u8::try_from(index + 3).expect("bounded sequence");
            let next = Revision::from_bytes([token; 16]).expect("fresh revision");
            let is_stale = request_stale && head != first_revision;
            let expected = if is_stale { first_revision } else { head };
            let mutation = match action {
                Action::Create => Mutation::Create(initial_payload.clone()),
                Action::Replace => Mutation::Replace { expected, bytes: vec![token].into() },
                Action::Delete => Mutation::Delete { expected },
                Action::Restore => Mutation::Restore { expected, source: first_revision },
            };
            let expected_error = match action {
                Action::Create => Some(HistoryError::IdentityCollision),
                _ if is_stale => Some(HistoryError::Conflict),
                Action::Replace | Action::Delete if !is_live => Some(HistoryError::Retired),
                _ => None,
            };
            let change = Change { object, revision: next, mutation };
            let prior = history.record(head).expect("prior head").clone();
            let result = if expected_error.is_some() {
                let fresh_object = ObjectId::from_bytes([9; 16]).expect("independent object");
                let fresh_revision = Revision::from_bytes([200; 16]).expect("reserved revision");
                let independent = Change {
                    object: fresh_object, revision: fresh_revision,
                    mutation: Mutation::Create(initial_payload.clone()),
                };
                let outcome = history.publish(vec![independent, change]);
                prop_assert_eq!(history.head(fresh_object), None, "failed batch published its first object");
                prop_assert!(history.record(fresh_revision).is_none(), "failed batch left first record");
                outcome
            } else {
                history.publish(vec![change])
            };
            if let Some(error) = expected_error {
                prop_assert_eq!(result, Err(error), "incorrect rejected transition: {:?}", action);
                prop_assert_eq!(history.head(object), Some(head), "failure changed head");
                prop_assert_eq!(history.record(head), Some(&prior), "failure changed current record");
                prop_assert!(history.record(next).is_none(), "failure left a candidate record");
            } else {
                prop_assert_eq!(result, Ok(()), "valid transition failed: {:?}", action);
                let record = history.record(next).expect("accepted revision");
                prop_assert_eq!(record.parent, Some(head), "new revision lost its parent");
                prop_assert_eq!(history.record(head), Some(&prior), "accepted edit mutated prior record");
                prop_assert_eq!(history.head(object), Some(next), "accepted transition did not advance head");
                is_live = !matches!(action, Action::Delete);
                if let Some(payload) = &record.payload {
                    prop_assert_eq!(&payload.provider, &provider, "provider changed across revisions");
                } else {
                    prop_assert!(!is_live, "live transition created a tombstone");
                }
                retained.push((next, record.clone()));
                head = next;
            }
        }
        for (revision, original) in retained {
            prop_assert_eq!(history.record(revision), Some(&original), "retained record changed");
        }
    }
}
