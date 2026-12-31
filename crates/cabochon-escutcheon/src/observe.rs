//! Instrument each attempt once without including resource names or contents.

/// Register the compiler counter after installing a recorder at host startup.
pub fn describe_compile_metrics() {
    metrics::describe_counter!(
        "escutcheon_compile_total",
        "Compilation attempts by outcome"
    );
}

/// Emit only the bounded success or failure label.
pub(crate) fn compilation<T, E>(run: impl FnOnce() -> Result<T, E>) -> Result<T, E> {
    let _span = tracing::info_span!("escutcheon.compile").entered();
    let result = run();
    let outcome = if result.is_ok() { "success" } else { "failure" };
    metrics::counter!("escutcheon_compile_total","outcome"=>outcome).increment(1);
    result
}
