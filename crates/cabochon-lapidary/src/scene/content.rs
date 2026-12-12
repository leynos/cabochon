//! Drawing primitives and references owned by a single scene.

use super::{Annotation, LayerId, NodeId};
use crate::{Emu, Fixed16, Point, Rect};

/// Physical dimensions.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Size {
    /// Horizontal extent.
    pub width: Emu,
    /// Vertical extent.
    pub height: Emu,
}

/// One path instruction, with control points before the endpoint.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Segment {
    /// Start a contour.
    Move(Point),
    /// Straight edge.
    Line(Point),
    /// Quadratic Bézier curve.
    Quadratic(Point, Point),
    /// Cubic Bézier curve.
    Cubic(Point, Point, Point),
    /// Return to the contour start.
    Close,
}

/// Interior classification for overlapping contours.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FillRule {
    /// Count signed crossings.
    NonZero,
    /// Use crossing parity.
    EvenOdd,
}

/// Ordered contours in local coordinates.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Path {
    /// Drawing instructions.
    pub segments: Vec<Segment>,
    /// Interior classification.
    pub rule: FillRule,
}

/// Unpremultiplied sRGB components with 65,535 denoting full intensity.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Colour {
    /// Red intensity.
    pub red: u16,
    /// Green intensity.
    pub green: u16,
    /// Blue intensity.
    pub blue: u16,
    /// Opacity.
    pub alpha: u16,
}

/// End of an open stroke.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LineCap {
    /// Stop at the endpoint.
    Butt,
    /// Extend by a half circle.
    Round,
    /// Extend by half the stroke width.
    Square,
}

/// Transition between adjacent stroke segments.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LineJoin {
    /// Extend edges until they meet, subject to the mitre limit.
    Mitre,
    /// Round the corner.
    Round,
    /// Cut across the corner.
    Bevel,
}

/// Outline treatment.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Stroke {
    /// Outline colour.
    pub colour: Colour,
    /// Full width.
    pub width: Emu,
    /// Treatment at open ends.
    pub cap: LineCap,
    /// Corner treatment.
    pub join: LineJoin,
    /// Maximum extension in half-widths.
    pub mitre_limit: Fixed16,
}

/// Fill followed by outline.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Paint {
    /// Interior colour.
    pub fill: Option<Colour>,
    /// Optional outline.
    pub stroke: Option<Stroke>,
}

/// Painted contours.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Shape {
    /// Local identity.
    pub id: NodeId,
    /// Visibility policy.
    pub layer: LayerId,
    /// Local contours.
    pub path: Path,
    /// Fill and outline.
    pub paint: Paint,
}

/// Requested face before font matching.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FontRequest {
    /// Preferred family.
    pub family: String,
    /// Physical em size.
    pub size: Emu,
}

/// Base direction before bidirectional layout.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TextDirection {
    /// Left to right.
    Ltr,
    /// Right to left.
    Rtl,
}

/// Language hint for shaping.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LanguageTag(pub String);

/// Unshaped content in logical order.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TextRun {
    /// Source string.
    pub text: String,
    /// Requested face.
    pub font: FontRequest,
    /// Base direction.
    pub direction: TextDirection,
    /// Language hint.
    pub language: LanguageTag,
    /// Ink colour.
    pub colour: Colour,
}

/// Placed text.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TextNode {
    /// Local identity.
    pub id: NodeId,
    /// Visibility policy.
    pub layer: LayerId,
    /// Baseline origin.
    pub origin: Point,
    /// Logical source.
    pub run: TextRun,
    /// Accessible override.
    pub annotation: Option<Annotation>,
}

/// Key of an encoded raster in the owning scene.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct ImageId(pub u32);

/// Encoded image and declarations to verify when decoding in Burin.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ImageResource {
    /// Original PNG file.
    pub png: Vec<u8>,
    /// Declared pixel dimensions, width first.
    pub pixels: [u32; 2],
    /// Natural physical size.
    pub intrinsic: Size,
    /// Declared SHA-256 of the encoded bytes.
    pub digest: [u8; 32],
}

/// One image placement.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ImageNode {
    /// Local identity.
    pub id: NodeId,
    /// Visibility policy.
    pub layer: LayerId,
    /// Raster key.
    pub image: ImageId,
    /// Destination rectangle.
    pub bounds: Rect,
}

/// Interaction token interpreted by the scene author.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HitRegionId(pub u32);

/// Invisible interactive geometry.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HitRegion {
    /// Local identity.
    pub id: NodeId,
    /// Visibility policy.
    pub layer: LayerId,
    /// Token to report on a hit.
    pub region: HitRegionId,
    /// Local target area.
    pub path: Path,
}
