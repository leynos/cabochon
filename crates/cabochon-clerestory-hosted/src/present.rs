//! Commit a software frame to a native buffer after Burin accepts the update.
use std::{num::NonZeroU32, sync::Arc};

use cabochon_burin::InteractiveSurface;
use cabochon_clerestory::shell::{FrameUpdate, ShellError};
use softbuffer::{Context, Surface};
use winit::{dpi::PhysicalSize, window::Window};

/// The renderer retains pixels between updates. Native swapchain buffers
/// may contain older frames, so every acquired buffer gets a complete copy.
pub(crate) struct Display {
    /// Native presentation surface.
    surface: Surface<Arc<Window>, Arc<Window>>,
    /// Burin's current extent and committed pixels.
    renderer: Option<(PhysicalSize<u32>, InteractiveSurface)>,
}

/// Preserve failure categories without recording platform details or content.
pub(crate) fn delivery<E: std::error::Error>(_error: E) -> ShellError {
    tracing::warn!(
        category = std::any::type_name::<E>(),
        "desktop frame rejected"
    );
    ShellError::Delivery
}

impl Display {
    /// Bind a display context only after the native window exists.
    pub fn new(window: Arc<Window>) -> Result<Self, ShellError> {
        let context = Context::new(window.clone()).map_err(delivery)?;
        let surface = Surface::new(&context, window).map_err(delivery)?;
        Ok(Self {
            surface,
            renderer: None,
        })
    }

    /// Allocate within the raster budget before resizing native buffers.
    fn resize(&mut self, size: PhysicalSize<u32>) -> Result<(), ShellError> {
        if self.renderer.as_ref().is_some_and(|(old, _)| *old == size) {
            return Ok(());
        }
        let renderer = allocate(size)?;
        let nonzero = |v| NonZeroU32::new(v).ok_or(ShellError::Delivery);
        self.surface
            .resize(nonzero(size.width)?, nonzero(size.height)?)
            .map_err(delivery)?;
        self.renderer = Some((size, renderer));
        Ok(())
    }

    /// Publish only after rendering has succeeded.
    pub fn paint(&mut self, window: &Window, frame: &FrameUpdate) -> Result<(), ShellError> {
        self.resize(window.inner_size())?;
        let (_, renderer) = self.renderer.as_mut().ok_or(ShellError::Delivery)?;
        renderer
            .redraw(&frame.scene, &frame.damage, &frame.mapping)
            .map_err(delivery)?;
        let mut buffer = self.surface.buffer_mut().map_err(delivery)?;
        for (pixel, [r, g, b, _]) in buffer.iter_mut().zip(renderer.rgba()) {
            *pixel = (u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b);
        }
        window.pre_present_notify();
        buffer.present().map_err(delivery)
    }
}

/// Reject invalid extents before asking the platform for a swapchain.
fn allocate(size: PhysicalSize<u32>) -> Result<InteractiveSurface, ShellError> {
    let extent = |n| u16::try_from(n).map_err(delivery);
    InteractiveSurface::new(extent(size.width)?, extent(size.height)?).map_err(delivery)
}

#[cfg(test)]
mod tests {
    //! Native extents can exceed both integer and pixel limits.
    use super::*;
    #[rstest::rstest]
    #[case(65536)]
    #[case(0)]
    #[case(4096)]
    fn reject_host_extent(#[case] width: u32) {
        assert!(
            matches!(
                allocate(PhysicalSize::new(width, 2048)),
                Err(ShellError::Delivery)
            ),
            "accepted {width} by 2048"
        );
    }
}
