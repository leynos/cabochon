//! Retained scene trees. Identifiers and resource references are local to a page.

use std::{collections::BTreeMap, sync::Arc};

use crate::{Rect, Transform};

mod content;
mod validate;

pub use content::{
    Colour,
    FontRequest,
    HitRegion,
    HitRegionId,
    ImageId,
    ImageNode,
    ImageResource,
    LanguageTag,
    LineCap,
    LineJoin,
    Paint,
    Path,
    Segment,
    Shape,
    Size,
    Stroke,
    TextDirection,
    TextNode,
    TextRun,
};
pub use validate::SceneError;

pub use crate::kernel::hit::FillRule;

/// Stable identity within one scene, including the root group.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct NodeId(pub u32);

/// Identifies one visibility and printing policy.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct LayerId(pub u32);

/// Independent screen and hard-copy controls.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LayerSpec {
    /// Reference used by nodes.
    pub id: LayerId,
    /// User-visible name.
    pub name: String,
    /// Include on screen.
    pub visible: bool,
    /// Include on paper.
    pub printable: bool,
}

/// Accessibility semantics for a labelled group or run.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SemanticRole {
    /// Container for related descendants.
    Group,
    /// Readable content.
    Text,
    /// Section title.
    Heading,
    /// Navigation target.
    Link,
    /// Non-textual illustration.
    Figure,
}

/// Accessible name and purpose.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Annotation {
    /// Purpose exposed to assistive technology.
    pub role: SemanticRole,
    /// Accessible name.
    pub label: String,
}

/// Ordered children in one local coordinate system.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Group {
    /// Local identity.
    pub id: NodeId,
    /// Policy applied to the entire subtree.
    pub layer: LayerId,
    /// Local to parent mapping.
    pub transform: Transform,
    /// Restrict descendants in local space.
    pub clip: Option<Rect>,
    /// Optional accessible grouping.
    pub annotation: Option<Annotation>,
    /// Back to front painting order.
    pub children: Vec<Node>,
}

impl Group {
    /// Start with no clip or children, as in [`Scene::blank`].
    ///
    /// # Parameters
    ///
    /// - `id`: The group's identity, unique within its scene.
    /// - `layer`: The visibility policy for the entire subtree.
    ///
    /// # Returns
    ///
    /// An empty group with the identity transform and no clip or annotation.
    #[must_use]
    pub const fn new(id: NodeId, layer: LayerId) -> Self {
        Self {
            id,
            layer,
            transform: Transform::IDENTITY,
            clip: None,
            annotation: None,
            children: Vec::new(),
        }
    }
}

/// Integrator-supplied provenance, at most 64 bytes, with no routing semantics.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OpaqueOrigin(pub Vec<u8>);

/// Reusable content with its own namespace and resources.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Subscene {
    /// Instance identity in the enclosing page.
    pub id: NodeId,
    /// Enclosing visibility policy.
    pub layer: LayerId,
    /// Opaque provenance supplied by the embedding application.
    pub origin: OpaqueOrigin,
    /// Embedded to parent mapping.
    pub transform: Transform,
    /// Optional embedded-space crop.
    pub clip: Option<Rect>,
    /// Shared source, expanded independently at each instance.
    pub scene: Arc<Scene>,
}

/// One retained item.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Node {
    /// Ordered subtree.
    Group(Group),
    /// Painted outline.
    Shape(Shape),
    /// Unshaped run.
    Text(TextNode),
    /// Placed raster.
    Image(ImageNode),
    /// Interactive area.
    HitRegion(HitRegion),
    /// Independently authored page.
    Subscene(Subscene),
}

impl Node {
    /// Visibility policy for this placement in its enclosing scene.
    pub(crate) const fn layer(&self) -> LayerId {
        match self {
            Self::Group(group) => group.layer,
            Self::Subscene(child) => child.layer,
            Self::Shape(shape) => shape.layer,
            Self::Image(image) => image.layer,
            Self::Text(text) => text.layer,
            Self::HitRegion(region) => region.layer,
        }
    }
}

/// Physical page extent.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PageGeometry {
    /// Full media box.
    pub media: Rect,
}

/// Finishing boxes in page coordinates.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PrintIntent {
    /// Finished page.
    pub trim: Rect,
    /// Area printed before trimming.
    pub bleed: Rect,
}

/// Target selected by the author.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OutputIntent {
    /// Interactive display.
    Screen,
    /// Portable document.
    Document,
    /// Physical output with finishing boxes.
    Print(PrintIntent),
}

/// Requested gamut mapping.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ColourIntent {
    /// Match in-gamut colours relative to destination white.
    RelativeColorimetric,
    /// Preserve visual relationships across the gamut.
    Perceptual,
}

/// Encoded resources shared by placements within one scene.
pub type ImageStore = BTreeMap<ImageId, ImageResource>;

/// Device-independent page ready for validation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Scene {
    /// Physical bounds.
    pub page: PageGeometry,
    /// Intended destination.
    pub output_intent: OutputIntent,
    /// Gamut mapping policy.
    pub colour_intent: ColourIntent,
    /// Available visibility policies.
    pub layers: Vec<LayerSpec>,
    /// Root of the painting order.
    pub root: Group,
    /// Local raster resources.
    pub images: ImageStore,
}

impl Scene {
    /// Start with a printable, visible layer and root, both numbered zero.
    ///
    /// # Parameters
    ///
    /// - `media`: The physical page extent.
    ///
    /// # Returns
    ///
    /// An empty screen page with relative colorimetric intent and no images.
    ///
    /// # Examples
    ///
    /// ```
    /// use cabochon_lapidary::{Emu, Point, Rect, scene::Scene};
    /// let side = Emu::from_inches(1)?;
    /// let page = Rect::new(Point::ORIGIN, Point { x: side, y: side })?;
    /// Scene::blank(page).validate()?;
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn blank(media: Rect) -> Self {
        Self {
            page: PageGeometry { media },
            output_intent: OutputIntent::Screen,
            colour_intent: ColourIntent::RelativeColorimetric,
            layers: vec![LayerSpec {
                id: LayerId(0),
                name: "Default".into(),
                visible: true,
                printable: true,
            }],
            root: Group::new(NodeId(0), LayerId(0)),
            images: ImageStore::new(),
        }
    }
}
