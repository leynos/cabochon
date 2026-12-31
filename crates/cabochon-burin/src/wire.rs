//! Versioned semantic projections. Keep serialization separate from scene policy.

use bytebudget::{ByteBudget, ByteCount};
use cabochon_lapidary::{
    AccessibilityNode,
    NodePath,
    Point,
    Rect,
    ResolvedHit,
    scene::{FillRule, SemanticRole},
};
use serde::Serialize;

use crate::{RenderError, WorkstationKind};

/// Encode exact integral coordinates in English Metric Units.
const fn point(p: Point) -> [i64; 2] { [p.x.to_emu(), p.y.to_emu()] }

/// The second point is the exclusive far corner.
const fn rect(r: Rect) -> [[i64; 2]; 2] { [point(r.min()), point(r.max())] }

/// Distinguish equal local identifiers in embedded documents.
#[derive(Serialize)]
struct Path<'a> {
    /// Placement chain from root to leaf.
    nodes: Vec<u32>,
    /// Opaque provenance is data, never an access token.
    origins: Vec<&'a [u8]>,
}

impl<'a> From<&'a NodePath> for Path<'a> {
    fn from(path: &'a NodePath) -> Self {
        Self {
            nodes: path.nodes.iter().map(|node| node.0).collect(),
            origins: path
                .origins
                .iter()
                .map(|origin| origin.0.as_slice())
                .collect(),
        }
    }
}

/// Accessible name and role plus the ordered semantic descendants.
#[derive(Serialize)]
struct Accessible<'a> {
    /// Placement in the retained scene.
    path: Path<'a>,
    /// Stable role spelling.
    role: &'static str,
    /// Logical text, including direction controls.
    label: &'a str,
    /// Scene-space bounds when the node has ink.
    bounds: Option<[[i64; 2]; 2]>,
    /// Descendants in reading order.
    children: Vec<Self>,
}

impl<'a> From<&'a AccessibilityNode> for Accessible<'a> {
    fn from(node: &'a AccessibilityNode) -> Self {
        let role = match node.annotation.role {
            SemanticRole::Group => "group",
            SemanticRole::Text => "text",
            SemanticRole::Heading => "heading",
            SemanticRole::Link => "link",
            SemanticRole::Figure => "figure",
        };
        Self {
            path: (&node.path).into(),
            role,
            label: &node.annotation.label,
            bounds: node.bounds.map(rect),
            children: node.children.iter().map(Self::from).collect(),
        }
    }
}

/// All closed contours and restrictions necessary to replay a hit.
#[derive(Serialize)]
struct HitRecord<'a> {
    /// Placement containing the region.
    path: Path<'a>,
    /// Author-assigned local region.
    region: u32,
    /// Winding convention.
    rule: &'static str,
    /// Each contour is implicitly closed.
    contours: Vec<Vec<[i64; 2]>>,
    /// Media clip.
    page: [[i64; 2]; 2],
    /// Mapped quadrilaterals in ancestor order.
    clips: Vec<[[i64; 2]; 4]>,
}

impl<'a> From<&'a ResolvedHit> for HitRecord<'a> {
    fn from(hit: &'a ResolvedHit) -> Self {
        Self {
            path: (&hit.target.path).into(),
            region: hit.target.region.0,
            rule: match hit.contours.rule {
                FillRule::NonZero => "nonzero",
                FillRule::EvenOdd => "even-odd",
            },
            contours: hit
                .contours
                .paths
                .iter()
                .map(|path| path.iter().copied().map(point).collect())
                .collect(),
            page: rect(hit.clip.page),
            clips: hit
                .clip
                .polygons
                .iter()
                .map(|corners| corners.map(point))
                .collect(),
        }
    }
}

/// Wire version applies to all semantic output types.
#[derive(Serialize)]
struct Document<T> {
    /// Incompatible changes increment the schema version.
    version: u8,
    /// Geometry is always expressed in physical units.
    units: &'static str,
    /// Payload chosen by the output adapter.
    contents: T,
}

/// Limit serialized bytes separately from the size of the retained scene.
struct Buffer {
    /// Output materialized so far.
    bytes: Vec<u8>,
    /// Committed byte charges.
    budget: ByteBudget,
}

impl std::io::Write for Buffer {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        let count = ByteCount::try_from(data.len()).map_err(std::io::Error::other)?;
        self.budget
            .try_reserve(count)
            .map_err(std::io::Error::other)?;
        self.bytes.extend_from_slice(data);
        Ok(data.len())
    }
    fn flush(&mut self) -> std::io::Result<()> { Ok(()) }
}

/// Keep serializer diagnostics out of public errors and telemetry.
fn encode<T: Serialize>(contents: T, workstation: WorkstationKind) -> Result<Vec<u8>, RenderError> {
    let mut output = Buffer {
        bytes: Vec::new(),
        budget: ByteBudget::new(ByteCount::new(16 * 1024 * 1024)),
    };
    let document = Document {
        version: 1,
        units: "emu",
        contents,
    };
    serde_json::to_writer(&mut output, &document).map_err(|error| {
        if error.is_io() {
            RenderError::ResourceLimit {
                workstation,
                node: None,
            }
        } else {
            RenderError::Backend {
                workstation,
                node: None,
            }
        }
    })?;
    Ok(output.bytes)
}

/// Serialize logical order independently of glyph order.
pub(crate) fn accessible(nodes: &[AccessibilityNode]) -> Result<Vec<u8>, RenderError> {
    encode(
        nodes.iter().map(Accessible::from).collect::<Vec<_>>(),
        WorkstationKind::Accessibility,
    )
}

/// The ordinal of each hit record is its raster identifier minus one.
pub(crate) fn regions(hits: &[ResolvedHit]) -> Result<Vec<u8>, RenderError> {
    encode(
        hits.iter().map(HitRecord::from).collect::<Vec<_>>(),
        WorkstationKind::HitMap,
    )
}

/// Preserve exact page geometry regardless of the rounded preview size.
pub(crate) fn geometry(bounds: Rect) -> Result<Vec<u8>, RenderError> {
    encode(rect(bounds), WorkstationKind::Clipboard)
}

#[cfg(test)]
mod tests {
    //! Charge the actual writer and inspect the bytes after a rejected write.
    use std::io::Write;

    use super::{Buffer, ByteBudget, ByteCount};

    #[rstest::rstest]
    fn overflow_does_not_append() {
        let mut output = Buffer {
            bytes: Vec::new(),
            budget: ByteBudget::new(ByteCount::new(3)),
        };
        output.write_all(b"ab").expect("first charge");
        assert!(output.write_all(b"cd").is_err(), "excess bytes accepted");
        output.write_all(b"e").expect("remaining capacity");
        output.flush().expect("flush");
        assert_eq!(output.bytes, b"abe", "failed charge altered bytes");
    }

    #[rstest::rstest]
    fn output_budget_includes_the_envelope() {
        let result = super::encode(
            "a".repeat(16 * 1024 * 1024),
            super::WorkstationKind::Accessibility,
        );
        assert!(
            matches!(
                result,
                Err(super::RenderError::ResourceLimit { node: None, .. })
            ),
            "envelope bytes uncharged"
        );
    }

    #[rstest::rstest]
    fn invalid_json_keys_are_not_budget_failures() {
        let map = std::collections::BTreeMap::from([((1, 2), 3)]);
        let result = super::encode(map, super::WorkstationKind::HitMap);
        assert!(
            matches!(result, Err(super::RenderError::Backend { node: None, .. })),
            "unexpected serializer failure class"
        );
    }
}
