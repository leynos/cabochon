//! Cross-check serialized semantics and device picking using public APIs.

use cabochon_burin::{
    AccessibilityWorkstation,
    ClipboardWorkstation,
    HitMapWorkstation,
    RasterRequest,
    Workstation,
};
use cabochon_lapidary::{DevicePoint, scene::*};
use pretty_assertions::assert_eq;
use rstest::rstest;

use super::{Error, decode, page, snapshot, view};

/// One tagged object with a larger hit region than its visible clip.
fn annotated(mut source: Scene) -> Result<Scene, Error> {
    let [Node::Group(group)] = source.root.children.as_mut_slice() else {
        return Err("missing group".into());
    };
    group.annotation = Some(Annotation {
        role: SemanticRole::Figure,
        label: "Red square".into(),
    });
    let [Node::Shape(shape)] = group.children.as_slice() else {
        return Err("missing shape".into());
    };
    group.children.push(Node::HitRegion(HitRegion {
        id: NodeId(3),
        layer: LayerId(0),
        region: HitRegionId(91),
        path: shape.path.clone(),
    }));
    Ok(source)
}

#[rstest]
fn semantic_outputs(
    page: Result<Scene, Error>,
    view: Result<RasterRequest, Error>,
) -> Result<(), Error> {
    let scene = snapshot(&annotated(page?)?)?;
    let request = view?;
    let contents = AccessibilityWorkstation.render(&scene, &())?;
    let tree: serde_json::Value = serde_json::from_slice(&contents)?;
    assert_eq!(
        tree.pointer("/contents/0/label")
            .and_then(serde_json::Value::as_str),
        Some("Red square"),
        "accessible name lost"
    );
    insta::assert_snapshot!(String::from_utf8(contents)?,@r#"{"version":1,"units":"emu","contents":[{"path":{"nodes":[0,1],"origins":[]},"role":"figure","label":"Red square","bounds":[[38100,0],[342901,304801]],"children":[]}]}"#);
    let clipboard = ClipboardWorkstation.render(&scene, &request.mapping.scale)?;
    let geometry: serde_json::Value = serde_json::from_slice(&clipboard.geometry)?;
    assert_eq!(
        geometry,
        serde_json::json!({"version":1,"units":"emu","contents":[[0,0],[609_600,304_800]]}),
        "wrong clipboard bounds"
    );
    let (w, h, _) = decode(&clipboard.png)?;
    assert_eq!((w, h), (64, 32), "clipboard dimensions");
    Ok(())
}

#[rstest]
fn device_pick_matches_scene(
    page: Result<Scene, Error>,
    view: Result<RasterRequest, Error>,
) -> Result<(), Error> {
    let scene = snapshot(&annotated(page?)?)?;
    let request = view?;
    let map = HitMapWorkstation.render(&scene, &request)?;
    let geometry: serde_json::Value = serde_json::from_slice(&map.geometry)?;
    assert_eq!(
        geometry.pointer("/contents/0/region"),
        Some(&serde_json::json!(91)),
        "wrong local hit identifier"
    );
    assert_eq!(
        geometry.pointer("/contents/0/clips/0/2"),
        Some(&serde_json::json!([342_900, 152_400])),
        "wrong transformed clip"
    );
    let mut expected = vec![];
    for y in 0..32 {
        for x in 0..64 {
            let p = request
                .mapping
                .device_to_scene(DevicePoint::from_pixels(x, y))?;
            expected.push(u32::from(scene.hit_test(p).is_some()));
        }
    }
    assert_eq!(
        map.identifiers, expected,
        "pick buffer disagrees with physical hits"
    );
    assert_eq!(
        map.identifiers.iter().sum::<u32>(),
        512,
        "hit area must be clipped"
    );
    Ok(())
}

#[rstest]
fn no_allocation_for_excess_pick_work(
    page: Result<Scene, Error>,
    view: Result<RasterRequest, Error>,
) -> Result<(), Error> {
    let scene = snapshot(&annotated(page?)?)?;
    let request = RasterRequest {
        width: u16::MAX,
        height: u16::MAX,
        ..view?
    };
    let error = HitMapWorkstation.render(&scene, &request).err();
    assert_eq!(
        error,
        Some(cabochon_burin::RenderError::ResourceLimit {
            workstation: cabochon_burin::WorkstationKind::HitMap,
            node: None
        }),
        "pick surface exceeds limits"
    );
    Ok(())
}

#[rstest]
#[case(SemanticRole::Text, "text")]
#[case(SemanticRole::Group, "group")]
#[case(SemanticRole::Heading, "heading")]
#[case(SemanticRole::Link, "link")]
fn preserve_nested_roles(
    page: Result<Scene, Error>,
    #[case] role: SemanticRole,
    #[case] expected: &str,
) -> Result<(), Error> {
    let mut source = annotated(page?)?;
    source.root.annotation = Some(Annotation {
        role,
        label: "Container".into(),
    });
    let bytes = AccessibilityWorkstation.render(&snapshot(&source)?, &())?;
    let tree: serde_json::Value = serde_json::from_slice(&bytes)?;
    assert_eq!(
        tree.pointer("/contents/0/role")
            .and_then(serde_json::Value::as_str),
        Some(expected),
        "root role"
    );
    assert_eq!(
        tree.pointer("/contents/0/children/0/path/nodes"),
        Some(&serde_json::json!([0, 1])),
        "lost descendant path"
    );
    Ok(())
}

#[rstest]
fn excessive_mappings(
    page: Result<Scene, Error>,
    view: Result<RasterRequest, Error>,
) -> Result<(), Error> {
    use cabochon_lapidary::{Emu, Scale120};
    let scene = snapshot(&annotated(page?)?)?;
    let mut request = view?;
    request.mapping.origin.x = Emu::from_emu(Emu::LIMIT)?;
    let hits = HitMapWorkstation.render(&scene, &request);
    googletest::verify_true!(hits.is_err()).map_err(|e| e.to_string())?;
    let scale = Scale120::new(u32::MAX).ok_or("invalid scale")?;
    let clipboard = ClipboardWorkstation.render(&scene, &scale);
    googletest::verify_true!(clipboard.is_err()).map_err(|e| e.to_string())?;
    Ok(())
}

#[rstest]
fn embed_keeps_provenance_and_winding(
    page: Result<Scene, Error>,
    view: Result<RasterRequest, Error>,
) -> Result<(), Error> {
    let mut nested = annotated(page?)?;
    let [Node::Group(group)] = nested.root.children.as_mut_slice() else {
        return Err("group".into());
    };
    let [Node::Shape(shape), Node::HitRegion(hit)] = group.children.as_mut_slice() else {
        return Err("hit".into());
    };
    hit.path.rule = FillRule::EvenOdd;
    shape.path.rule = FillRule::EvenOdd;
    let mut outer = Scene::blank(nested.page.media);
    outer.root.children.push(Node::Subscene(Subscene {
        id: NodeId(7),
        layer: LayerId(0),
        origin: OpaqueOrigin(vec![0, 255]),
        transform: cabochon_lapidary::Transform::IDENTITY,
        clip: None,
        scene: std::sync::Arc::new(nested),
    }));
    let scene = snapshot(&outer)?;
    let request = view?;
    let map = HitMapWorkstation.render(&scene, &request)?;
    let data: serde_json::Value = serde_json::from_slice(&map.geometry)?;
    assert_eq!(
        data.pointer("/contents/0/path/origins"),
        Some(&serde_json::json!([[0, 255]])),
        "origin lost"
    );
    assert_eq!(
        data.pointer("/contents/0/rule"),
        Some(&serde_json::json!("even-odd")),
        "winding lost"
    );
    let payload = ClipboardWorkstation.render(&scene, &request.mapping.scale)?;
    let (_, _, pixels) = decode(&payload.png)?;
    assert_eq!(
        pixels.iter().filter(|p| **p > 0).count(),
        1024,
        "red and alpha samples"
    );
    Ok(())
}

#[rstest]
fn clipboard_rejects_oversized_visible_glyph(
    view: Result<RasterRequest, Error>,
) -> Result<(), Error> {
    use cabochon_lapidary::{Emu, Point, Rect};
    let mut source = Scene::blank(Rect::new(Point::ORIGIN, super::point(64, 32))?);
    source.root.children.push(Node::Text(TextNode {
        id: NodeId(12),
        layer: LayerId(0),
        origin: super::point(1, 24),
        annotation: None,
        run: TextRun {
            text: "A".into(),
            font: FontRequest {
                family: "Noto Sans".into(),
                size: Emu::from_reference_pixels(70_000)?,
            },
            direction: TextDirection::Ltr,
            language: LanguageTag("en".into()),
            colour: super::RED,
        },
    }));
    let resolved = snapshot(&source)?;
    let result = ClipboardWorkstation.render(&resolved, &view?.mapping.scale);
    googletest::verify_true!(matches!(
        result,
        Err(cabochon_burin::RenderError::GeometryOutOfRange { .. })
    ))
    .map_err(|e| e.to_string())?;
    Ok(())
}
