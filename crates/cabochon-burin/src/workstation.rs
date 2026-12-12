//! Device-independent entry points and bounded output failures.

use cabochon_lapidary::{NodePath, ResolvedScene};

/// One concrete projection of a resolved scene, e.g. a raster export.
pub trait Workstation {
    /// Caller-supplied target options.
    type Request;
    /// Completed output, published only after successful rendering.
    type Output;
    /// Project a scene without mutating the source, e.g. to a thumbnail.
    ///
    /// # Errors
    ///
    /// Return the failing operation and path when known.
    fn render(
        &self,
        scene: &ResolvedScene,
        request: &Self::Request,
    ) -> Result<Self::Output, RenderError>;
}

/// Stable target categories shared with operational telemetry.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WorkstationKind {
    /// Full-resolution PNG output.
    Raster,
    /// Reduced PNG preview.
    Thumbnail,
    /// Stateful on-screen buffer.
    Interactive,
    /// Logical tree projection.
    Accessibility,
    /// Picking geometry and viewport samples.
    HitMap,
    /// Transfer geometry and preview.
    Clipboard,
    /// Portable tagged document.
    Pdf,
    /// Validated hard-copy preparation.
    Print,
}

/// Output failure with no source strings or image bytes in diagnostics.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RenderError {
    /// The selected device cannot represent a required operation.
    #[error("unsupported operation in {workstation:?}")]
    UnsupportedFeature {
        /// Requested target.
        workstation: WorkstationKind,
        /// Affected placement.
        node: NodePath,
    },
    /// Invalid or corrupt PNG.
    #[error("cannot decode scene image")]
    UndecodableImage {
        /// Image placement.
        node: NodePath,
    },
    /// Decoded dimensions differ from the resource declaration.
    #[error("unexpected image dimensions")]
    ImageSizeMismatch {
        /// Image placement.
        node: NodePath,
    },
    /// Frame or decoded image would exceed the resource budget.
    #[error("resource limit in {workstation:?}")]
    ResourceLimit {
        /// Requested target.
        workstation: WorkstationKind,
        /// Placement, absent for a frame-wide limit.
        node: Option<NodePath>,
    },
    /// Visible geometry cannot be represented on this device.
    #[error("geometry outside device range")]
    GeometryOutOfRange {
        /// Failing placement.
        node: NodePath,
    },
    /// Device processing failed after validating its inputs.
    #[error("output failure in {workstation:?}")]
    Backend {
        /// Requested target.
        workstation: WorkstationKind,
        /// Failing placement if applicable.
        node: Option<NodePath>,
    },
}
