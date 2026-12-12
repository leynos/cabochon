//! Observable conformance checks for a disposable, editable provider object.
//! The test adapter owns fault injection and translates public provider results.

use cabochon_enfilade::{ObjectId, Revision};

/// Independent expectations for one known read selector and one edit.
pub struct Fixture<D, V> {
    /// Descriptor including selector signatures and required access.
    pub descriptor: D,
    /// Stable identity of the seeded object.
    pub object: ObjectId,
    /// Expected query result before the edit.
    pub before: V,
    /// Expected query result after the edit.
    pub after: V,
    /// Non-empty unknown field injected during setup.
    pub extension: Vec<u8>,
}

/// One coherent observation from the query and export interfaces.
pub struct View<V> {
    /// Queried identity.
    pub object: ObjectId,
    /// Visible revision.
    pub revision: Revision,
    /// Actual selector result.
    pub value: V,
    /// Bytes recovered by exporting the unknown field.
    pub extension: Vec<u8>,
}

/// How far the driver should take a write before returning control.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Request {
    /// Withhold authority and monitor provider entry.
    Unauthorized,
    /// Stop after recording the private candidate.
    Prepare,
    /// Record a decision but interrupt installation.
    Commit,
}

/// Result observed by the caller at the requested interruption point.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Outcome {
    /// Rejected by policy before provider entry.
    Denied,
    /// Stale expected revision.
    Conflict,
    /// Private candidate staged.
    Prepared,
    /// Decision recorded with the newly assigned revision.
    Committed(Revision),
}

/// Adapt public operations to one test session. For example, a currency
/// adapter can use a list of selector declarations and a monetary value.
pub trait Driver {
    /// Complete comparable discovery result.
    type Descriptor: Eq;
    /// Read result and replacement value.
    type Value: Eq;
    /// Unexpected errors retain the underlying adapter failure.
    type Error;

    /// Read declarations without presenting invocation authority.
    ///
    /// # Errors
    ///
    /// Propagate discovery failures.
    fn discover(&self) -> Result<Self::Descriptor, Self::Error>;

    /// Invoke the query and export the same snapshot.
    ///
    /// # Errors
    ///
    /// Propagate invocation or export failures.
    fn read(&self) -> Result<View<Self::Value>, Self::Error>;

    /// Count actual mutation handler entries across the current session.
    fn entries(&self) -> usize;

    /// Attempt a fresh transaction with the supplied compare-and-swap token.
    ///
    /// # Errors
    ///
    /// Return unexpected failures separately from ordinary outcomes.
    fn write(
        &mut self,
        request: Request,
        expected: Revision,
        value: &Self::Value,
    ) -> Result<Outcome, Self::Error>;

    /// Discard volatile state and reopen the backing data.
    ///
    /// # Errors
    ///
    /// Propagate restart and reconciliation failures.
    fn restart(&mut self) -> Result<(), Self::Error>;
}

/// A failed observation. No descriptors or user payloads enter diagnostics.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum Failure<E> {
    /// Provider operation failed unexpectedly.
    #[error("adapter operation failed")]
    Adapter(#[source] E),
    /// The fixture or provider broke a named contract.
    #[error("provider contract failed: {0}")]
    Contract(&'static str),
}

/// Compare one visible snapshot with independent expectations.
fn observe<T: Driver>(
    driver: &T,
    fixture: &Fixture<T::Descriptor, T::Value>,
    value: &T::Value,
) -> Result<Revision, Failure<T::Error>> {
    let view = driver.read().map_err(Failure::Adapter)?;
    if view.object != fixture.object || &view.value != value {
        return Err(Failure::Contract("query result"));
    }
    if view.extension != fixture.extension {
        return Err(Failure::Contract("unknown field"));
    }
    Ok(view.revision)
}

/// Detect content-preserving accidental revisions, including replayed commits.
fn unchanged<T: Driver>(
    driver: &T,
    fixture: &Fixture<T::Descriptor, T::Value>,
    value: &T::Value,
    revision: Revision,
) -> Result<(), Failure<T::Error>> {
    if observe(driver, fixture, value)? != revision {
        return Err(Failure::Contract("visible revision"));
    }
    Ok(())
}

/// Recover twice so a retry cannot silently allocate a second revision.
fn recover<T: Driver>(
    driver: &mut T,
    fixture: &Fixture<T::Descriptor, T::Value>,
    value: &T::Value,
    revision: Revision,
) -> Result<(), Failure<T::Error>> {
    for _ in 0..2 {
        driver.restart().map_err(Failure::Adapter)?;
        unchanged(driver, fixture, value, revision)?;
    }
    Ok(())
}

/// Exercise discovery, authority, two crash points and a stale write.
/// For example, `verify(&mut adapter, &fixture)?` leaves the committed
/// replacement visible with its original unknown extension.
///
/// # Errors
///
/// Stops at the first failed observation or unexpected adapter error.
/// Use a fresh disposable object for each run.
pub fn verify<T: Driver>(
    driver: &mut T,
    fixture: &Fixture<T::Descriptor, T::Value>,
) -> Result<(), Failure<T::Error>> {
    if fixture.before == fixture.after || fixture.extension.is_empty() {
        return Err(Failure::Contract("indistinguishable fixture"));
    }
    if driver.discover().map_err(Failure::Adapter)? != fixture.descriptor {
        return Err(Failure::Contract("discovery"));
    }
    let old = observe(driver, fixture, &fixture.before)?;
    let entries = driver.entries();
    let denied = driver
        .write(Request::Unauthorized, old, &fixture.after)
        .map_err(Failure::Adapter)?;
    if denied != Outcome::Denied || driver.entries() != entries {
        return Err(Failure::Contract("capability denial"));
    }
    unchanged(driver, fixture, &fixture.before, old)?;
    let staged = driver
        .write(Request::Prepare, old, &fixture.after)
        .map_err(Failure::Adapter)?;
    if staged != Outcome::Prepared || driver.entries() <= entries {
        return Err(Failure::Contract("prepare"));
    }
    unchanged(driver, fixture, &fixture.before, old)?;
    recover(driver, fixture, &fixture.before, old)?;
    verify_commit(driver, fixture, old)
}

/// Interruption after the decision must retain the new value and fence old writers.
fn verify_commit<T: Driver>(
    driver: &mut T,
    fixture: &Fixture<T::Descriptor, T::Value>,
    old: Revision,
) -> Result<(), Failure<T::Error>> {
    let entries = driver.entries();
    let decision = driver
        .write(Request::Commit, old, &fixture.after)
        .map_err(Failure::Adapter)?;
    let Outcome::Committed(new) = decision else {
        return Err(Failure::Contract("commit"));
    };
    if driver.entries() <= entries {
        return Err(Failure::Contract("commit dispatch"));
    }
    if old == new {
        return Err(Failure::Contract("revision reuse"));
    }
    recover(driver, fixture, &fixture.after, new)?;
    let stale = driver
        .write(Request::Commit, old, &fixture.before)
        .map_err(Failure::Adapter)?;
    if stale != Outcome::Conflict {
        return Err(Failure::Contract("revision conflict"));
    }
    unchanged(driver, fixture, &fixture.after, new)
}
