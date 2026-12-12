//! Instrument complete workstation calls without recording any scene content.

use metrics::{counter, describe_counter, describe_histogram, histogram};
use monotony::{MonotonicClock, MonotonicClockExt, StdMonotonicClock};

use crate::{RenderError, WorkstationKind};

impl WorkstationKind {
    /// Fixed vocabulary independent of application names and paths.
    const fn label(self) -> &'static str {
        match self {
            Self::Raster => "raster",
            Self::Thumbnail => "thumbnail",
            Self::Interactive => "interactive",
            Self::Clipboard => "clipboard",
            Self::Pdf => "pdf",
            Self::Print => "print",
            Self::Accessibility => "accessibility",
            Self::HitMap => "hit_map",
        }
    }
}

impl RenderError {
    /// Low-cardinality failure labels are safe for counters.
    const fn class(&self) -> &'static str {
        match self {
            Self::UndecodableImage { .. } => "image_decode",
            Self::ImageSizeMismatch { .. } => "image_dimensions",
            Self::GeometryOutOfRange { .. } => "geometry",
            Self::ResourceLimit { .. } => "limit",
            Self::Backend { .. } => "backend",
            Self::UnsupportedFeature { .. } => "unsupported",
        }
    }
}

/// Describe the renderer's instruments after installing a host recorder.
/// For example, call this once before opening the first preview.
pub fn describe_render_metrics() {
    describe_counter!(
        "burin_render_total",
        "Workstation calls by target and outcome"
    );
    describe_counter!(
        "burin_render_failures_total",
        "Failed projections by target and error class"
    );
    describe_histogram!(
        "burin_render_seconds",
        metrics::Unit::Seconds,
        "Elapsed monotonic time per projection"
    );
}

/// Enter a single synchronous span, including validation and publication.
pub(crate) fn observe<T>(
    kind: WorkstationKind,
    operation: impl FnOnce() -> Result<T, RenderError>,
) -> Result<T, RenderError> {
    measured(&StdMonotonicClock, kind, operation)
}

/// Time both success and rejection with the injected monotonic clock.
fn measured<T>(
    clock: &dyn MonotonicClock,
    kind: WorkstationKind,
    operation: impl FnOnce() -> Result<T, RenderError>,
) -> Result<T, RenderError> {
    let workstation = kind.label();
    let _span = tracing::info_span!("burin.render", workstation).entered();
    let start = clock.now();
    let result = operation();
    let elapsed = clock.elapsed_since(start);
    let outcome = match &result {
        Ok(_) => "success",
        Err(error) => {
            let class = error.class();
            tracing::warn!(class, "projection failed");
            counter!("burin_render_failures_total","workstation"=>workstation,"class"=>class)
                .increment(1);
            "failure"
        }
    };
    counter!("burin_render_total","workstation"=>workstation,"outcome"=>outcome).increment(1);
    histogram!("burin_render_seconds","workstation"=>workstation).record(elapsed);
    result
}

#[cfg(test)]
mod tests {
    //! Verify elapsed time includes the failing operation itself.
    use std::time::{Duration, Instant};

    use metrics_util::debugging::{DebugValue, DebuggingRecorder};
    use monotony::test_util::SharedManualMonotonicClock;

    use super::{RenderError, WorkstationKind, measured};

    #[rstest::rstest]
    fn failure_duration() {
        let clock = SharedManualMonotonicClock::new(Instant::now());
        let recorder = DebuggingRecorder::new();
        let sink = recorder.snapshotter();
        let result: Result<(), _> = metrics::with_local_recorder(&recorder, || {
            measured(&clock, WorkstationKind::Raster, || {
                clock.advance(Duration::from_secs(3));
                Err(RenderError::UnsupportedFeature {
                    workstation: WorkstationKind::Raster,
                    node: cabochon_lapidary::NodePath::default(),
                })
            })
        });
        assert!(result.is_err(), "injected failure must propagate");
        let values = sink
            .snapshot()
            .into_vec()
            .into_iter()
            .find_map(|(_, _, _, v)| match v {
                DebugValue::Histogram(samples) => Some(samples),
                _ => None,
            });
        assert_eq!(values, Some(vec![3.0.into()]), "wrong projection duration");
    }
}
