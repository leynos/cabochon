//! Version 1 path instructions, colour channels, annotations and text.

use serde::{Deserialize, Serialize};

use super::{Error, Pair, length, model, pair, point};
use crate::Fixed16;

/// Wire spelling of [`model::SemanticRole`].
#[derive(Serialize, Deserialize)]
#[serde(remote = "model::SemanticRole")]
enum SemanticRole {
    /// See [`model::SemanticRole::Group`].
    Group,
    /// See [`model::SemanticRole::Text`].
    Text,
    /// See [`model::SemanticRole::Heading`].
    Heading,
    /// See [`model::SemanticRole::Link`].
    Link,
    /// See [`model::SemanticRole::Figure`].
    Figure,
}

/// Wire spelling of [`model::TextDirection`].
#[derive(Serialize, Deserialize)]
#[serde(remote = "model::TextDirection")]
enum TextDirection {
    /// See [`model::TextDirection::Ltr`].
    Ltr,
    /// See [`model::TextDirection::Rtl`].
    Rtl,
}

/// Wire spelling of [`model::LineCap`].
#[derive(Serialize, Deserialize)]
#[serde(remote = "model::LineCap")]
enum LineCap {
    /// See [`model::LineCap::Butt`].
    Butt,
    /// See [`model::LineCap::Round`].
    Round,
    /// See [`model::LineCap::Square`].
    Square,
}

/// Wire spelling of [`model::LineJoin`].
#[derive(Serialize, Deserialize)]
#[serde(remote = "model::LineJoin")]
enum LineJoin {
    /// See [`model::LineJoin::Mitre`].
    Mitre,
    /// See [`model::LineJoin::Round`].
    Round,
    /// See [`model::LineJoin::Bevel`].
    Bevel,
}

/// Wire spelling of [`model::FillRule`].
#[derive(Serialize, Deserialize)]
#[serde(remote = "model::FillRule")]
enum FillRule {
    /// See [`model::FillRule::NonZero`].
    NonZero,
    /// See [`model::FillRule::EvenOdd`].
    EvenOdd,
}

/// Unpremultiplied red, green, blue and alpha.
type Ink = [u16; 4];

/// Keep all four channels at full precision.
const fn ink(c: model::Colour) -> Ink { [c.red, c.green, c.blue, c.alpha] }

/// Restore straight alpha for painting.
const fn colour([red, green, blue, alpha]: Ink) -> model::Colour {
    model::Colour {
        red,
        green,
        blue,
        alpha,
    }
}

/// Optional accessible metadata.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Label {
    /// Semantic purpose.
    #[serde(with = "SemanticRole")]
    role: model::SemanticRole,
    /// Accessible name.
    label: String,
}

impl From<&model::Annotation> for Label {
    fn from(a: &model::Annotation) -> Self {
        Self {
            role: a.role,
            label: a.label.clone(),
        }
    }
}

impl From<Label> for model::Annotation {
    fn from(a: Label) -> Self {
        Self {
            role: a.role,
            label: a.label,
        }
    }
}

/// Unshaped text in logical order.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Run {
    /// Source content.
    text: String,
    /// Font request.
    family: String,
    /// Physical size.
    size: i64,
    /// Base writing direction.
    #[serde(with = "TextDirection")]
    direction: model::TextDirection,
    /// Language hint.
    language: String,
    /// Foreground colour.
    ink: Ink,
}

impl From<&model::TextRun> for Run {
    fn from(r: &model::TextRun) -> Self {
        Self {
            text: r.text.clone(),
            family: r.font.family.clone(),
            size: r.font.size.to_emu(),
            direction: r.direction,
            language: r.language.0.clone(),
            ink: ink(r.colour),
        }
    }
}

impl TryFrom<Run> for model::TextRun {
    type Error = Error;
    fn try_from(r: Run) -> Result<Self, Error> {
        Ok(Self {
            text: r.text,
            font: model::FontRequest {
                family: r.family,
                size: length(r.size)?,
            },
            direction: r.direction,
            language: model::LanguageTag(r.language),
            colour: colour(r.ink),
        })
    }
}

/// Fill and optional outline.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Paint {
    /// Interior ink.
    fill: Option<Ink>,
    /// Outline treatment.
    stroke: Option<Stroke>,
}

/// Physical outline style.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Stroke {
    /// Outline ink.
    ink: Ink,
    /// Width in EMU.
    width: i64,
    /// End treatment.
    #[serde(with = "LineCap")]
    cap: model::LineCap,
    /// Corner treatment.
    #[serde(with = "LineJoin")]
    join: model::LineJoin,
    /// Raw signed 16.16 bits.
    mitre: i32,
}

impl From<model::Paint> for Paint {
    fn from(p: model::Paint) -> Self {
        Self {
            fill: p.fill.map(ink),
            stroke: p.stroke.map(|s| Stroke {
                ink: ink(s.colour),
                width: s.width.to_emu(),
                cap: s.cap,
                join: s.join,
                mitre: s.mitre_limit.to_bits(),
            }),
        }
    }
}

impl TryFrom<Paint> for model::Paint {
    type Error = Error;
    fn try_from(p: Paint) -> Result<Self, Error> {
        let stroke = p
            .stroke
            .map(|s| {
                Ok::<_, Error>(model::Stroke {
                    colour: colour(s.ink),
                    width: length(s.width)?,
                    cap: s.cap,
                    join: s.join,
                    mitre_limit: Fixed16::from_bits(s.mitre),
                })
            })
            .transpose()?;
        Ok(Self {
            fill: p.fill.map(colour),
            stroke,
        })
    }
}

/// One contour operation, with controls before endpoints.
#[derive(Serialize, Deserialize)]
enum Op {
    /// Begin a contour.
    Move(Pair),
    /// Continue with a line.
    Line(Pair),
    /// Quadratic segment.
    Quadratic(Pair, Pair),
    /// Cubic segment.
    Cubic(Pair, Pair, Pair),
    /// Close the current contour.
    Close,
}

/// Geometry shared by visible shapes and interactive areas.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Path {
    /// Interior test.
    #[serde(with = "FillRule")]
    rule: model::FillRule,
    /// Ordered instructions.
    segments: Vec<Op>,
}

impl From<model::Segment> for Op {
    fn from(segment: model::Segment) -> Self {
        use model::Segment as S;
        match segment {
            S::Move(a) => Self::Move(pair(a)),
            S::Line(a) => Self::Line(pair(a)),
            S::Quadratic(a, b) => Self::Quadratic(pair(a), pair(b)),
            S::Cubic(a, b, c) => Self::Cubic(pair(a), pair(b), pair(c)),
            S::Close => Self::Close,
        }
    }
}

impl From<&model::Path> for Path {
    fn from(path: &model::Path) -> Self {
        Self {
            rule: path.rule,
            segments: path.segments.iter().copied().map(Op::from).collect(),
        }
    }
}

impl TryFrom<Path> for model::Path {
    type Error = Error;
    fn try_from(p: Path) -> Result<Self, Error> {
        use model::Segment as S;
        let segments = p
            .segments
            .into_iter()
            .map(|s| {
                Ok(match s {
                    Op::Move(a) => S::Move(point(a)?),
                    Op::Line(a) => S::Line(point(a)?),
                    Op::Quadratic(a, b) => S::Quadratic(point(a)?, point(b)?),
                    Op::Cubic(a, b, c) => S::Cubic(point(a)?, point(b)?, point(c)?),
                    Op::Close => S::Close,
                })
            })
            .collect::<Result<_, Error>>()?;
        Ok(Self {
            rule: p.rule,
            segments,
        })
    }
}
