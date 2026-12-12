//! Version one stores identity and a chosen view, never a rendered amount.
use cabochon_enfilade::{ObjectId, Payload, ProviderId, Token};
use cabochon_lapidary::{
    Emu,
    Point,
    Rect,
    Transform,
    scene::{LayerId, Node, NodeId, OpaqueOrigin, Scene, Subscene},
};
use cabochon_store::{Batch, Edit, Metadata, Project, fresh};
use serde::{Deserialize, Serialize};
/// Serialization error at the document boundary.
pub(super) use serde_json::Error as EncodingError;

use crate::DeskError;

/// Exercise identifiers are stable across both entry points.
pub(crate) fn source() -> Result<ObjectId, DeskError> { Ok(ObjectId::from_bytes([1; 16])?) }
/// Documents have their own histories, independent of currency edits.
pub(crate) fn document() -> Result<ObjectId, DeskError> { Ok(ObjectId::from_bytes([4; 16])?) }

/// A view follows the current committed head.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Placement {
    /// Semantic source, checked against the envelope.
    source: [u8; 16],
    /// Distinct from the source and the container.
    pub id: [u8; 16],
    /// Stable provider presentation key.
    pub view: String,
    /// Only current-head tracking is supported here.
    follow: Tracking,
}

#[derive(Serialize, Deserialize)]
/// Only the current committed value can be selected.
#[serde(rename_all = "lowercase")]
enum Tracking {
    /// Read the latest fully published revision.
    Head,
}

/// Retain an explicit read dependency on the selected source.
fn metadata() -> Result<Metadata, DeskError> {
    Ok(Metadata::new(1, b"currency-placement-v1", vec![source()?])?)
}

impl Placement {
    /// Treat an absent placement as the pre-insertion state only.
    pub fn load(project: &Project) -> Result<Option<Self>, DeskError> {
        let Some(head) = project.head(document()?) else {
            return Ok(None);
        };
        let payload = project
            .record(head)
            .and_then(|r| r.payload.as_ref())
            .ok_or(DeskError::Document)?;
        if payload.provider.as_ref() != "cabochon.document"
            || project.metadata(head) != Some(&metadata()?)
        {
            return Err(DeskError::Document);
        }
        let placement: Self =
            serde_json::from_slice(&payload.bytes).map_err(|_| DeskError::Document)?;
        if placement.source != source()?.to_bytes() || placement.id != [5; 16] {
            return Err(DeskError::Document);
        }
        Ok(Some(placement))
    }

    /// Insert once or change only the chosen presentation.
    pub fn select(project: &Project, view: &str, insert: bool) -> Result<Batch, DeskError> {
        let id = document()?;
        let target = source()?;
        let expected = project.head(target).ok_or(DeskError::Missing)?;
        let existing = Self::load(project)?;
        if existing.is_some() == insert {
            return Err(DeskError::Placement);
        }
        let placement = Self {
            source: target.to_bytes(),
            id: [5; 16],
            view: view.into(),
            follow: Tracking::Head,
        };
        let bytes = serde_json::to_vec(&placement)?.into();
        let edit = if let Some(parent) = project.head(id) {
            Edit::replace(id, parent, fresh()?, (metadata()?, bytes))
        } else {
            let provider =
                ProviderId::try_new("cabochon.document").map_err(|_| DeskError::Document)?;
            Edit::create(id, fresh()?, Payload { provider, bytes }, metadata()?)
        };
        Ok(Batch::new(vec![edit]).requiring(target, expected))
    }

    /// Place the exact provider page in the retained document.
    pub fn compose(&self, cell: Scene) -> Result<Scene, DeskError> {
        let margin = Emu::from(12 * 9525);
        let extent = Point {
            x: Emu::from(384 * 9525),
            y: Emu::from(72 * 9525),
        };
        let mut page =
            Scene::blank(Rect::new(Point::ORIGIN, extent).map_err(|_| DeskError::Document)?);
        page.root.children.push(Node::Subscene(Subscene {
            id: NodeId(1),
            layer: LayerId(0),
            origin: OpaqueOrigin(self.id.to_vec()),
            transform: Transform {
                tx: margin,
                ty: margin,
                ..Transform::IDENTITY
            },
            clip: None,
            scene: cell.into(),
        }));
        Ok(page)
    }
}
