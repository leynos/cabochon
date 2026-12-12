//! Render a single accepted snapshot before publishing any artefact.

mod publish;
mod wire;
use cabochon_burin::{
    AccessibilityWorkstation,
    ClipboardWorkstation,
    HitMapWorkstation,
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
    TextLayout,
    resolve,
    scene::{OutputIntent, PrintIntent, Scene},
};
use camino::Utf8Path;

use crate::Error;

/// Fixed names ensure all effects stay under the staging capability.
type Files = Vec<(&'static str, Vec<u8>)>;

/// The print job is full bleed on the physical document sheet.
pub(crate) fn print(scene: &Scene, layout: &dyn TextLayout) -> Result<Vec<u8>, Error> {
    let media = scene.page.media;
    let mut page = scene.clone();
    page.output_intent = OutputIntent::Print(PrintIntent {
        trim: media,
        bleed: media,
    });
    Ok(PrintWorkstation.render(&resolve(&page, layout)?, &())?.pdf)
}

/// Use the published document, independent of current focus and shell scale.
pub(crate) fn export(
    snapshot: &cabochon_clerestory::DocumentSnapshot,
    layout: &dyn TextLayout,
    out: &Utf8Path,
    force: bool,
) -> Result<(), Error> {
    let scene = snapshot.scene.as_ref();
    let resolved = resolve(scene, layout)?;
    let scale = Scale120::new(120).ok_or("invalid scale")?;
    let mapping = DeviceMapping {
        origin: Point::ORIGIN,
        scale,
    };
    let pixels = mapping.snap_out(resolved.media());
    let request = RasterRequest {
        mapping,
        width: u16::try_from(pixels.right)?,
        height: u16::try_from(pixels.bottom)?,
    };
    let clipboard = ClipboardWorkstation.render(&resolved, &scale)?;
    let files = vec![
        ("content.pdf", PdfWorkstation.render(&resolved, &())?),
        ("content-print.pdf", print(scene, layout)?),
        (
            "content.png",
            RasterWorkstation.render(&resolved, &request)?,
        ),
        (
            "thumbnail.png",
            ThumbnailWorkstation.render(&resolved, &192)?,
        ),
        (
            "accessibility.json",
            wire::accessible(
                &AccessibilityWorkstation.render(&resolved, &())?,
                snapshot,
                &resolved,
            )?,
        ),
        (
            "hit-map.json",
            HitMapWorkstation.render(&resolved, &request)?.geometry,
        ),
        ("clipboard/content.png", clipboard.png),
        ("clipboard/content.pdf", clipboard.pdf),
        ("clipboard/geometry.json", clipboard.geometry),
        ("export.json", wire::manifest(&resolved, &request)?),
    ];
    publish::write(out, force, files)
}
