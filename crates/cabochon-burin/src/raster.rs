//! Bounded PNG and thumbnail projections of the same retained display list.

use cabochon_lapidary::{DeviceMapping, ResolvedScene, Scale120};

use crate::{RenderError, Workstation, WorkstationKind, backend::vello};

/// A viewport specified independently from the scene's page.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RasterRequest {
    /// Physical location of the first pixel and pixels per reference pixel.
    pub mapping: DeviceMapping,
    /// Output width in pixels.
    pub width: u16,
    /// Output height in pixels.
    pub height: u16,
}

/// PNG export to an explicit viewport.
#[derive(Debug, Default)]
pub struct RasterWorkstation;

impl Workstation for RasterWorkstation {
    type Request = RasterRequest;
    type Output = Vec<u8>;
    fn render(
        &self,
        scene: &ResolvedScene,
        request: &RasterRequest,
    ) -> Result<Vec<u8>, RenderError> {
        crate::observe::observe(WorkstationKind::Raster, || {
            vello::render(scene, *request, WorkstationKind::Raster)?.encode()
        })
    }
}

/// Fit the full page into a square of the requested edge without stretching.
#[derive(Debug, Default)]
pub struct ThumbnailWorkstation;

impl Workstation for ThumbnailWorkstation {
    type Request = u16;
    type Output = Vec<u8>;
    fn render(&self, scene: &ResolvedScene, edge: &u16) -> Result<Vec<u8>, RenderError> {
        crate::observe::observe(WorkstationKind::Thumbnail, || {
            let request = thumbnail(scene, *edge).ok_or(RenderError::ResourceLimit {
                workstation: WorkstationKind::Thumbnail,
                node: None,
            })?;
            vello::render(scene, request, WorkstationKind::Thumbnail)?.encode()
        })
    }
}

/// Choose the largest 1/120 scale step that fits both dimensions.
fn thumbnail(scene: &ResolvedScene, edge: u16) -> Option<RasterRequest> {
    let page = scene.media();
    let origin = page.min();
    let width = page.max().x.to_emu() - origin.x.to_emu();
    let height = page.max().y.to_emu() - origin.y.to_emu();
    let steps = (i64::from(edge) * 9525 * 120).checked_div(width.max(height))?;
    let scale = Scale120::new(u32::try_from(steps).ok()?)?;
    let mapping = DeviceMapping { origin, scale };
    let pixels = mapping.snap_out(page);
    Some(RasterRequest {
        mapping,
        width: u16::try_from(pixels.right).ok()?,
        height: u16::try_from(pixels.bottom).ok()?,
    })
}
