//! Check diagnostic fallback and observable counters on real render calls.

use std::{
    cell::RefCell,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

use cabochon_burin::{
    RasterRequest,
    RasterWorkstation,
    RenderError,
    RenderOutcome,
    Workstation,
    WorkstationKind,
    describe_render_metrics,
    render_with_fallback,
};
use cabochon_lapidary::{
    ResolvedScene,
    scene::{Node, Scene},
};
use metrics_util::debugging::{DebugValue, DebuggingRecorder};
use rstest::{fixture, rstest};
use rstest_bdd_macros::{given, scenario, then, when};
use tracing_subscriber::{Layer, prelude::*};

use super::{Error, image_scene, page, snapshot, view};

/// Thread-local telemetry checks require no process-wide subscriber.
#[derive(Clone, Default)]
struct Spans(Arc<AtomicUsize>);

impl<S: tracing::Subscriber> Layer<S> for Spans {
    fn on_new_span(
        &self,
        attrs: &tracing::span::Attributes<'_>,
        _: &tracing::Id,
        _: tracing_subscriber::layer::Context<'_, S>,
    ) {
        if attrs.metadata().name() == "burin.render" {
            self.0.fetch_add(1, Ordering::Relaxed);
        }
    }
}

#[rstest]
fn observe_success_and_failure(page: Result<Scene, Error>, view: Result<RasterRequest, Error>) {
    let recorder = DebuggingRecorder::new();
    let sink = recorder.snapshotter();
    let spans = Spans::default();
    let _guard =
        tracing::subscriber::set_default(tracing_subscriber::registry().with(spans.clone()));
    let scene = snapshot(&page.expect("valid page")).expect("snapshot");
    let request = view.expect("viewport");
    metrics::with_local_recorder(&recorder, || {
        describe_render_metrics();
        let result = render_with_fallback(&RasterWorkstation, &scene, &request);
        assert!(
            matches!(result, RenderOutcome::Rendered(_)),
            "raster failed"
        );
        let failed = RasterWorkstation.render(
            &scene,
            &RasterRequest {
                width: 0,
                ..request
            },
        );
        assert!(
            matches!(failed, Err(RenderError::ResourceLimit { .. })),
            "invalid width accepted"
        );
    });
    assert_eq!(
        spans.0.load(Ordering::Relaxed),
        2,
        "expected one span per request"
    );
    let mut names = Vec::new();
    for (key, _, _, value) in sink.snapshot().into_vec() {
        let name = key.key().name();
        for label in key.key().labels() {
            assert!(
                matches!(label.value(), "raster" | "limit" | "failure" | "success"),
                "unexpected telemetry label {label:?}"
            );
        }
        match value {
            DebugValue::Counter(count) => assert_eq!(count, 1, "wrong counter {name}"),
            DebugValue::Histogram(samples) => assert_eq!(samples.len(), 2, "missing duration"),
            DebugValue::Gauge(_) => names.push("unexpected gauge".to_owned()),
        }
        names.push(name.to_owned());
    }
    names.sort();
    assert_eq!(
        names,
        [
            "burin_render_failures_total",
            "burin_render_seconds",
            "burin_render_total",
            "burin_render_total"
        ],
        "missing telemetry"
    );
}

/// Simulate a device that rejects an entire frame.
struct Failed(RenderError);
impl Workstation for Failed {
    type Request = ();
    type Output = ();
    fn render(&self, _: &ResolvedScene, (): &()) -> Result<(), RenderError> { Err(self.0.clone()) }
}

/// Faults on the same placement must identify it consistently across devices.
fn placement() -> cabochon_lapidary::NodePath {
    cabochon_lapidary::NodePath {
        nodes: vec![cabochon_lapidary::scene::NodeId(7)],
        origins: vec![],
    }
}

#[rstest]
#[case(RenderError::Backend{workstation:WorkstationKind::Raster,node:None},"Frame failed: output failure in Raster")]
#[case(RenderError::ResourceLimit{workstation:WorkstationKind::Raster,node:None},"Frame failed: resource limit in Raster")]
#[case(RenderError::UnsupportedFeature{workstation:WorkstationKind::Raster,node:placement()},"Item 7: unsupported operation in Raster")]
#[case(RenderError::GeometryOutOfRange{node:placement()},"Item 7: geometry outside device range")]
#[case(RenderError::ImageSizeMismatch{node:placement()},"Item 7: unexpected image dimensions")]
#[case(RenderError::UndecodableImage{node:placement()},"Item 7: cannot decode scene image")]
fn diagnostic_has_an_accessible_error(
    page: Result<Scene, Error>,
    #[case] fault: RenderError,
    #[case] expected: &str,
) -> Result<(), Error> {
    let scene = snapshot(&page?)?;
    let original = scene.clone();
    let RenderOutcome::Failed { diagnostic, error } =
        render_with_fallback(&Failed(fault.clone()), &scene, &())
    else {
        return Err("missing diagnostic".into());
    };
    pretty_assertions::assert_eq!(error, fault, "lost typed failure");
    pretty_assertions::assert_eq!(scene, original, "failure changed input");
    let readable = snapshot(&diagnostic)?;
    let first = readable
        .accessibility_nodes()
        .first()
        .ok_or("missing label")?;
    pretty_assertions::assert_eq!(first.annotation.label, expected, "missing target");
    Ok(())
}

/// The source and the separate diagnostic are compared after the call.
struct Attempt {
    /// Untouched input.
    original: ResolvedScene,
    /// Actual render input.
    source: ResolvedScene,
    /// Submitted fallback.
    output: RefCell<Option<RenderOutcome<Vec<u8>>>>,
}

#[fixture]
fn attempt() -> Result<Attempt, Error> {
    let source = image_scene(vec![1, 2], 1)?;
    Ok(Attempt {
        original: source.clone(),
        source,
        output: RefCell::new(None),
    })
}

#[given("a scene whose PNG image bytes are corrupt")]
fn corrupt(attempt: &Attempt) -> Result<(), Error> {
    if attempt.source.items().len() != 1 {
        return Err("missing image".into());
    }
    Ok(())
}

#[when("the host requests a raster preview")]
fn render(attempt: &Attempt) -> Result<(), Error> {
    *attempt.output.borrow_mut() = Some(render_with_fallback(
        &RasterWorkstation,
        &attempt.source,
        &view()?,
    ));
    Ok(())
}

#[then("the diagnostic identifies the placement and the source remains intact")]
fn check(attempt: &Attempt) -> Result<(), Error> {
    pretty_assertions::assert_eq!(
        attempt.original,
        attempt.source,
        "source changed on failure"
    );
    let result = attempt.output.borrow();
    let Some(RenderOutcome::Failed {
        error: RenderError::UndecodableImage { .. },
        diagnostic,
    }) = result.as_ref()
    else {
        return Err("unexpected fallback".into());
    };
    let [Node::Text(text)] = diagnostic.root.children.as_slice() else {
        return Err("missing diagnostic text".into());
    };
    pretty_assertions::assert_eq!(
        text.run.text,
        "Item 0/8: cannot decode scene image",
        "wrong placement"
    );
    Ok(())
}

#[scenario(path = "tests/features/output.feature")]
fn corrupt_image(attempt: Result<Attempt, Error>) -> Result<(), Error> { Ok(()) }
