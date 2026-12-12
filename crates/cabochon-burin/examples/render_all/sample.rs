//! A clipped, rotated label with mixed reading directions and an image.

use cabochon_burin::{
    AccessibilityWorkstation,
    ClipboardPayload,
    ClipboardWorkstation,
    HitMap,
    HitMapWorkstation,
    InteractiveSurface,
    ParleyTextLayout,
    PdfWorkstation,
    PrintWorkstation,
    RasterRequest,
    RasterWorkstation,
    ThumbnailWorkstation,
    Workstation,
};
use cabochon_fonts::{HEBREW, LATIN};
use cabochon_lapidary::{
    Damage,
    DeviceMapping,
    Emu,
    Fixed16,
    Point,
    Rect,
    Scale120,
    SceneDocument,
    Transform,
    resolve,
    scene::{
        Colour,
        FillRule,
        FontRequest,
        Group,
        HitRegion,
        HitRegionId,
        ImageId,
        ImageNode,
        ImageResource,
        LanguageTag,
        LayerId,
        Node,
        NodeId,
        OutputIntent,
        Paint,
        Path,
        PrintIntent,
        Scene,
        Segment,
        Shape,
        Size,
        TextDirection,
        TextNode,
        TextRun,
    },
};
use sha2::{Digest, Sha256};

/// Bubble up the originating device error to the executable or test.
pub(crate) type Error = Box<dyn std::error::Error>;

/// Ink shared by the sample label and marker.
const INK: Colour = Colour {
    red: 4096,
    green: 18000,
    blue: 33000,
    alpha: 65535,
};

/// A reference pixel is exactly 9525 EMU.
fn px(x: i32, y: i32) -> Point {
    Point {
        x: Emu::from(x * 9525),
        y: Emu::from(y * 9525),
    }
}

/// Use a real two-tone PNG with a wider physical placement.
fn swatch() -> Result<ImageResource, Error> {
    let mut bytes = Vec::new();
    let mut writer = png::Encoder::new(&mut bytes, 2, 2).write_header()?;
    writer.write_image_data(&[78, 215, 215, 78])?;
    writer.finish()?;
    Ok(ImageResource {
        pixels: [2, 2],
        intrinsic: Size {
            width: px(2, 0).x,
            height: px(0, 2).y,
        },
        digest: Sha256::digest(&bytes).into(),
        png: bytes,
    })
}

/// Keep authored text and hit geometry in the same rotating coordinate space.
pub(crate) fn scene() -> Result<Scene, Error> {
    let media = Rect::new(Point::ORIGIN, px(240, 160))?;
    let mut source = Scene::blank(media);
    source.output_intent = OutputIntent::Print(PrintIntent {
        trim: media,
        bleed: media,
    });
    source.images.insert(ImageId(1), swatch()?);
    let mut group = Group::new(NodeId(1), LayerId(0));
    group.transform = Transform {
        xx: Fixed16::ZERO,
        xy: Fixed16::from_bits(-65_536),
        yx: Fixed16::ONE,
        yy: Fixed16::ZERO,
        tx: px(152, 0).x,
        ty: px(0, 12).y,
    };
    group.clip = Some(Rect::new(Point::ORIGIN, px(134, 80))?);
    group.children.push(Node::Text(TextNode {
        id: NodeId(2),
        layer: LayerId(0),
        origin: px(8, 32),
        annotation: None,
        run: TextRun {
            text: "Blue אב".into(),
            font: FontRequest {
                family: "Noto Sans".into(),
                size: px(22, 0).x,
            },
            direction: TextDirection::Ltr,
            language: LanguageTag("en".into()),
            colour: INK,
        },
    }));
    group.children.push(Node::Image(ImageNode {
        id: NodeId(3),
        layer: LayerId(0),
        image: ImageId(1),
        bounds: Rect::new(px(8, 44), px(36, 72))?,
    }));
    add_target(&mut group);
    source.root.children.push(Node::Group(group));
    Ok(source)
}

/// Complete every projection before publishing any files.
pub(crate) struct Outputs {
    /// Portable document.
    pub pdf: Vec<u8>,
    /// Print job.
    pub print: Vec<u8>,
    /// Screen-sized PNG.
    pub raster: Vec<u8>,
    /// Half-size preview.
    pub thumbnail: Vec<u8>,
    /// Accessible names and bounds.
    pub accessible: Vec<u8>,
    /// Transfer formats.
    pub clipboard: ClipboardPayload,
    /// Picking geometry and sampled ordinals.
    pub hit: HitMap,
    /// Published interactive frame.
    pub screen: InteractiveSurface,
}

/// Use the same serialized scene for every projection.
pub(crate) fn render(source: &Scene) -> Result<Outputs, Error> {
    let page = SceneDocument::decode(&SceneDocument::encode(source)?)?;
    let engine = ParleyTextLayout::new(vec![LATIN.into(), HEBREW.into()])?;
    let resolved = resolve(&page, &engine)?;
    let mut paper = page;
    if !matches!(paper.output_intent, OutputIntent::Print(_)) {
        let media = paper.page.media;
        paper.output_intent = OutputIntent::Print(PrintIntent {
            trim: media,
            bleed: media,
        });
    }
    let printed = resolve(&paper, &engine)?;
    let scale = Scale120::new(120).ok_or("invalid scale")?;
    let mapping = DeviceMapping {
        origin: Point::ORIGIN,
        scale,
    };
    let request = RasterRequest {
        mapping,
        width: 240,
        height: 160,
    };
    let mut screen = InteractiveSurface::new(request.width, request.height)?;
    screen.redraw(&resolved, &Damage::default(), &mapping)?;
    Ok(Outputs {
        screen,
        pdf: PdfWorkstation.render(&resolved, &())?,
        print: PrintWorkstation.render(&printed, &())?.pdf,
        raster: RasterWorkstation.render(&resolved, &request)?,
        thumbnail: ThumbnailWorkstation.render(&resolved, &120)?,
        accessible: AccessibilityWorkstation.render(&resolved, &())?,
        hit: HitMapWorkstation.render(&resolved, &request)?,
        clipboard: ClipboardWorkstation.render(&resolved, &scale)?,
    })
}

/// Match the visible marker to its hit region before applying the parent clip.
fn add_target(group: &mut Group) {
    let path = Path {
        rule: FillRule::NonZero,
        segments: vec![
            Segment::Move(px(42, 44)),
            Segment::Line(px(140, 44)),
            Segment::Line(px(140, 72)),
            Segment::Line(px(42, 72)),
            Segment::Close,
        ],
    };
    group.children.push(Node::Shape(Shape {
        id: NodeId(4),
        layer: LayerId(0),
        path: path.clone(),
        paint: Paint {
            fill: Some(INK),
            stroke: None,
        },
    }));
    group.children.push(Node::HitRegion(HitRegion {
        id: NodeId(5),
        layer: LayerId(0),
        region: HitRegionId(17),
        path,
    }));
}
