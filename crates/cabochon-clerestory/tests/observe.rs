//! Capture bounded command outcomes through a thread-local recorder.
use cabochon_clerestory::describe_command_metrics;
use pretty_assertions::assert_eq;
use rstest::rstest;

mod support;
use support::{App, Error, Rig};

#[rstest]
fn observe_dispatch() -> Result<(), Error> {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    use metrics_util::debugging::{DebugValue, DebuggingRecorder};
    use tracing_subscriber::prelude::*;
    struct Calls(Arc<AtomicUsize>);
    impl<S: tracing::Subscriber> tracing_subscriber::Layer<S> for Calls {
        fn on_new_span(
            &self,
            metadata: &tracing::span::Attributes<'_>,
            _: &tracing::Id,
            _: tracing_subscriber::layer::Context<'_, S>,
        ) {
            if metadata.metadata().name() == "clerestory.dispatch" {
                self.0.fetch_add(1, Ordering::Relaxed);
            }
        }
    }
    let calls = Arc::new(AtomicUsize::new(0));
    let subscriber = tracing_subscriber::registry().with(Calls(calls.clone()));
    let _guard = tracing::subscriber::set_default(subscriber);
    let recorder = DebuggingRecorder::new();
    let sink = recorder.snapshotter();
    let mut rig = Rig::new(App::default())?;
    metrics::with_local_recorder(&recorder, || -> Result<(), Error> {
        describe_command_metrics();
        rig.key("Ctrl+E")?;
        rig.key("Ctrl+P")?;
        Ok(())
    })?;
    assert_eq!(rig.shell.log.len(), 1, "only enabled command dispatched");
    assert_eq!(calls.load(Ordering::Relaxed), 2, "one span per call");
    let mut labels = Vec::new();
    for (key, _, _, value) in sink.snapshot().into_vec() {
        assert_eq!(
            key.key().name(),
            "clerestory_command_dispatch_total",
            "wrong signal"
        );
        if !matches!(value, DebugValue::Counter(1)) {
            return Err("wrong counter".into());
        }
        labels.extend(key.key().labels().map(|label| label.value().to_owned()));
    }
    labels.sort();
    assert_eq!(labels, ["disabled", "handled"], "unexpected labels");
    Ok(())
}
