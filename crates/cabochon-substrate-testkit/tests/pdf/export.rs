//! Cross-check real exports without inspecting any backend intermediate state.

use cabochon_burin::{
    ClipboardWorkstation,
    ParleyTextLayout,
    PdfWorkstation,
    PrintWorkstation,
    RenderError,
    Workstation,
};
use cabochon_lapidary::{Emu, Point, Rect, Scale120, resolve, scene::*};
use hayro_interpret::hayro_syntax::{
    Pdf,
    object::{Array, Dict, Rect as PdfRect},
};
use pretty_assertions::assert_eq;
use rstest::{fixture, rstest};

use super::{Error, observe, within};

/// Express fixture measurements in exact typographic points.
pub(super) fn pt(x: i32, y: i32) -> Point {
    Point {
        x: Emu::from(x * 12700),
        y: Emu::from(y * 12700),
    }
}

/// A non-zero media origin distinguishes absolute coordinates from PDF offsets.
#[fixture]
pub(super) fn page() -> Result<Scene, Error> {
    let mut scene = Scene::blank(Rect::new(pt(10, 20), pt(190, 120))?);
    scene.root.annotation = Some(Annotation {
        role: SemanticRole::Group,
        label: "Prices".into(),
    });
    scene.root.clip = Some(Rect::new(pt(15, 25), pt(150, 95))?);
    scene.root.children.push(Node::Text(TextNode {
        id: NodeId(1),
        layer: LayerId(0),
        origin: pt(20, 45),
        annotation: None,
        run: TextRun {
            text: "office".into(),
            font: FontRequest {
                family: "Noto Sans".into(),
                size: Emu::from(152_400),
            },
            direction: TextDirection::Ltr,
            language: LanguageTag("en".into()),
            colour: Colour {
                red: 0,
                green: 0,
                blue: 0,
                alpha: 65535,
            },
        },
    }));
    Ok(scene)
}

/// Use the same face as the precision probe.
pub(super) fn layout() -> Result<ParleyTextLayout, Error> {
    Ok(ParleyTextLayout::new(vec![cabochon_fonts::LATIN.into()])?)
}

#[rstest]
fn document_and_clipboard(page: Result<Scene, Error>) -> Result<(), Error> {
    let resolved = resolve(&page?, &layout()?)?;
    let bytes = PdfWorkstation.render(&resolved, &())?;
    let second = PdfWorkstation.render(&resolved, &())?;
    let clip = ClipboardWorkstation.render(&resolved, &Scale120::new(120).ok_or("scale")?)?;
    assert_eq!(bytes == second, true, "non-deterministic document");
    assert_eq!(bytes == clip.pdf, true, "clipboard lost vector content");
    let result = observe(bytes.clone())?;
    assert_eq!(&result.marked, &[0], "missing marked run");
    assert_eq!(
        result
            .glyphs
            .iter()
            .map(|(text, _)| text.as_str())
            .collect::<String>(),
        "office",
        "ligature text"
    );
    within(
        result.glyphs.first().ok_or("no glyph")?.1,
        kurbo::Point::new(10., 25.),
    )?;
    let pdf = Pdf::new(bytes).map_err(|_| "bad PDF")?;
    let xref = pdf.xref();
    let catalogue: Dict = xref.get(xref.root_id()).ok_or("missing catalogue")?;
    let _: Dict = catalogue
        .get(b"StructTreeRoot")
        .ok_or("missing logical structure")?;
    assert_eq!(
        pdf.pages().first().ok_or("page")?.base_dimensions(),
        (180., 100.),
        "wrong media"
    );
    let rejected = PrintWorkstation.render(&resolved, &());
    if !matches!(rejected, Err(RenderError::UnsupportedFeature { .. })) {
        return Err("accepted screen layer policy".into());
    }
    Ok(())
}

#[rstest]
fn archival_print(page: Result<Scene, Error>) -> Result<(), Error> {
    let mut scene = page?;
    let intent = PrintIntent {
        trim: Rect::new(pt(20, 35), pt(170, 110))?,
        bleed: Rect::new(pt(15, 25), pt(185, 118))?,
    };
    scene.output_intent = OutputIntent::Print(intent);
    let job = PrintWorkstation.render(&resolve(&scene, &layout()?)?, &())?;
    assert_eq!(job.finishing, intent, "lost page boxes");
    let pdf = Pdf::new(job.pdf).map_err(|_| "bad PDF")?;
    let raw = pdf.pages().first().ok_or("page")?.raw();
    let trim: PdfRect = raw.get(b"TrimBox").ok_or("missing trim")?;
    let bleed: PdfRect = raw.get(b"BleedBox").ok_or("missing bleed")?;
    within(
        kurbo::Point::new(trim.x0, trim.y0),
        kurbo::Point::new(10., 10.),
    )?;
    within(
        kurbo::Point::new(trim.x1, trim.y1),
        kurbo::Point::new(160., 85.),
    )?;
    within(
        kurbo::Point::new(bleed.x0, bleed.y0),
        kurbo::Point::new(5., 2.),
    )?;
    within(
        kurbo::Point::new(bleed.x1, bleed.y1),
        kurbo::Point::new(175., 95.),
    )?;
    let catalogue: Dict = pdf
        .xref()
        .get(pdf.xref().root_id())
        .ok_or("missing catalogue")?;
    let intents: Array = catalogue
        .get(b"OutputIntents")
        .ok_or("missing output profile")?;
    let profile = intents.iter::<Dict>().next().ok_or("no colour profile")?;
    let _: hayro_interpret::hayro_syntax::object::Stream = profile
        .get(b"DestOutputProfile")
        .ok_or("missing ICC data")?;
    Ok(())
}

#[rstest]
#[case(LineCap::Butt, LineJoin::Mitre, SemanticRole::Heading)]
#[case(LineCap::Round, LineJoin::Round, SemanticRole::Figure)]
#[case(LineCap::Square, LineJoin::Bevel, SemanticRole::Link)]
fn curves_on_display_layer(
    page: Result<Scene, Error>,
    #[case] cap: LineCap,
    #[case] join: LineJoin,
    #[case] role: SemanticRole,
) -> Result<(), Error> {
    let mut scene = page?;
    scene.layers.push(LayerSpec {
        id: LayerId(1),
        name: "Guides".into(),
        visible: true,
        printable: false,
    });
    let ink = Colour {
        red: 65535,
        green: 0,
        blue: 0,
        alpha: 65535,
    };
    let mut group = Group::new(NodeId(5), LayerId(1));
    group.annotation = Some(Annotation {
        role,
        label: "Legend".into(),
    });
    group.transform.tx = pt(2, 0).x;
    group.children.push(Node::Shape(Shape {
        id: NodeId(4),
        layer: LayerId(0),
        path: Path {
            rule: FillRule::EvenOdd,
            segments: vec![
                Segment::Move(pt(20, 30)),
                Segment::Line(pt(40, 30)),
                Segment::Quadratic(pt(50, 35), pt(50, 50)),
                Segment::Cubic(pt(50, 80), pt(20, 80), pt(20, 50)),
                Segment::Close,
            ],
        },
        paint: Paint {
            fill: (cap != LineCap::Round).then_some(ink),
            stroke: Some(Stroke {
                colour: ink,
                width: Emu::from(12700),
                cap,
                join,
                mitre_limit: cabochon_lapidary::Fixed16::from_bits(131_072),
            }),
        },
    }));
    scene.root.children.push(Node::Group(group));
    let resolved = resolve(&scene, &layout()?)?;
    assert_eq!(
        resolved.items().last().map(|i| i.printable),
        Some(false),
        "lost ancestor print exclusion"
    );
    let pdf = PdfWorkstation.render(&resolved, &())?;
    let marks = observe(pdf)?;
    let first = marks.paths.first().ok_or("missing curve")?;
    let Some(kurbo::PathEl::MoveTo(origin)) = first.elements().first() else {
        return Err("wrong path start".into());
    };
    within(*origin, kurbo::Point::new(12., 10.))?;
    let media = scene.page.media;
    scene.output_intent = OutputIntent::Print(PrintIntent {
        trim: media,
        bleed: media,
    });
    let print = PrintWorkstation.render(&resolve(&scene, &layout()?)?, &())?;
    let hardcopy = observe(print.pdf)?;
    assert_eq!(hardcopy.paths.len(), 0, "guide layer printed");
    assert_eq!(hardcopy.glyphs, marks.glyphs, "print lost text");
    Ok(())
}

#[rstest]
fn image_placement_and_failure(page: Result<Scene, Error>) -> Result<(), Error> {
    use sha2::{Digest, Sha256};
    let mut scene = page?;
    let mut bytes = Vec::new();
    let mut writer = png::Encoder::new(&mut bytes, 1, 1).write_header()?;
    writer.write_image_data(&[100])?;
    writer.finish()?;
    scene.images.insert(
        ImageId(1),
        ImageResource {
            intrinsic: Size {
                width: pt(20, 0).x,
                height: pt(0, 10).y,
            },
            digest: Sha256::digest(&bytes).into(),
            pixels: [1, 1],
            png: bytes,
        },
    );
    scene.root.children.push(Node::Image(ImageNode {
        id: NodeId(2),
        layer: LayerId(0),
        image: ImageId(1),
        bounds: Rect::new(pt(35, 40), pt(55, 50))?,
    }));
    let marks = observe(PdfWorkstation.render(&resolve(&scene, &layout()?)?, &())?)?;
    let [matrix] = marks.images.as_slice() else {
        return Err("missing image".into());
    };
    within(*matrix * kurbo::Point::ORIGIN, kurbo::Point::new(25., 20.))?;
    within(
        *matrix * kurbo::Point::new(1., 1.),
        kurbo::Point::new(45., 30.),
    )?;
    let mut outside = scene.clone();
    let Some(Node::Image(image)) = outside.root.children.last_mut() else {
        return Err("image".into());
    };
    image.bounds = Rect::new(pt(15000, 0), pt(15001, 1))?;
    if !matches!(
        PdfWorkstation.render(&resolve(&outside, &layout()?)?, &()),
        Err(RenderError::GeometryOutOfRange { .. })
    ) {
        return Err("image position truncated".into());
    }
    let data = scene.images.get_mut(&ImageId(1)).ok_or("image")?;
    // Keep a valid PNG header but truncate before the first data chunk.
    data.png.truncate(33);
    data.digest = Sha256::digest(&data.png).into();
    if !matches!(
        PdfWorkstation.render(&resolve(&scene, &layout()?)?, &()),
        Err(RenderError::UndecodableImage { .. })
    ) {
        return Err("corrupt data accepted".into());
    }
    Ok(())
}

#[rstest]
fn logical_text_is_independent_of_paint_order(page: Result<Scene, Error>) -> Result<(), Error> {
    use hayro_interpret::hayro_syntax::{
        content::ops::TypedInstruction,
        object::{self, Object},
    };
    let mut scene = page?;
    let [Node::Text(node)] = scene.root.children.as_mut_slice() else {
        return Err("expected text".into());
    };
    node.run.text = "אב".into();
    node.run.direction = TextDirection::Rtl;
    node.run.language = LanguageTag("he".into());
    node.run.font.family = "Noto Sans Hebrew".into();
    let engine = ParleyTextLayout::new(vec![cabochon_fonts::HEBREW.into()])?;
    let resolved = resolve(&scene, &engine)?;
    let bytes = PdfWorkstation.render(&resolved, &())?;
    let marks = observe(bytes.clone())?;
    assert_eq!(
        marks
            .glyphs
            .iter()
            .map(|(s, _)| s.as_str())
            .collect::<String>(),
        "בא",
        "paint order"
    );
    let pdf = Pdf::new(bytes).map_err(|_| "bad document")?;
    let mut iter = pdf.pages().first().ok_or("page")?.typed_operations();
    let mut logical = Vec::new();
    while let Some(op) = iter.next() {
        let TypedInstruction::BeginMarkedContentWithProperties(properties) = op else {
            continue;
        };
        let Object::Dict(values) = properties.1 else {
            continue;
        };
        if let Some(actual) = values.get::<object::String>(b"ActualText") {
            logical.push(actual.as_bytes().to_vec());
        }
    }
    assert_eq!(
        logical,
        vec![vec![0xfe, 0xff, 0x05, 0xd0, 0x05, 0xd1]],
        "logical Hebrew in UTF-16BE"
    );
    Ok(())
}

#[rstest]
fn unavailable_face(page: Result<Scene, Error>) -> Result<(), Error> {
    let scene = resolve(&page?, &cabochon_substrate_testkit::MonospaceTextLayout)?;
    let result = PdfWorkstation.render(&scene, &());
    if !matches!(result, Err(RenderError::Backend { node: None, .. })) {
        return Err("synthetic data must not become an embedded font".into());
    }
    Ok(())
}

#[rstest]
fn reject_oversized_text_origin(page: Result<Scene, Error>) -> Result<(), Error> {
    let mut source = page?;
    let [Node::Text(label)] = source.root.children.as_mut_slice() else {
        return Err("label".into());
    };
    label.origin = pt(15000, 0);
    let result = PdfWorkstation.render(&resolve(&source, &layout()?)?, &());
    if !matches!(result,Err(RenderError::GeometryOutOfRange{node}) if node.nodes.last()==Some(&NodeId(1)))
    {
        return Err("oversized local coordinate must identify its placement".into());
    }
    Ok(())
}
