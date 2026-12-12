//! Private, versioned export evidence. No object or authority is involved.

use std::collections::BTreeSet;

use cabochon_burin::RasterRequest;
use cabochon_lapidary::{Content, ResolvedScene};
use serde::Serialize;

/// Only record faces actually used for shaping, in registration order.
#[derive(Serialize)]
struct Face {
    /// Registration key.
    key: u32,
    /// Local family or application fallback identifier.
    family: &'static str,
    /// Glyphs drawn using this face.
    glyphs: usize,
}

/// One document snapshot in a substrate-only application.
#[derive(Serialize)]
struct Manifest {
    /// Export format version.
    version: u8,
    /// Window-independent page in reference pixels.
    pixels: [u16; 2],
    /// Face usage.
    fonts: Vec<Face>,
    /// Non-primary faces.
    fallbacks: Vec<u32>,
    /// Scene node ordinals, independent of application object identifiers.
    nodes: BTreeSet<u32>,
    /// Activation regions.
    hits: Vec<u32>,
    /// The reference application has no Enfilade identities.
    semantic_identity: bool,
    /// Print profile.
    print: &'static str,
}

/// Extract font evidence from actual placed glyphs.
pub(super) fn manifest(
    scene: &ResolvedScene,
    request: &RasterRequest,
) -> Result<Vec<u8>, serde_json::Error> {
    let mut fonts = Vec::new();
    let mut fallbacks = Vec::new();
    for key in scene.fonts().keys() {
        let glyphs = scene
            .items()
            .iter()
            .filter_map(|item| match &item.content {
                Content::Text(_, run) => Some(run.glyphs.iter()),
                _ => None,
            })
            .flatten()
            .filter(|glyph| glyph.font == *key)
            .count();
        if key.0 != 0 {
            fallbacks.push(key.0);
        }
        let family = crate::fonts::FACES
            .get(key.0 as usize)
            .map_or("system", |face| face.0);
        fonts.push(Face {
            key: key.0,
            family,
            glyphs,
        });
    }
    let mut nodes: BTreeSet<_> = scene
        .items()
        .iter()
        .flat_map(|i| i.path.nodes.iter().map(|n| n.0))
        .collect();
    let hits: Vec<_> = scene.hits().iter().map(|hit| hit.target.region.0).collect();
    nodes.extend(hits.iter().copied());
    serde_json::to_vec_pretty(&Manifest {
        version: 1,
        pixels: [request.width, request.height],
        fonts,
        fallbacks,
        nodes,
        hits,
        semantic_identity: false,
        print: "PDF/A-2b",
    })
}

/// Attach the control identities in the same declaration order as hit regions.
pub(super) fn accessible(
    bytes: &[u8],
    snapshot: &cabochon_clerestory::DocumentSnapshot,
    scene: &ResolvedScene,
) -> Result<Vec<u8>, crate::Error> {
    use cabochon_clerestory::Role;
    let mut raw: serde_json::Value = serde_json::from_slice(bytes)?;
    let mut controls = Vec::new();
    let mut regions = scene.hits().iter();
    let mut stack = vec![&snapshot.controls];
    while let Some(node) = stack.pop() {
        stack.extend(node.children.iter().rev());
        if !matches!(node.role, Role::Button | Role::TextInput) {
            continue;
        }
        let region = regions
            .next()
            .ok_or("missing control region")?
            .target
            .region
            .0;
        let b = node.bounds.ok_or("unplaced control")?;
        controls.push(serde_json::json!({
            "name":node.name,"role":format!("{:?}",node.role),"enabled":node.enabled,
            "focused":node.focused,"region":region,
            "bounds":[[b.min().x.to_emu(),b.min().y.to_emu()],[b.max().x.to_emu(),b.max().y.to_emu()]]
        }));
    }
    raw.as_object_mut()
        .ok_or("expected accessibility object")?
        .insert("controls".into(), controls.into());
    Ok(serde_json::to_vec(&raw)?)
}
