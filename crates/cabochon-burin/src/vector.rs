//! Prepare portable single-page documents without invoking a spooler.

use cabochon_lapidary::{
    Rect,
    ResolvedScene,
    scene::{ColourIntent, OutputIntent, PrintIntent},
};

use crate::{RenderError, Workstation, WorkstationKind, backend::krilla as pdf, observe::observe};

/// Tagged output from a resolved display, document or print scene.
#[derive(Default, Debug)]
pub struct PdfWorkstation;

impl Workstation for PdfWorkstation {
    type Request = ();
    type Output = Vec<u8>;
    fn render(&self, scene: &ResolvedScene, (): &()) -> Result<Self::Output, RenderError> {
        observe(WorkstationKind::Pdf, || {
            pdf::render(scene, WorkstationKind::Pdf)
        })
    }
}

/// Transportable print job. The host chooses a printer and submits it.
#[derive(Debug, Eq, PartialEq)]
pub struct PrintTicket {
    /// Original physical page including its origin.
    pub media: Rect,
    /// Finishing boxes in the same coordinate space.
    pub finishing: PrintIntent,
    /// Requested gamut mapping.
    pub colour: ColourIntent,
    /// Single page with an sRGB output intent.
    pub pdf: Vec<u8>,
}

/// Requires a scene resolved explicitly for printing, including layer policy.
#[derive(Default, Debug)]
pub struct PrintWorkstation;

impl Workstation for PrintWorkstation {
    type Request = ();
    type Output = PrintTicket;
    fn render(&self, scene: &ResolvedScene, (): &()) -> Result<Self::Output, RenderError> {
        let target = WorkstationKind::Print;
        observe(target, || {
            let OutputIntent::Print(finishing) = scene.intent() else {
                return Err(RenderError::UnsupportedFeature {
                    workstation: target,
                    node: cabochon_lapidary::NodePath::default(),
                });
            };
            Ok(PrintTicket {
                media: scene.media(),
                finishing,
                colour: scene.colour(),
                pdf: pdf::render(scene, target)?,
            })
        })
    }
}
