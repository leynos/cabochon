//! Isolate callsite registration from concurrent compiler tests.
use cabochon_escutcheon::*;
use pretty_assertions::assert_eq;
use rstest::rstest;

type Error = Box<dyn std::error::Error>;

#[rstest]
fn observe_compilation() -> Result<(), Error> {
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
            if metadata.metadata().name() == "escutcheon.compile" {
                self.0.fetch_add(1, Ordering::Relaxed);
            }
        }
    }
    let calls = Arc::new(AtomicUsize::new(0));
    let subscriber = tracing_subscriber::registry().with(Calls(calls.clone()));
    let _guard = tracing::subscriber::set_default(subscriber);
    let recorder = DebuggingRecorder::new();
    let sink = recorder.snapshotter();
    let chain = LocaleChain::new(&[])?;
    let input = DirectorySource::open("../cabochon-hello-window/resources")?;
    let outcomes = metrics::with_local_recorder(&recorder, || {
        describe_compile_metrics();
        (
            compile(&input, &chain).is_ok(),
            compile(&MemorySource::default(), &chain).is_err(),
        )
    });
    assert_eq!(outcomes, (true, true), "missing success or failure");
    assert_eq!(calls.load(Ordering::Relaxed), 2, "one span per call");
    let mut labels = Vec::new();
    for (key, _, _, value) in sink.snapshot().into_vec() {
        assert_eq!(key.key().name(), "escutcheon_compile_total", "wrong signal");
        if !matches!(value, DebugValue::Counter(1)) {
            return Err("wrong counter".into());
        }
        labels.extend(key.key().labels().map(|label| label.value().to_owned()));
    }
    labels.sort();
    assert_eq!(labels, ["failure", "success"], "unexpected labels");
    Ok(())
}
