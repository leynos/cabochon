//! Only the application installs a subscriber.

/// Direct diagnostic output to the host's error stream.
pub(crate) fn start() {
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_max_level(tracing::Level::WARN)
        .init();
}
