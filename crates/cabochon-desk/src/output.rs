//! Render a selected artefact from the same retained page as the inspector.
use cabochon_burin::{
    AccessibilityWorkstation,
    ClipboardWorkstation,
    HitMapWorkstation,
    ParleyTextLayout,
    PdfWorkstation,
    PrintWorkstation,
    RasterRequest,
    RasterWorkstation,
    ThumbnailWorkstation,
    Workstation,
};
use cabochon_lapidary::{
    DeviceMapping,
    Point,
    Scale120,
    resolve,
    scene::{OutputIntent, PrintIntent},
};
use clap::ValueEnum;

use crate::{DeskError, Failure, project::Page};

/// Select one output per request. Publish only after rendering completes.
#[derive(Clone, Copy, ValueEnum)]
pub(super) enum Output {
    /// Tagged PDF.
    Pdf,
    /// Hard-copy PDF with physical page boxes.
    Print,
    /// Full-size image.
    Raster,
    /// Reduced preview.
    Thumbnail,
    /// Physical clipboard page geometry.
    Clipboard,
    /// Accessible text, provenance and role geometry.
    Accessibility,
    /// Physical hit path, clip and placement provenance.
    Hits,
}

/// Project the immutable document before any output reaches the caller.
pub(super) fn render(page: &Page, device: Output) -> Result<Vec<u8>, Failure> {
    let mut source = page.scene.as_deref().ok_or(DeskError::Missing)?.clone();
    let media = source.page.media;
    if matches!(device, Output::Print) {
        source.output_intent = OutputIntent::Print(PrintIntent {
            trim: media,
            bleed: media,
        });
    }
    let layout = ParleyTextLayout::new(vec![cabochon_fonts::LATIN.into()])?;
    let snapshot = resolve(&source, &layout)?;
    let scale = Scale120::new(120).ok_or("scale")?;
    let mapping = DeviceMapping {
        origin: Point::ORIGIN,
        scale,
    };
    let area = mapping.snap_out(media);
    let request = RasterRequest {
        mapping,
        width: u16::try_from(area.right)?,
        height: u16::try_from(area.bottom)?,
    };
    Ok(match device {
        Output::Pdf => PdfWorkstation.render(&snapshot, &())?,
        Output::Print => PrintWorkstation.render(&snapshot, &())?.pdf,
        Output::Raster => RasterWorkstation.render(&snapshot, &request)?,
        Output::Thumbnail => ThumbnailWorkstation.render(&snapshot, &192)?,
        Output::Clipboard => ClipboardWorkstation.render(&snapshot, &scale)?.geometry,
        Output::Accessibility => AccessibilityWorkstation.render(&snapshot, &())?,
        Output::Hits => HitMapWorkstation.render(&snapshot, &request)?.geometry,
    })
}
