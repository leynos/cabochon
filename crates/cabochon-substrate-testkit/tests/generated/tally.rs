//! Run a seeded property and require evidence for each named case class.

use std::{cell::RefCell, collections::BTreeMap};

use proptest::{
    arbitrary::any,
    strategy::Strategy,
    test_runner::{
        Config,
        FileFailurePersistence,
        RngAlgorithm,
        TestCaseError,
        TestCaseResult,
        TestRng,
        TestRunner,
    },
};

/// Seeds of earlier failures. Every suite replays them before its own cases.
const REGRESSIONS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/proptest-regressions/generated.txt"
);

/// Number of cases that reached each class.
#[derive(Default)]
pub(crate) struct Tally {
    /// Completed or started cases.
    cases: RefCell<u32>,
    /// Occurrences by class.
    classes: RefCell<BTreeMap<&'static str, u32>>,
}

impl Tally {
    /// Record whether this case belongs to a class. Call once per class.
    pub(crate) fn note(&self, class: &'static str, reached: bool) {
        *self.classes.borrow_mut().entry(class).or_default() += u32::from(reached);
    }

    /// Compare one class with its minimum share of all cases.
    fn check(&self, class: &str, percent: u32) -> Result<(), String> {
        let count = self
            .classes
            .borrow()
            .get(class)
            .copied()
            .unwrap_or_default();
        let cases = *self.cases.borrow();
        if count == 0 || count * 100 < cases * percent {
            return Err(format!(
                "generator reached {class} in {count} of {cases} cases, expected {percent}%"
            ));
        }
        Ok(())
    }
}

/// Check a property with a fixed seed, then the minimum share of each class.
/// `PROPTEST_CASES` still raises the number of cases for a deeper run. A
/// failure adds its seed to the regression file, which belongs in the commit.
pub(crate) fn check<S: Strategy>(
    strategy: &S,
    minimums: &[(&'static str, u32)],
    property: impl Fn(&Tally, S::Value) -> TestCaseResult,
) -> Result<(), String> {
    replay(REGRESSIONS, strategy, minimums, property)
}

/// Run the saved seeds, then the fixed sequence.
fn replay<S: Strategy>(
    regressions: &'static str,
    strategy: &S,
    minimums: &[(&'static str, u32)],
    property: impl Fn(&Tally, S::Value) -> TestCaseResult,
) -> Result<(), String> {
    let config = Config {
        failure_persistence: Some(Box::new(FileFailurePersistence::Direct(regressions))),
        ..Config::default()
    };
    let seed = TestRng::deterministic_rng(RngAlgorithm::ChaCha);
    let tally = Tally::default();
    TestRunner::new_with_rng(config, seed)
        .run(strategy, |value| {
            *tally.cases.borrow_mut() += 1;
            property(&tally, value)
        })
        .map_err(|error| error.to_string())?;
    minimums
        .iter()
        .try_for_each(|(class, percent)| tally.check(class, *percent))
}

#[test]
fn an_unreached_class_fails() {
    let result = check(&(0_u8..10), &[("large", 1)], |tally, value| {
        tally.note("large", value > 10);
        Ok(())
    });
    assert!(
        result.is_err_and(|message| message.contains("reached large in 0 of")),
        "a vacuous suite must not pass"
    );
}

/// A failing case must be saved, then tried first by the next run.
#[test]
fn a_failure_is_saved_and_replayed() {
    let scratch = tempfile::tempdir().expect("scratch directory");
    let file = scratch.path().join("regressions.txt");
    let path: &'static str = Box::leak(file.to_string_lossy().into_owned().into_boxed_str());
    let first_failure = RefCell::new(None);
    let failed = replay(path, &any::<u64>(), &[], |_, value| {
        // Pass some cases first, so that a fresh run cannot start here.
        if !value.is_multiple_of(5) {
            return Ok(());
        }
        first_failure.borrow_mut().get_or_insert(value);
        Err(TestCaseError::fail("seeded failure"))
    });
    assert!(failed.is_err(), "the seeded property must fail");
    let tried = RefCell::new(Vec::new());
    replay(path, &any::<u64>(), &[], |_, value| {
        tried.borrow_mut().push(value);
        Ok(())
    })
    .expect("the repaired property passes");
    let fresh = RefCell::new(Vec::new());
    let unused = scratch.path().join("unused.txt");
    let empty: &'static str = Box::leak(unused.to_string_lossy().into_owned().into_boxed_str());
    replay(empty, &any::<u64>(), &[], |_, value| {
        fresh.borrow_mut().push(value);
        Ok(())
    })
    .expect("a run without saved seeds passes");
    let saved = first_failure.into_inner();
    assert!(saved.is_some(), "the property never reached its failure");
    assert_eq!(
        tried.borrow().first().copied(),
        saved,
        "replay the saved case first"
    );
    assert_ne!(
        fresh.borrow().first().copied(),
        saved,
        "an unsaved run must start elsewhere"
    );
}
