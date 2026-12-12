//! Concrete output devices for Lapidary scenes.

mod backend;
mod float_boundary;
mod text;
pub use text::*;
mod image;
mod raster;
mod workstation;
pub use raster::*;
pub use workstation::*;
mod interactive;
pub use interactive::{FrameReport, InteractiveSurface};
mod semantic;
mod wire;
pub use semantic::*;
mod fallback;
mod observe;
pub use fallback::{RenderOutcome, render_with_fallback};
pub use observe::describe_render_metrics;
mod vector;
pub use vector::*;
