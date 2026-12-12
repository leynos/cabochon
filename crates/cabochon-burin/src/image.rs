//! Validate untrusted PNG metadata before allocating device pixels.

use cabochon_lapidary::{NodePath, scene::ImageResource};

use crate::{RenderError, WorkstationKind};

/// Bound each frame to four million pixels and charge every decoded placement.
pub(crate) const PIXELS: u32 = 4_194_304;

/// Reject mismatches before the device decoder sees a large dimension.
pub(crate) fn validate(
    image: &ImageResource,
    node: &NodePath,
    budget: &mut u32,
    target: WorkstationKind,
) -> Result<(), RenderError> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(&image.png));
    let info = decoder
        .read_header_info()
        .map_err(|_| RenderError::UndecodableImage { node: node.clone() })?;
    if [info.width, info.height] != image.pixels {
        return Err(RenderError::ImageSizeMismatch { node: node.clone() });
    }
    *budget = info
        .width
        .checked_mul(info.height)
        .filter(|_| u16::try_from(info.width).is_ok() && u16::try_from(info.height).is_ok())
        .and_then(|pixels| budget.checked_sub(pixels))
        .ok_or_else(|| RenderError::ResourceLimit {
            workstation: target,
            node: Some(node.clone()),
        })?;
    Ok(())
}
