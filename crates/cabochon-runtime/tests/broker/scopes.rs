//! Exercise each scope mismatch alone and in combination.

use super::{
    Access,
    Attempt,
    Call,
    Denial,
    Duration,
    Grant,
    MonotonicClock,
    NonZeroU64,
    ObjectId,
    Policy,
    ProviderId,
    SelectorId,
    Session,
    Subject,
    Token,
    TransactionId,
    clock,
    rstest,
    session,
};

/// Transfer the test call to the holder of a fresh child grant.
fn delegate(
    broker: &Session,
    call: &mut Call,
    parent: &Grant,
    policy: Policy,
) -> Result<Grant, Denial> {
    let recipient = Subject::new(NonZeroU64::MAX);
    let grant = broker.delegate(
        Attempt {
            call,
            grant: Some(parent),
        },
        recipient,
        policy,
    )?;
    call.subject = recipient;
    Ok(grant)
}

/// The top four bits each remove a required condition. Only a delegated,
/// attenuated write (all three low bits set) exceeds the mode ceiling.
fn expected_decision(flags: u8, age: Duration) -> bool {
    let lifetime = Duration::from_secs(if flags & 2 == 0 { 10 } else { 6 });
    flags < 7 && age < lifetime
}

/// Exercise all combinations at the expiry edges as well as random instants.
fn verify_scope(flags: u8, age: Duration) -> Result<(), Box<dyn std::error::Error>> {
    let clock = clock::default();
    let (mut broker, mut call, policy) = session::partial_1(clock.clone())?;
    let other = ObjectId::from_bytes([9; 16])?;
    broker.bind(other, ProviderId::try_new("example.currency")?);
    let write = SelectorId::try_new("write")?;
    let read = call.selector.clone();
    let writing = flags & 1 != 0;
    let delegated = flags & 2 != 0;
    let attenuate = flags & 4 != 0;
    if writing {
        call.selector = write.clone();
    }
    let parent = broker.issue(&call, policy)?;
    let child = if delegated {
        let access = if attenuate {
            Access::Read
        } else {
            Access::Write
        };
        let child_policy = Policy {
            access,
            expires: clock.now() + Duration::from_secs(6),
            delegable: false,
        };
        let grant = delegate(&broker, &mut call, &parent, child_policy)?;
        Some(grant)
    } else {
        None
    };
    let wrong_object = flags & 8 != 0;
    let wrong_method = flags & 16 != 0;
    let wrong_subject = flags & 32 != 0;
    let revoked = flags & 64 != 0;
    if wrong_object {
        call.object = other;
    }
    if wrong_method {
        call.selector = if writing { read } else { write };
    }
    if wrong_subject {
        call.subject = Subject::new(NonZeroU64::new(2).ok_or("subject")?);
    }
    if revoked {
        parent.revoke();
    }
    let id = TransactionId::new(NonZeroU64::MIN);
    broker.begin(id, call.subject, call.object)?;
    call.transaction = Some(id);
    clock.advance(age);
    let grant = child.as_ref().unwrap_or(&parent);
    let mut ran = false;
    let outcome = broker.dispatch(
        Attempt {
            call: &call,
            grant: Some(grant),
        },
        &mut None,
        |_| ran = true,
    );
    let permitted = expected_decision(flags, age);
    if ran != permitted || outcome.is_ok() != permitted {
        return Err(format!("wrong decision for flags {flags:07b} at {age:?}").into());
    }
    Ok(())
}

#[rstest]
#[case(0)]
#[case(6)]
#[case(10)]
fn every_scope_combination(#[case] seconds: u64) -> Result<(), Box<dyn std::error::Error>> {
    for flags in 0..128 {
        verify_scope(flags, Duration::from_secs(seconds))?;
    }
    Ok(())
}

proptest::proptest! {
    #[test]
    fn dispatch_never_widens_scope(flags in 0u8..128, nanos in 0u64..=12_000_000_000){
        let outcome=verify_scope(flags,Duration::from_nanos(nanos));
        proptest::prop_assert!(outcome.is_ok(),"scope failure: {outcome:?}");
    }
}
