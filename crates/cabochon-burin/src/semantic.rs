//! Semantic and clipboard projections of the same resolved page.

use cabochon_lapidary::{DeviceMapping, DevicePoint, ResolvedScene, Scale120};

use crate::{
    RasterRequest,
    RenderError,
    Workstation,
    WorkstationKind,
    backend::vello,
    image::PIXELS,
    wire,
};

/// Serialize the resolved accessibility tree without reconstructing labels.
#[derive(Default, Debug)]
pub struct AccessibilityWorkstation;

impl Workstation for AccessibilityWorkstation {
    type Output = Vec<u8>;
    type Request = ();
    fn render(&self, scene: &ResolvedScene, (): &()) -> Result<Vec<u8>, RenderError> {
        crate::observe::observe(WorkstationKind::Accessibility, || {
            wire::accessible(scene.accessibility_nodes())
        })
    }
}

/// Geometry and a row-major pick buffer for one viewport.
#[derive(Debug, PartialEq, Eq)]
pub struct HitMap {
    /// Versioned contours, clip and placement paths in painting order.
    pub geometry: Vec<u8>,
    /// Zero means background. All other entries are one-based geometry indices.
    pub identifiers: Vec<u32>,
}

/// Sample the physical hit polygons at integer device coordinates.
#[derive(Default, Debug)]
pub struct HitMapWorkstation;

/// Bound even a tiny viewport containing complex nested hit geometry.
fn check_work(scene: &ResolvedScene, request: &RasterRequest) -> Result<(), RenderError> {
    let count = u32::from(request.width) * u32::from(request.height);
    let mut cost = 0usize;
    for hit in scene.hits() {
        let edges: usize = hit.contours.paths.iter().map(Vec::len).sum();
        cost = cost.saturating_add(1 + edges + 4 * hit.clip.polygons.len());
    }
    if !(1..=PIXELS).contains(&count) || cost.saturating_mul(count as usize) > 67_108_864 {
        return Err(RenderError::ResourceLimit {
            workstation: WorkstationKind::HitMap,
            node: None,
        });
    }
    Ok(())
}

impl Workstation for HitMapWorkstation {
    type Request = RasterRequest;
    type Output = HitMap;
    fn render(
        &self,
        scene: &ResolvedScene,
        request: &RasterRequest,
    ) -> Result<HitMap, RenderError> {
        crate::observe::observe(WorkstationKind::HitMap, || hit_map(scene, request))
    }
}

/// Sample each device pixel only after bounding the total intersection work.
fn hit_map(scene: &ResolvedScene, request: &RasterRequest) -> Result<HitMap, RenderError> {
    check_work(scene, request)?;
    let mut identifiers =
        Vec::with_capacity(usize::from(request.width) * usize::from(request.height));
    for y in 0..request.height {
        for x in 0..request.width {
            let point = DevicePoint::from_pixels(i64::from(x), i64::from(y));
            identifiers.push(pick(scene, request.mapping, point)?);
        }
    }
    Ok(HitMap {
        geometry: wire::regions(scene.hits())?,
        identifiers,
    })
}

/// Reverse painting order gives the same precedence as pointer dispatch.
fn pick(
    scene: &ResolvedScene,
    mapping: DeviceMapping,
    point: DevicePoint,
) -> Result<u32, RenderError> {
    let failure = || RenderError::ResourceLimit {
        workstation: WorkstationKind::HitMap,
        node: None,
    };
    let p = mapping.device_to_scene(point).map_err(|_| failure())?;
    let index = scene
        .hits()
        .iter()
        .rposition(|hit| hit.clip.contains(p) && hit.contours.contains(p));
    u32::try_from(index.map_or(0, |i| i + 1)).map_err(|_| failure())
}

/// Exact page geometry and a lossless preview for host clipboard negotiation.
#[derive(Debug, Eq, PartialEq)]
pub struct ClipboardPayload {
    /// Versioned physical media box.
    pub geometry: Vec<u8>,
    /// Full page at the requested device scale.
    pub png: Vec<u8>,
    /// Tagged vector alternative.
    pub pdf: Vec<u8>,
}

/// Prepare data without publishing to the system clipboard.
#[derive(Default, Debug)]
pub struct ClipboardWorkstation;

impl Workstation for ClipboardWorkstation {
    type Request = Scale120;
    type Output = ClipboardPayload;
    fn render(
        &self,
        scene: &ResolvedScene,
        scale: &Scale120,
    ) -> Result<ClipboardPayload, RenderError> {
        crate::observe::observe(WorkstationKind::Clipboard, || {
            let mapping = DeviceMapping {
                origin: scene.media().min(),
                scale: *scale,
            };
            let area = mapping.snap_out(scene.media());
            let dimension = |n| {
                u16::try_from(n).map_err(|_| RenderError::ResourceLimit {
                    workstation: WorkstationKind::Clipboard,
                    node: None,
                })
            };
            let view = RasterRequest {
                mapping,
                width: dimension(area.right)?,
                height: dimension(area.bottom)?,
            };
            let png = vello::render(scene, view, WorkstationKind::Clipboard)?.encode()?;
            Ok(ClipboardPayload {
                geometry: wire::geometry(scene.media())?,
                png,
                pdf: crate::backend::krilla::render(scene, WorkstationKind::Clipboard)?,
            })
        })
    }
}
