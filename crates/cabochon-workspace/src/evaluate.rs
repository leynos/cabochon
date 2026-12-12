//! Explicit local workflow measurement. No content, targets or paths in counters.
use std::collections::BTreeMap;

use metrics::{counter, describe_counter};
use metrics_util::debugging::{DebugValue, DebuggingRecorder};
use serde::Deserialize;
use serde_json::Value;

use crate::{Error, Request, Result, Session};

/// One operation, optionally ending a task with an independently supplied check.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Step {
    /// Direct command, under the same session policy as normal.
    request: Request,
    /// Observe a semantic result before counting completion.
    check: Option<Check>,
}

/// Local oracle for a task endpoint. Never emitted as a metric.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Check {
    /// JSON pointer into the resulting report.
    pointer: String,
    /// Expected value for the selected field.
    equals: Value,
}

/// Fixed metric names bound the output independently of the supplied commands.
const COUNTERS: [(&str, &str); 6] = [
    ("workspace_tasks_total", "Task endpoints checked"),
    (
        "workspace_completions_total",
        "Task endpoints matching their oracle",
    ),
    (
        "workspace_switches_total",
        "Changes between note and focused application contexts",
    ),
    (
        "workspace_stale_total",
        "Stale presentations observed across reads",
    ),
    (
        "workspace_provider_failures_total",
        "Unavailable or malformed presentations and missing providers",
    ),
    ("workspace_refusals_total", "Commands returning an error"),
];

/// Use application roles locally. Never label events with provider names.
fn context(request: &Request) -> &str {
    match request {
        Request::Focus(focus) => focus.context(),
        _ => "notes",
    }
}

/// Count each observed presentation once per read, including repeated failures.
fn observe(report: &Value) {
    for view in report
        .get("views")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        match view.get("state").and_then(Value::as_str) {
            Some("stale") => counter!("workspace_stale_total").increment(1),
            Some("unavailable" | "malformed") => {
                counter!("workspace_provider_failures_total").increment(1);
            }
            _ => {}
        }
    }
}

/// Failed steps remain visible in the aggregate and permit explicit recovery attempts.
fn execute(session: &mut Session, step: Step) {
    if step.check.is_some() {
        counter!("workspace_tasks_total").increment(1);
    }
    let focused = matches!(step.request, Request::Focus(_));
    match session.execute(step.request) {
        Ok(report) => {
            observe(&report);
            if step
                .check
                .is_some_and(|check| report.pointer(&check.pointer) == Some(&check.equals))
            {
                counter!("workspace_completions_total").increment(1);
            }
        }
        Err(error) => {
            counter!("workspace_refusals_total").increment(1);
            if focused && matches!(error, Error::Missing) {
                counter!("workspace_provider_failures_total").increment(1);
            }
        }
    }
}

/// Only emit the six local counts, even if another adapter also emits telemetry.
pub(super) fn run(session: &mut Session, steps: Vec<Step>) -> Result<BTreeMap<String, u64>> {
    if !(1..=64).contains(&steps.len()) {
        return Err(Error::Bounds);
    }
    let recorder = DebuggingRecorder::new();
    let sink = recorder.snapshotter();
    metrics::with_local_recorder(&recorder, || {
        for (name, description) in COUNTERS {
            describe_counter!(name, description);
            counter!(name).increment(0);
        }
        let mut last = None;
        for step in steps {
            let role = context(&step.request);
            if last.as_deref().is_some_and(|previous| previous != role) {
                counter!("workspace_switches_total").increment(1);
            }
            last = Some(role.to_owned());
            execute(session, step);
        }
    });
    let mut totals = BTreeMap::new();
    for (key, _, _, value) in sink.snapshot().into_vec() {
        let name = key.key().name();
        if COUNTERS.iter().any(|(allowed, _)| name == *allowed)
            && let DebugValue::Counter(count) = value
        {
            totals.insert(name.to_owned(), count);
        }
    }
    Ok(totals)
}
