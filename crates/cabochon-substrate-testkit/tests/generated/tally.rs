//! Run a seeded property and require evidence for each named case class.

use std::{cell::RefCell, collections::BTreeMap};

use proptest::{
    strategy::Strategy,
    test_runner::{Config, RngAlgorithm, TestCaseResult, TestRng, TestRunner},
};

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
/// `PROPTEST_CASES` still raises the number of cases for a deeper run.
pub(crate) fn check<S: Strategy>(
    strategy: &S,
    minimums: &[(&'static str, u32)],
    property: impl Fn(&Tally, S::Value) -> TestCaseResult,
) -> Result<(), String> {
    let config = Config {
        failure_persistence: None,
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
