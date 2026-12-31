//! Draw the measured furniture with a single Lapidary scene.

use cabochon_lapidary::{
    Point,
    Rect,
    scene::{
        Annotation,
        Colour,
        FillRule,
        Group,
        HitRegion,
        HitRegionId,
        LayerId,
        Node,
        NodeId,
        Paint,
        Path,
        Scene,
        Segment,
        SemanticRole,
        Shape,
        TextNode,
    },
};

use crate::{
    SessionError,
    layout::{Bounds, Layout, point},
};

/// Map an opaque eight-bit palette entry to a sixteen-bit channel.
const fn colour(red: u8, green: u8, blue: u8) -> Colour {
    Colour {
        red: (red as u16) * 257,
        green: (green as u16) * 257,
        blue: (blue as u16) * 257,
        alpha: u16::MAX,
    }
}

/// The material roles in the Cabochon light palette.
pub(crate) const INK: Colour = colour(23, 32, 28);
/// Paper ground.
pub(super) const GROUND: Colour = colour(241, 238, 229);
/// Raised surface.
pub(super) const HIGH: Colour = colour(250, 248, 242);
/// Secondary button.
pub(super) const CONTROL: Colour = colour(228, 227, 221);
/// Primary action.
pub(super) const PINE: Colour = colour(40, 94, 80);
/// Selected text.
pub(super) const WHITE: Colour = colour(255, 255, 255);
/// Focus ring.
pub(super) const OXIDE: Colour = colour(138, 48, 47);
/// Control border.
pub(super) const LINE: Colour = colour(110, 106, 94);

/// One page, with identifiers allocated in paint order.
pub(super) struct Painter {
    /// Target of the current pass.
    pub scene: Scene,
    /// Next unique node.
    next: u32,
}

impl Painter {
    /// Begin with an opaque ground.
    pub fn new(bounds: Bounds, fill: Colour) -> Result<Self, SessionError> {
        let mut painter = Self {
            scene: Scene::blank(bounds.rect()?),
            next: 1,
        };
        painter.fill(bounds, fill)?;
        Ok(painter)
    }

    /// The validated scene element limit is stricter than this identifier range.
    pub const fn id(&mut self) -> NodeId {
        let id = NodeId(self.next);
        self.next += 1;
        id
    }

    /// Fill an integral plane.
    pub fn fill(&mut self, bounds: Bounds, colour: Colour) -> Result<(), SessionError> {
        let shape = Shape {
            id: self.id(),
            layer: LayerId(0),
            path: path(bounds.rect()?),
            paint: Paint {
                fill: Some(colour),
                stroke: None,
            },
        };
        self.scene.root.children.push(Node::Shape(shape));
        Ok(())
    }

    /// Draw the outer keyline before covering its centre.
    pub fn border(&mut self, b: Bounds, fill: Colour, edge: Colour) -> Result<(), SessionError> {
        self.fill(b, edge)?;
        self.fill(
            Bounds {
                x: b.x + 1,
                y: b.y + 1,
                w: b.w - 2,
                h: b.h - 2,
            },
            fill,
        )
    }

    /// Keep the focus ring outside layout and away from the control border.
    pub fn ring(&mut self, b: Bounds) -> Result<(), SessionError> {
        self.fill(
            Bounds {
                x: b.x - 3,
                y: b.y - 3,
                w: b.w + 6,
                h: b.h + 6,
            },
            OXIDE,
        )?;
        self.fill(
            Bounds {
                x: b.x - 1,
                y: b.y - 1,
                w: b.w + 2,
                h: b.h + 2,
            },
            HIGH,
        )
    }

    /// Clip text independently so long edits cannot paint into a neighbour.
    pub fn text(
        &mut self,
        layout: &Layout<'_>,
        label: &str,
        style: TextStyle,
    ) -> Result<(), SessionError> {
        if label.is_empty() {
            return Ok(());
        }
        let mut group = Group::new(self.id(), LayerId(0));
        group.clip = Some(style.bounds.rect()?);
        let run = layout.run(label.to_owned(), style.colour);
        let text = TextNode {
            id: self.id(),
            layer: LayerId(0),
            origin: style.origin,
            run,
            annotation: Some(Annotation {
                role: SemanticRole::Text,
                label: label.to_owned(),
            }),
        };
        group.children.push(Node::Text(text));
        self.scene.root.children.push(Node::Group(group));
        Ok(())
    }

    /// Fit the compiled monochrome glyph inside one menu slot.
    pub fn icon(
        &mut self,
        icon: &cabochon_escutcheon::Icon,
        origin: Point,
        ink: Colour,
    ) -> Result<(), SessionError> {
        use cabochon_lapidary::{Fixed16, Transform};
        let extent = icon.size.width.max(icon.size.height).to_emu();
        let ratio = (16_i64 * 9525 * 65536)
            .checked_div(extent)
            .ok_or(SessionError::Layout)?;
        let factor = Fixed16::from_bits(i32::try_from(ratio).map_err(|_| SessionError::Layout)?);
        let mut group = Group::new(self.id(), LayerId(0));
        group.transform = Transform {
            tx: origin.x,
            ty: origin.y,
            xx: factor,
            yy: factor,
            ..Transform::IDENTITY
        };
        for path in &icon.paths {
            let shape = Shape {
                id: self.id(),
                layer: LayerId(0),
                path: path.clone(),
                paint: Paint {
                    fill: Some(ink),
                    stroke: None,
                },
            };
            group.children.push(Node::Shape(shape));
        }
        self.scene.root.children.push(Node::Group(group));
        Ok(())
    }

    /// Record the activation region in the same document as its label.
    pub fn hit(&mut self, bounds: Rect) {
        let id = self.id();
        let region = HitRegion {
            id,
            layer: LayerId(0),
            region: HitRegionId(id.0),
            path: path(bounds),
        };
        self.scene.root.children.push(Node::HitRegion(region));
    }
}

/// A baseline and its clipping box.
#[derive(Clone, Copy)]
pub(super) struct TextStyle {
    /// Text origin.
    pub origin: Point,
    /// Visible extent.
    pub bounds: Bounds,
    /// Foreground.
    pub colour: Colour,
}

impl TextStyle {
    /// Vertically centre the interface face inside the measured row.
    pub fn at(bounds: Bounds, inset: i64, colour: Colour) -> Result<Self, SessionError> {
        let origin = point(bounds.x + inset, bounds.y + (bounds.h >> 1) + 5)?;
        Ok(Self {
            origin,
            bounds,
            colour,
        })
    }
}

/// Axis-aligned outline shared by fills and hit regions.
fn path(rect: Rect) -> Path {
    let a = rect.min();
    let b = rect.max();
    Path {
        rule: FillRule::NonZero,
        segments: vec![
            Segment::Move(a),
            Segment::Line(Point { x: b.x, y: a.y }),
            Segment::Line(b),
            Segment::Line(Point { x: a.x, y: b.y }),
            Segment::Close,
        ],
    }
}

#[cfg(test)]
mod tests {
    //! Check the palette against the sixteen-bit scene representation.
    use pretty_assertions::assert_eq;
    use rstest::rstest;

    #[rstest]
    #[case(0, 0)]
    #[case(128, 32896)]
    #[case(255, 65535)]
    fn full_range(#[case] green: u8, #[case] expected: u16) {
        let pixel = super::colour(255, green, 0);
        assert_eq!(
            (pixel.red, pixel.green, pixel.blue, pixel.alpha),
            (u16::MAX, expected, 0, u16::MAX),
            "incorrect opaque palette expansion"
        );
    }
}
