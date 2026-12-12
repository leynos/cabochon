//! Preserve painting order and separate embedded resource namespaces.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::{
    Bounds,
    Error,
    Page,
    Pair,
    bounds,
    content::{Label, Paint, Path, Run},
    model,
    pair,
    point,
    rect,
};
use crate::{
    Fixed16,
    Transform,
    scene::{LayerId, NodeId},
};

/// Row-major 16.16 coefficients and exact translation.
#[derive(Serialize, Deserialize)]
struct Matrix([i32; 4], Pair);

impl From<Transform> for Matrix {
    fn from(t: Transform) -> Self {
        Self(
            [t.xx, t.xy, t.yx, t.yy].map(Fixed16::to_bits),
            [t.tx.to_emu(), t.ty.to_emu()],
        )
    }
}

impl TryFrom<Matrix> for Transform {
    type Error = Error;
    fn try_from(m: Matrix) -> Result<Self, Error> {
        let [xx, xy, yx, yy] = m.0.map(Fixed16::from_bits);
        let translation = point(m.1)?;
        Ok(Self {
            xx,
            xy,
            yx,
            yy,
            tx: translation.x,
            ty: translation.y,
        })
    }
}

/// Group and its descendants.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Group {
    /// Identity within this page.
    id: u32,
    /// Visibility policy.
    layer: u32,
    /// Mapping into the parent.
    transform: Matrix,
    /// Optional crop.
    clip: Option<Bounds>,
    /// Accessible metadata.
    annotation: Option<Label>,
    /// Painting order.
    children: Vec<Item>,
}

/// Leaf records start with their node and layer identifiers.
#[derive(Serialize, Deserialize)]
enum Item {
    /// Nested local coordinate system.
    Group(Group),
    /// Painted path.
    Shape(u32, u32, Path, Paint),
    /// Baseline origin, logical content and optional annotation.
    Text(PlacedRun),
    /// Image identifier and destination.
    Image(u32, u32, u32, Bounds),
    /// Interaction token and geometry.
    HitRegion(u32, u32, u32, Path),
    /// Origin octets, placement, optional crop and embedded page.
    Subscene(Embedding),
}

impl From<&model::Group> for Group {
    fn from(g: &model::Group) -> Self {
        Self {
            id: g.id.0,
            layer: g.layer.0,
            transform: g.transform.into(),
            clip: g.clip.map(bounds),
            annotation: g.annotation.as_ref().map(Label::from),
            children: g.children.iter().map(Item::from).collect(),
        }
    }
}

impl TryFrom<Group> for model::Group {
    type Error = Error;
    fn try_from(g: Group) -> Result<Self, Error> {
        Ok(Self {
            id: NodeId(g.id),
            layer: LayerId(g.layer),
            transform: g.transform.try_into()?,
            clip: g.clip.map(rect).transpose()?,
            annotation: g.annotation.map(Into::into),
            children: g
                .children
                .into_iter()
                .map(model::Node::try_from)
                .collect::<Result<_, _>>()?,
        })
    }
}

impl From<&model::Node> for Item {
    fn from(n: &model::Node) -> Self {
        use model::Node as N;
        match n {
            N::Group(g) => Self::Group(g.into()),
            N::Shape(s) => Self::Shape(s.id.0, s.layer.0, (&s.path).into(), s.paint.into()),
            N::Text(t) => Self::Text((
                t.id.0,
                t.layer.0,
                pair(t.origin),
                (&t.run).into(),
                t.annotation.as_ref().map(Label::from),
            )),
            N::Image(i) => Self::Image(i.id.0, i.layer.0, i.image.0, bounds(i.bounds)),
            N::HitRegion(h) => Self::HitRegion(h.id.0, h.layer.0, h.region.0, (&h.path).into()),
            N::Subscene(s) => Self::Subscene((
                s.id.0,
                s.layer.0,
                s.origin.0.clone(),
                s.transform.into(),
                s.clip.map(bounds),
                Box::new(Page::from(s.scene.as_ref())),
            )),
        }
    }
}

impl TryFrom<Item> for model::Node {
    type Error = Error;
    fn try_from(item: Item) -> Result<Self, Error> {
        Ok(match item {
            Item::Group(g) => Self::Group(g.try_into()?),
            Item::Shape(id, l, path, paint) => Self::Shape(model::Shape {
                id: NodeId(id),
                layer: LayerId(l),
                path: path.try_into()?,
                paint: paint.try_into()?,
            }),
            Item::Text(record) => Self::Text(record.try_into()?),
            Item::Image(id, l, image, b) => Self::Image(model::ImageNode {
                id: NodeId(id),
                layer: LayerId(l),
                image: model::ImageId(image),
                bounds: rect(b)?,
            }),
            Item::HitRegion(id, l, region, path) => Self::HitRegion(model::HitRegion {
                id: NodeId(id),
                layer: LayerId(l),
                region: model::HitRegionId(region),
                path: path.try_into()?,
            }),
            Item::Subscene(record) => Self::Subscene(record.try_into()?),
        })
    }
}

/// Positional version 1 fields for a text placement.
type PlacedRun = (u32, u32, Pair, Run, Option<Label>);

impl TryFrom<PlacedRun> for model::TextNode {
    type Error = Error;
    fn try_from((id, l, origin, run, annotation): PlacedRun) -> Result<Self, Error> {
        Ok(Self {
            id: NodeId(id),
            layer: LayerId(l),
            origin: point(origin)?,
            run: run.try_into()?,
            annotation: annotation.map(Into::into),
        })
    }
}

/// Positional version 1 fields for a subscene placement.
type Embedding = (u32, u32, Vec<u8>, Matrix, Option<Bounds>, Box<Page>);

impl TryFrom<Embedding> for model::Subscene {
    type Error = Error;
    fn try_from((id, l, origin, transform, clip, page): Embedding) -> Result<Self, Error> {
        Ok(Self {
            id: NodeId(id),
            layer: LayerId(l),
            origin: model::OpaqueOrigin(origin),
            transform: transform.try_into()?,
            clip: clip.map(rect).transpose()?,
            scene: Arc::new((*page).try_into()?),
        })
    }
}
