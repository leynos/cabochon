//! One semantic amount with a fixed physical cell and a selectable outline.
use cabochon_lapidary::{
    Emu,
    Point,
    Rect,
    scene::{
        Colour,
        FillRule,
        FontRequest,
        HitRegion,
        HitRegionId,
        LanguageTag,
        LayerId,
        Node,
        NodeId,
        OutputIntent,
        Path,
        PrintIntent,
        Scene,
        Segment,
        TextDirection,
        TextNode,
        TextRun,
    },
};

use super::{Definition, Error, Minor};

/// Size a cell for a three-letter code, sign and the complete i64 range.
fn px(x: i32, y: i32) -> Point {
    Point {
        x: Emu::from(x * 9525),
        y: Emu::from(y * 9525),
    }
}

impl Definition {
    /// Project an already authorized amount, e.g. `definition.scene("euro",Minor(1250))?`.
    /// Placement identity belongs to the embedding host.
    ///
    /// # Errors
    ///
    /// Preserve conversion, presentation and geometric failures.
    pub fn scene(&self, view: &str, amount: Minor) -> Result<Scene, Error> {
        let text = self.format(view, amount)?;
        let media = Rect::new(Point::ORIGIN, px(360, 48)).map_err(|_| Error::Conversion)?;
        let mut scene = Scene::blank(media);
        scene.output_intent = OutputIntent::Print(PrintIntent {
            trim: media,
            bleed: media,
        });
        scene.root.children.push(Node::Text(TextNode {
            id: NodeId(1),
            layer: LayerId(0),
            origin: px(10, 32),
            annotation: None,
            run: TextRun {
                text,
                font: FontRequest {
                    family: "Noto Sans".into(),
                    size: px(20, 0).x,
                },
                direction: TextDirection::Ltr,
                language: LanguageTag("en-GB".into()),
                colour: Colour {
                    red: 4096,
                    green: 11520,
                    blue: 17152,
                    alpha: 65535,
                },
            },
        }));
        scene.root.children.push(Node::HitRegion(HitRegion {
            id: NodeId(2),
            layer: LayerId(0),
            region: HitRegionId(1),
            path: Path {
                rule: FillRule::NonZero,
                segments: vec![
                    Segment::Move(Point::ORIGIN),
                    Segment::Line(px(360, 0)),
                    Segment::Line(media.max()),
                    Segment::Line(px(0, 48)),
                    Segment::Close,
                ],
            },
        }));
        Ok(scene)
    }
}
