//! One outcome per dispatch attempt, with no user-supplied labels.

use crate::CommandOutcome;

/// Register command telemetry, for example at application startup.
pub fn describe_command_metrics() {
    metrics::describe_counter!(
        "clerestory_command_dispatch_total",
        "Command attempts by outcome"
    );
}

/// Keep the complete responder chain inside the same synchronous span.
pub(crate) fn dispatch<T>(
    run: impl FnOnce() -> Option<(CommandOutcome, T)>,
) -> Option<(CommandOutcome, T)> {
    let _span = tracing::info_span!("clerestory.dispatch").entered();
    let result = run();
    let outcome = match &result {
        None => "disabled",
        Some((CommandOutcome::Pass, _)) => "unhandled",
        Some((CommandOutcome::Veto, _)) => "veto",
        Some(_) => "handled",
    };
    metrics::counter!("clerestory_command_dispatch_total","outcome"=>outcome).increment(1);
    result
}
