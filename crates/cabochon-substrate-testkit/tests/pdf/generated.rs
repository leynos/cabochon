//! Read back one retained document through each workstation.
use cabochon_burin::{InteractiveSurface, RenderError};
use cabochon_lapidary::{Damage, DeviceMapping, Scale120, resolve};
use rstest::rstest;

use super::{
    Error,
    export::{page, pt},
};

#[rstest]
fn unavailable_glyphs() -> Result<(), Error> {
    let scene = resolve(&page()?, &cabochon_substrate_testkit::MonospaceTextLayout)?;
    let mut display = InteractiveSurface::new(180, 100)?;
    let mapping = DeviceMapping {
        origin: pt(10, 20),
        scale: Scale120::new(90).ok_or("scale")?,
    };
    let initial = resolve(&page()?, &super::export::layout()?)?;
    display.redraw(&initial, &Damage::default(), &mapping)?;
    let previous = display.pixels().to_vec();
    let result = display.redraw(&scene, &Damage::default(), &mapping);
    if !matches!(result, Err(RenderError::Backend { node: Some(_), .. })) {
        return Err(format!("expected a missing font failure, got {result:?}").into());
    }
    pretty_assertions::assert_eq!(display.pixels(), previous, "failed draw changed frame");
    Ok(())
}

use cabochon_burin::ParleyTextLayout;
use cabochon_lapidary::{
    Content,
    Emu,
    Point,
    Rect,
    ResolvedScene,
    SceneDocument,
    Transform,
    scene::*,
};
use proptest::prelude::*;
use serde_json::{Value, json};

use super::{observe, parity::pixels, recording::Recording, sample, within};

/// Keep generation small enough for independent per-pixel comparisons.
#[derive(Debug, Clone)]
struct Variation {
    x: i32,
    clip: i32,
    region: u32,
    label: String,
    rotated: bool,
    printable: bool,
    embedded: bool,
}

/// Exact physical offsets for the reference display.
fn px(x: i32, y: i32) -> Point {
    Point {
        x: Emu::from(x * 9525),
        y: Emu::from(y * 9525),
    }
}

/// Vary placement, target and text while retaining the sample's image resource.
fn build(v: &Variation) -> Result<Scene, Error> {
    let mut page = sample::scene()?;
    if !v.printable {
        page.output_intent = if v.rotated {
            OutputIntent::Screen
        } else {
            OutputIntent::Document
        };
    }
    let [Node::Group(g)] = page.root.children.as_mut_slice() else {
        return Err("group".into());
    };
    if !v.rotated {
        g.transform = Transform::IDENTITY;
        g.transform.ty = px(0, 12).y;
    }
    g.transform.tx = px(v.x, 0).x;
    g.clip = Some(Rect::new(Point::ORIGIN, px(v.clip, 80))?);
    let [
        Node::Text(text),
        Node::Image(_),
        Node::Shape(shape),
        Node::HitRegion(target),
    ] = g.children.as_mut_slice()
    else {
        return Err("sample".into());
    };
    text.run.text.clone_from(&v.label);
    target.region = HitRegionId(v.region);
    page.layers.push(LayerSpec {
        id: LayerId(1),
        name: "Marker".into(),
        visible: true,
        printable: v.printable,
    });
    shape.layer = LayerId(1);
    if !v.embedded {
        return Ok(page);
    }
    let mut container = Scene::blank(page.page.media);
    container.output_intent = page.output_intent;
    container.root.children.push(Node::Subscene(Subscene {
        id: NodeId(8),
        layer: LayerId(0),
        origin: OpaqueOrigin(vec![5, 7]),
        transform: Transform::IDENTITY,
        clip: None,
        scene: page.into(),
    }));
    Ok(container)
}

/// Convert to PDF points independently of the production page mapper.
fn pdf(p: Point) -> Result<kurbo::Point, Error> {
    let emu = kurbo::Point::new(
        i32::try_from(p.x.to_emu())?.into(),
        i32::try_from(p.y.to_emu())?.into(),
    );
    Ok(kurbo::Affine::scale(12700.).inverse() * emu)
}

/// Compare every glyph baseline, including the second font of a mixed run.
fn baselines(scene: &ResolvedScene, marks: &Recording) -> Result<(), Error> {
    let item = scene.items().first().ok_or("label")?;
    let Content::Text(node, run) = &item.content else {
        return Err("missing text".into());
    };
    if marks.glyphs.len() != run.glyphs.len() {
        return Err("glyph count".into());
    }
    let origin = Transform {
        tx: node.origin.x,
        ty: node.origin.y,
        ..Transform::IDENTITY
    };
    for (glyph, (_, observed)) in run.glyphs.iter().zip(&marks.glyphs) {
        let physical = item.transform.apply(origin.apply(glyph.origin)?)?;
        within(*observed, pdf(physical)?)?;
    }
    Ok(())
}

/// PDF rectangle shorthand can start at a different corner. Preserve winding.
fn vertices(path: &kurbo::BezPath, expected: &[Point]) -> Result<(), Error> {
    use kurbo::PathEl::{ClosePath, LineTo, MoveTo};
    let [MoveTo(a), LineTo(b), LineTo(c), LineTo(d), ClosePath] = path.elements() else {
        return Err(format!("invalid rectangle {path:?}").into());
    };
    let [a0, b0, c0, d0] = expected else {
        return Err(format!("not a quadrilateral {expected:?}").into());
    };
    let mut vertices = [pdf(*a0)?, pdf(*b0)?, pdf(*c0)?, pdf(*d0)?];
    for _ in 0..4 {
        if [*a, *b, *c, *d]
            .into_iter()
            .zip(vertices)
            .all(|(p, q)| within(p, q).is_ok())
        {
            return Ok(());
        }
        vertices.rotate_left(1);
    }
    Err(format!("wrong rectangle {path:?}, expected {vertices:?}").into())
}

/// Count retained items after print policy and inspect physical placements.
fn vector(scene: &ResolvedScene, marks: &Recording, show: bool) -> Result<(), Error> {
    baselines(scene, marks)?;
    let [matrix] = marks.images.as_slice() else {
        return Err("image count".into());
    };
    let image = scene.items().get(1).ok_or("image")?;
    let Content::Image(data, resource) = &image.content else {
        return Err("image absent".into());
    };
    let [width, height] = resource.pixels;
    within(
        *matrix * kurbo::Point::ORIGIN,
        pdf(image.transform.apply(data.bounds.min())?)?,
    )?;
    within(
        *matrix * kurbo::Point::new(f64::from(width), f64::from(height)),
        pdf(image.transform.apply(data.bounds.max())?)?,
    )?;
    let hit = scene.hits().first().ok_or("target")?;
    let clip = hit.clip.polygons.last().ok_or("clip")?;
    if !marks.clips.iter().any(|p| vertices(p, clip).is_ok()) {
        return Err(format!("missing physical clip {clip:?} {:?} ", marks.clips).into());
    }
    if marks.paths.len() != usize::from(show) {
        return Err("wrong printable count".into());
    }
    if let Some(path) = marks.paths.first() {
        vertices(path, hit.contours.paths.first().ok_or("contour")?)?;
    }
    Ok(())
}

/// Retain exact integer units in geometry-only outputs.
const fn units(p: &Point) -> [i64; 2] { [p.x.to_emu(), p.y.to_emu()] }

/// Check logical labels, provenance, and every mapped contour.
fn semantics(scene: &ResolvedScene, out: &sample::Outputs, v: &Variation) -> Result<(), Error> {
    let tree: Value = serde_json::from_slice(&out.accessible)?;
    let node = scene
        .accessibility_nodes()
        .first()
        .ok_or("accessible text")?;
    let bounds = node.bounds.ok_or("ink")?;
    if tree.pointer("/contents/0/label") != Some(&json!(v.label))
        || tree.pointer("/contents/0/bounds")
            != Some(&json!([units(&bounds.min()), units(&bounds.max())]))
    {
        return Err("logical text or bounds changed".into());
    }
    let geometry: Value = serde_json::from_slice(&out.hit.geometry)?;
    let hit = scene.hits().first().ok_or("target")?;
    let clips: Vec<_> = hit
        .clip
        .polygons
        .iter()
        .map(|p| p.map(|x| units(&x)))
        .collect();
    let contours: Vec<_> = hit
        .contours
        .paths
        .iter()
        .map(|p| p.iter().map(units).collect::<Vec<_>>())
        .collect();
    let origins = if v.embedded {
        json!([[5, 7]])
    } else {
        json!([])
    };
    for (key, value) in [
        ("clips", json!(clips)),
        ("contours", json!(contours)),
        ("region", json!(v.region)),
        ("path/origins", origins),
    ] {
        if geometry.pointer(&format!("/contents/0/{key}")) != Some(&value) {
            return Err(format!("lost {key}").into());
        }
    }
    Ok(())
}
/// Measure the marker in a horizontal or vertical slice clear of text and images.
fn marker(v: &Variation, bytes: &[u8], factor: i32) -> Result<(), Error> {
    let width = 240i32.checked_div(factor).ok_or("scale")?;
    for offset in (38..148).step_by(usize::try_from(factor)?) {
        if (offset - 42i32).abs() < factor || (offset - v.clip).abs() < factor {
            continue;
        }
        let (x, y): (i32, i32) = if v.rotated {
            (v.x - 56, 12 + offset)
        } else {
            (v.x + offset, 68)
        };
        let index =
            y.checked_div(factor).ok_or("row")? * width + x.checked_div(factor).ok_or("column")?;
        let alpha = bytes.get(usize::try_from(index)? * 4 + 3).ok_or("pixel")?;
        let expected = if (42..v.clip).contains(&offset) {
            255
        } else {
            0
        };
        if *alpha != expected {
            return Err(format!("alpha at {x},{y} scale {factor} was {alpha}").into());
        }
    }
    Ok(())
}

/// Evaluate the hit oracle across the whole viewport and inspect decoded pixels.
fn raster(scene: &ResolvedScene, out: &sample::Outputs, v: &Variation) -> Result<(), Error> {
    let (_, _, data) = pixels(&out.raster)?;
    let (_, _, preview) = pixels(&out.thumbnail)?;
    marker(v, &data, 1)?;
    marker(v, &preview, 2)?;
    if out.clipboard.png != out.raster || out.clipboard.pdf != out.pdf {
        return Err("transfer disagrees".into());
    }
    let expected =
        (0..160).flat_map(|y| (0..240).map(move |x| u32::from(scene.hit_test(px(x, y)).is_some())));
    if !expected.eq(out.hit.identifiers.iter().copied()) {
        return Err("wrong pick".into());
    }
    let alpha = data.as_chunks::<4>().0.iter().map(|[_, _, _, a]| *a);
    if !alpha.eq(out.screen.rgba().map(|[_, _, _, a]| a)) {
        return Err("display opacity".into());
    }
    Ok(())
}

/// Exclude source and layout drift before exercising the workstations.
fn round_trip(v: &Variation) -> Result<(Scene, ResolvedScene), Error> {
    let source = build(v)?;
    let engine = ParleyTextLayout::new(vec![
        cabochon_fonts::LATIN.into(),
        cabochon_fonts::HEBREW.into(),
    ])?;
    let scene = resolve(&source, &engine)?;
    let round = SceneDocument::decode(&SceneDocument::encode(&source)?)?;
    if source != round || scene != resolve(&round, &engine)? {
        return Err("round trip drift".into());
    }
    Ok((round, scene))
}

/// Check painted Unicode in visual order independently of the logical label.
fn document(scene: &ResolvedScene, bytes: Vec<u8>, show: bool, label: &str) -> Result<(), Error> {
    let marks = observe(bytes)?;
    let painted = marks
        .glyphs
        .iter()
        .map(|(s, _)| s.as_str())
        .collect::<String>();
    let expected = match label {
        "Blue אב" => "Blue בא",
        "טוב" => "בוט",
        other => other,
    };
    if expected != painted {
        return Err(format!("expected {expected}, observed {painted}").into());
    }
    vector(scene, &marks, show)
}

/// All eight workstations must preserve the same round-tripped page.
fn compare(v: &Variation) -> Result<(), Error> {
    let (round, scene) = round_trip(v)?;
    let out = sample::render(&round)?;
    semantics(&scene, &out, v)?;
    raster(&scene, &out, v)?;
    document(&scene, out.pdf, true, &v.label)?;
    document(&scene, out.print, v.printable, &v.label)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]
    #[test]
    fn retained_page(x in 0..64i32,clip in 58..139i32,region in 1..u32::MAX,
        label in prop::sample::select(vec!["office","Blue אב","AB","B a","טוב"]),
        rotated:bool,printable:bool,embedded:bool) {
        let v=Variation{x:x+if rotated {100}else{8},clip,region,label:label.into(),rotated,printable,embedded};
        compare(&v).map_err(|e|TestCaseError::fail(e.to_string()))?;
    }
}

#[path = "generated/edits.rs"]
mod edits;
