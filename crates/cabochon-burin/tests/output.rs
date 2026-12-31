//! Decode the actual workstation output independently of the raster backend.

use std::io::Cursor;

use cabochon_burin::{
    ParleyTextLayout,
    RasterRequest,
    RasterWorkstation,
    RenderError,
    ThumbnailWorkstation,
    Workstation,
};
use cabochon_fonts::LATIN;
use cabochon_lapidary::{
    DeviceMapping,
    Emu,
    Point,
    Rect,
    ResolvedScene,
    Scale120,
    resolve,
    scene::*,
};
use googletest::{GoogleTestSupport, verify_true};
use pretty_assertions::assert_eq;
use rstest::{fixture, rstest};
use sha2::{Digest, Sha256};

/// Retain the original failure when constructing a physical page.
type Error = Box<dyn std::error::Error>;

/// Opaque red distinguishes the content from the transparent background.
const RED: Colour = Colour {
    red: 65535,
    green: 0,
    blue: 0,
    alpha: 65535,
};

/// Page coordinates in exact reference pixels.
fn point(x: i32, y: i32) -> Point {
    Point {
        x: Emu::from(x * 9525),
        y: Emu::from(y * 9525),
    }
}

/// Full-resolution request matching the page at 96 dpi.
#[fixture]
fn view() -> Result<RasterRequest, Error> {
    Ok(RasterRequest {
        mapping: DeviceMapping {
            origin: Point::ORIGIN,
            scale: Scale120::new(120).ok_or("scale")?,
        },
        width: 64,
        height: 32,
    })
}

/// A red square translated right by four pixels, clipped to its top half.
#[fixture]
fn page() -> Result<Scene, Error> {
    let mut scene = Scene::blank(Rect::new(Point::ORIGIN, point(64, 32))?);
    let mut group = Group::new(NodeId(1), LayerId(0));
    group.transform.tx = point(4, 0).x;
    group.clip = Some(Rect::new(Point::ORIGIN, point(32, 16))?);
    group.children.push(Node::Shape(Shape {
        id: NodeId(2),
        layer: LayerId(0),
        paint: Paint {
            fill: Some(RED),
            stroke: None,
        },
        path: Path {
            rule: FillRule::NonZero,
            segments: vec![
                Segment::Move(point(0, 0)),
                Segment::Line(point(32, 0)),
                Segment::Line(point(32, 32)),
                Segment::Line(point(0, 32)),
                Segment::Close,
            ],
        },
    }));
    scene.root.children.push(Node::Group(group));
    Ok(scene)
}

/// Decode a complete transparent PNG and return its straight-alpha pixels.
fn decode(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), Error> {
    let mut reader = png::Decoder::new(Cursor::new(bytes)).read_info()?;
    let mut pixels = vec![0; reader.output_buffer_size().ok_or("image too large")?];
    let info = reader.next_frame(&mut pixels)?;
    if info.color_type != png::ColorType::Rgba {
        return Err("expected RGBA output".into());
    }
    Ok((info.width, info.height, pixels))
}

/// Resolve through the production font registry.
fn snapshot(scene: &Scene) -> Result<ResolvedScene, Error> {
    Ok(resolve(scene, &ParleyTextLayout::new(vec![LATIN.into()])?)?)
}

#[rstest]
fn clip_and_scale(
    page: Result<Scene, Error>,
    view: Result<RasterRequest, Error>,
) -> Result<(), Error> {
    let scene = snapshot(&page?)?;
    let request = view?;
    let png = RasterWorkstation.render(&scene, &request)?;
    let thumbnail = ThumbnailWorkstation.render(&scene, &32)?;
    assert_eq!(
        png,
        RasterWorkstation.render(&scene, &request)?,
        "non-deterministic PNG"
    );
    for (bytes, scale) in [(png, 2_u32), (thumbnail, 1)] {
        let (width, height, pixels) = decode(&bytes)?;
        assert_eq!(
            (width, height),
            (32 * scale, 16 * scale),
            "wrong dimensions"
        );
        let expected: Vec<u8> = (0..height)
            .flat_map(|y| {
                (0..width).flat_map(move |x| {
                    if (2 * scale..18 * scale).contains(&x) && y < 8 * scale {
                        [255, 0, 0, 255]
                    } else {
                        [0; 4]
                    }
                })
            })
            .collect();
        assert_eq!(pixels, expected, "transformed clip differs from pixel mask");
    }
    Ok(())
}

#[rstest]
fn reject_oversized_frame(
    page: Result<Scene, Error>,
    view: Result<RasterRequest, Error>,
) -> Result<(), Error> {
    let scene = snapshot(&page?)?;
    let request = RasterRequest {
        width: u16::MAX,
        height: u16::MAX,
        ..view?
    };
    verify_true!(matches!(
        RasterWorkstation.render(&scene, &request),
        Err(RenderError::ResourceLimit { node: None, .. })
    ))
    .failure_message("frame budget ignored")
    .map_err(|failure| failure.to_string())?;
    verify_true!(matches!(
        ThumbnailWorkstation.render(&scene, &0),
        Err(RenderError::ResourceLimit { node: None, .. })
    ))
    .failure_message("empty thumbnail accepted")
    .map_err(|failure| failure.to_string())?;
    Ok(())
}

#[rstest]
fn shaped_glyphs_have_visible_ink(view: Result<RasterRequest, Error>) -> Result<(), Error> {
    let mut scene = Scene::blank(Rect::new(Point::ORIGIN, point(64, 32))?);
    scene.root.children.push(Node::Text(TextNode {
        id: NodeId(3),
        layer: LayerId(0),
        origin: point(10, 24),
        annotation: None,
        run: TextRun {
            text: "Text".into(),
            font: FontRequest {
                family: "Noto Sans".into(),
                size: point(16, 0).x,
            },
            direction: TextDirection::Ltr,
            language: LanguageTag("en".into()),
            colour: RED,
        },
    }));
    let (_, _, pixels) = decode(&RasterWorkstation.render(&snapshot(&scene)?, &view?)?)?;
    let ink = pixels
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p.last().is_some_and(|a| *a > 0))
        .count();
    verify_true!(ink > 30)
        .failure_message(format!("missing glyphs, only {ink} pixels"))
        .map_err(|failure| failure.to_string())?;
    Ok(())
}

/// A real one-pixel image whose declaration can be damaged independently.
fn image_scene(png: Vec<u8>, size: u32) -> Result<ResolvedScene, Error> {
    let mut scene = Scene::blank(Rect::new(Point::ORIGIN, point(64, 32))?);
    scene.images.insert(
        ImageId(9),
        ImageResource {
            pixels: [size, size],
            digest: Sha256::digest(&png).into(),
            png,
            intrinsic: Size {
                width: point(1, 1).x,
                height: point(1, 1).y,
            },
        },
    );
    scene.root.children.push(Node::Image(ImageNode {
        id: NodeId(8),
        layer: LayerId(0),
        image: ImageId(9),
        bounds: Rect::new(point(8, 8), point(16, 16))?,
    }));
    snapshot(&scene)
}

#[rstest]
fn decode_or_report_image_path(view: Result<RasterRequest, Error>) -> Result<(), Error> {
    let request = view?;
    let mut png = vec![];
    let mut writer = png::Encoder::new(&mut png, 1, 1).write_header()?;
    writer.write_image_data(&[127])?;
    writer.finish()?;
    let scene = image_scene(png.clone(), 1)?;
    let (_, _, pixels) = decode(&RasterWorkstation.render(&scene, &request)?)?;
    let painted = pixels
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| **p == [127, 127, 127, 255])
        .count();
    assert_eq!(painted, 64, "wrong image area or samples");
    let mismatch = image_scene(png, 2)?;
    verify_true!(
        matches!(RasterWorkstation.render(&mismatch,&request),Err(RenderError::ImageSizeMismatch{node}) if node.nodes.last()==Some(&NodeId(8)))).failure_message("dimension error lost its path").map_err(|failure| failure.to_string())?;
    let corrupt = image_scene(vec![0, 1], 1)?;
    verify_true!(
        matches!(RasterWorkstation.render(&corrupt,&request),Err(RenderError::UndecodableImage{node}) if node.nodes.last()==Some(&NodeId(8)))).failure_message("decode error lost its path").map_err(|failure| failure.to_string())?;
    Ok(())
}

#[rstest]
#[case(LineCap::Butt, LineJoin::Mitre)]
#[case(LineCap::Round, LineJoin::Round)]
#[case(LineCap::Square, LineJoin::Bevel)]
fn curved_outline(
    view: Result<RasterRequest, Error>,
    #[case] cap: LineCap,
    #[case] join: LineJoin,
) -> Result<(), Error> {
    let mut scene = Scene::blank(Rect::new(Point::ORIGIN, point(64, 32))?);
    scene.root.children.push(Node::Shape(Shape {
        id: NodeId(4),
        layer: LayerId(0),
        path: Path {
            rule: FillRule::EvenOdd,
            segments: vec![
                Segment::Move(point(8, 8)),
                Segment::Quadratic(point(16, 4), point(24, 8)),
                Segment::Cubic(point(30, 10), point(32, 24), point(48, 24)),
            ],
        },
        paint: Paint {
            fill: None,
            stroke: Some(Stroke {
                colour: RED,
                width: point(2, 0).x,
                cap,
                join,
                mitre_limit: cabochon_lapidary::Fixed16::from_bits(131_072),
            }),
        },
    }));
    let (_, _, pixels) = decode(&RasterWorkstation.render(&snapshot(&scene)?, &view?)?)?;
    let ink = pixels
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|pixel| pixel.last().is_some_and(|a| *a > 0))
        .count();
    verify_true!((60..200).contains(&ink))
        .failure_message(format!("unexpected stroke coverage {ink}"))
        .map_err(|failure| failure.to_string())?;
    Ok(())
}

#[rstest]
#[case(1, false)]
#[case(4096, true)]
fn reject_image_before_publication(
    view: Result<RasterRequest, Error>,
    #[case] edge: u32,
    #[case] oversized: bool,
) -> Result<(), Error> {
    let mut header = vec![];
    // Keep a genuine header and omit the pixel data. A size check after
    // decoding would incorrectly report corruption for the large image.
    drop(png::Encoder::new(&mut header, edge, edge).write_header()?);
    let scene = image_scene(header, edge)?;
    let result = RasterWorkstation.render(&scene, &view?);
    let rejected = if oversized {
        matches!(
            result,
            Err(RenderError::ResourceLimit { node: Some(_), .. })
        )
    } else {
        matches!(result, Err(RenderError::UndecodableImage { .. }))
    };
    verify_true!(rejected)
        .failure_message("wrong image rejection stage")
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[rstest]
fn cull_distant_content_before_projection(
    page: Result<Scene, Error>,
    view: Result<RasterRequest, Error>,
) -> Result<(), Error> {
    let mut source = page?;
    source.root.transform.tx = Emu::from_reference_pixels(100_000)?;
    let png = RasterWorkstation.render(&snapshot(&source)?, &view?)?;
    let (_, _, pixels) = decode(&png)?;
    verify_true!(pixels.iter().all(|sample| *sample == 0))
        .failure_message("offscreen item left ink")
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[rstest]
fn reject_unrepresentable_clip(
    page: Result<Scene, Error>,
    view: Result<RasterRequest, Error>,
) -> Result<(), Error> {
    let mut source = page?;
    source.page.media = Rect::new(Point::ORIGIN, point(100_000, 32))?;
    let result = RasterWorkstation.render(&snapshot(&source)?, &view?);
    verify_true!(matches!(
        result,
        Err(RenderError::GeometryOutOfRange { .. })
    ))
    .failure_message("oversized clip silently rounded")
    .map_err(|e| e.to_string())?;
    Ok(())
}
#[path = "output/failure.rs"]
mod failure;
#[path = "output/interactive.rs"]
mod interactive;
#[path = "output/semantic.rs"]
mod semantic;
