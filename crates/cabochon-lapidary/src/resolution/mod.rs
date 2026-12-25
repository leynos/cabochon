//! Compile a validated tree to immutable scene-space output and interaction data.

use std::{ops::Range, sync::Arc};

use crate::{
    FontSet,
    GeometryOutOfRange,
    Point,
    Rect,
    ShapedRun,
    TextLayout,
    TextLayoutError,
    Transform,
    kernel::hit::topmost,
    scene::{
        Annotation,
        ColourIntent,
        HitRegionId,
        ImageNode,
        ImageResource,
        NodeId,
        OpaqueOrigin,
        OutputIntent,
        Scene,
        SceneError,
        Shape,
        TextNode,
    },
};
mod bounds;
mod damage;
mod hit;
mod walk;
pub use damage::{Damage, damage};
pub use hit::{Clip, Contours, ResolvedHit};

/// Failed resolution never exposes a partial display list.
#[derive(Debug, Clone, Copy, Eq, PartialEq, thiserror::Error)]
pub enum ResolveError {
    /// References, dimensions or structural limits failed validation.
    #[error(transparent)]
    Invalid(#[from] SceneError),
    /// Composed coordinates or coefficients cannot be represented.
    #[error(transparent)]
    Geometry(#[from] GeometryOutOfRange),
    /// Text could not be shaped or retained.
    #[error(transparent)]
    TextLayout(#[from] TextLayoutError),
    /// Subdivision or resolved layout would exceed the work budget.
    #[error("resolution budget exhausted")]
    Limit,
}

/// Namespace of a node, including all enclosing group and placement identifiers.
#[derive(Clone, Debug, Eq, PartialEq, Default)]
pub struct NodePath {
    /// Root-to-leaf path.
    pub nodes: Vec<NodeId>,
    /// Opaque provenance of embedded ancestors, outermost first.
    pub origins: Vec<OpaqueOrigin>,
}

impl NodePath {
    /// Extend an immutable parent path for a new sibling.
    fn child(&self, id: NodeId) -> Self {
        let mut next = self.clone();
        next.nodes.push(id);
        next
    }
}

/// Retained local-space content with all external resources resolved.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Content {
    /// Original Bézier control points and paint.
    Shape(Shape),
    /// Logical text and physical glyphs relative to the baseline.
    Text(TextNode, ShapedRun),
    /// Local destination and immutable encoded raster.
    Image(ImageNode, Arc<ImageResource>),
}

/// One visible paint operation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ResolvedItem {
    /// False if this placement or any enclosing layer excludes print.
    pub printable: bool,
    /// Placement-specific identity.
    pub path: NodePath,
    /// Local to scene mapping.
    pub transform: Transform,
    /// Ancestor and page restrictions.
    pub clip: Clip,
    /// Conservative pre-clip ink extent, absent for empty geometry.
    pub bounds: Option<Rect>,
    /// Authoritative painting data.
    pub content: Content,
}

/// A group occupies a contiguous half-open range in paint order.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GroupSpan {
    /// Path of the enclosing group.
    pub path: NodePath,
    /// Paint indices below this group.
    pub items: Range<usize>,
    /// Union of the descendants' bounds.
    pub bounds: Option<Rect>,
}

/// One accessible group or run, ordered like the display list.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AccessibilityNode {
    /// Corresponding scene identity.
    pub path: NodePath,
    /// Name and role, including text defaults.
    pub annotation: Annotation,
    /// Matching resolved extent.
    pub bounds: Option<Rect>,
    /// Nearest annotated descendants.
    pub children: Vec<Self>,
}

/// Top-level accessible objects.
pub type AccessibilityNodes = Vec<AccessibilityNode>;

/// An interaction token together with its placement namespace.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HitPath {
    /// Path to the region.
    pub path: NodePath,
    /// Local token given to the author.
    pub region: HitRegionId,
}

/// Snapshot shared by display, export and interaction.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ResolvedScene {
    /// Physical page box.
    media: Rect,
    /// Root destination policy.
    intent: OutputIntent,
    /// Gamut mapping policy.
    colour: ColourIntent,
    /// Ordered operations.
    items: Vec<ResolvedItem>,
    /// Nested paint ranges.
    groups: Vec<GroupSpan>,
    /// Back-to-front interaction geometry.
    hits: Vec<ResolvedHit>,
    /// Retained glyph resources.
    fonts: FontSet,
    /// Accessible roots accumulated in paint order.
    accessible: AccessibilityNodes,
}

impl ResolvedScene {
    /// Original physical page extent.
    ///
    /// # Returns
    ///
    /// The media box in scene coordinates.
    #[must_use]
    pub const fn media(&self) -> Rect { self.media }
    /// Requested destination.
    ///
    /// # Returns
    ///
    /// The destination, with finishing boxes for print.
    #[must_use]
    pub const fn intent(&self) -> OutputIntent { self.intent }
    /// Requested gamut mapping.
    ///
    /// # Returns
    ///
    /// The gamut mapping policy for the page.
    #[must_use]
    pub const fn colour(&self) -> ColourIntent { self.colour }
    /// Back-to-front paint list.
    ///
    /// # Returns
    ///
    /// The visible paint operations, backmost first.
    #[must_use]
    pub fn items(&self) -> &[ResolvedItem] { &self.items }
    /// Groups in opening order.
    ///
    /// # Returns
    ///
    /// The paint range and bounds of each group.
    #[must_use]
    pub fn groups(&self) -> &[GroupSpan] { &self.groups }
    /// Hit regions in painting order.
    ///
    /// # Returns
    ///
    /// The interaction regions, backmost first.
    #[must_use]
    pub fn hits(&self) -> &[ResolvedHit] { &self.hits }
    /// Retained face data for glyph playback.
    ///
    /// # Returns
    ///
    /// The faces that the resolved glyphs name, by key.
    #[must_use]
    pub const fn fonts(&self) -> &FontSet { &self.fonts }
    /// Accessible tree in logical painting order.
    ///
    /// # Returns
    ///
    /// The top-level accessible objects with their descendants.
    #[must_use]
    pub const fn accessibility_nodes(&self) -> &AccessibilityNodes { &self.accessible }
    /// Frontmost target, for example when delivering a click.
    ///
    /// # Parameters
    ///
    /// - `p`: The position in scene coordinates.
    ///
    /// # Returns
    ///
    /// The region painted last at the point, or `None` if no region covers it.
    ///
    /// # Examples
    ///
    /// ```
    /// use cabochon_lapidary::{scene::*, *};
    /// # struct NoText;
    /// # impl TextLayout for NoText {
    /// #     fn layout(&self, _: &TextRun) -> Result<ShapedRun, TextLayoutError> {
    /// #         Err(TextLayoutError::NoFontCovers)
    /// #     }
    /// #     fn font_data(&self, _: FontKey) -> Option<FontData> { None }
    /// # }
    /// let point = |x: i32, y: i32| Point {
    ///     x: x.into(),
    ///     y: y.into(),
    /// };
    /// let mut scene = Scene::blank(Rect::new(Point::ORIGIN, point(10, 10))?);
    /// for id in [1, 2] {
    ///     scene.root.children.push(Node::HitRegion(HitRegion {
    ///         id: NodeId(id),
    ///         layer: LayerId(0),
    ///         region: HitRegionId(id),
    ///         path: Path {
    ///             rule: FillRule::NonZero,
    ///             segments: vec![
    ///                 Segment::Move(Point::ORIGIN),
    ///                 Segment::Line(point(10, 0)),
    ///                 Segment::Line(point(0, 10)),
    ///             ],
    ///         },
    ///     }));
    /// }
    /// let hit = resolve(&scene, &NoText)?.hit_test(point(1, 1));
    /// assert_eq!(
    ///     hit.map(|h| h.region),
    ///     Some(HitRegionId(2)),
    ///     "last target wins"
    /// );
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn hit_test(&self, p: Point) -> Option<HitPath> {
        let index = topmost(&self.hits, p)?;
        self.hits.get(index).map(|h| h.target.clone())
    }
    /// All targets, frontmost first, for example when cycling overlapping objects.
    ///
    /// # Parameters
    ///
    /// - `p`: The position in scene coordinates.
    ///
    /// # Returns
    ///
    /// Every region that covers the point, or an empty list.
    #[must_use]
    pub fn hit_test_all(&self, p: Point) -> Vec<HitPath> {
        self.hits
            .iter()
            .rev()
            .filter(|h| h.covers(p))
            .map(|h| h.target.clone())
            .collect()
    }
}

/// Resolve one page, e.g. `resolve(&scene, &layout)?.hit_test(point)`.
///
/// # Parameters
///
/// - `scene`: The page to validate and compile.
/// - `layout`: The adapter that shapes text and supplies its fonts.
///
/// # Returns
///
/// An immutable snapshot for display, export and interaction.
///
/// # Errors
///
/// Rejects invalid scenes, excessive work, missing fonts and geometry overflow.
pub fn resolve(scene: &Scene, layout: &dyn TextLayout) -> Result<ResolvedScene, ResolveError> {
    scene.validate()?;
    walk::build(scene, layout)
}
