//! Contract for the versioned scene exchange format.

use cabochon_lapidary::{SceneDecodeError, SceneDocument};
use rstest::rstest;

#[rstest]
#[case(
    r#"{"version":2,"scene":null}"#,
    SceneDecodeError::UnsupportedVersion(2)
)]
#[case(r#"{"version":1,"scene":null}"#, SceneDecodeError::Malformed)]
#[case("{}", SceneDecodeError::Malformed)]
fn reject_invalid_documents(#[case] input: &str, #[case] error: SceneDecodeError) {
    assert_eq!(
        SceneDocument::decode(input),
        Err(error),
        "incorrect document error"
    );
}

use std::sync::Arc;

use cabochon_lapidary::{
    Emu,
    Point,
    Rect,
    SceneEncodeError,
    Transform,
    scene::{LayerId, Node, NodeId, OpaqueOrigin, Scene, SceneError, Subscene},
};

/// One point square for deterministic document edits.
#[rstest::fixture]
fn page() -> Result<Scene, Box<dyn std::error::Error>> {
    let side = Emu::from_points(1)?;
    Ok(Scene::blank(Rect::new(
        Point::ORIGIN,
        Point { x: side, y: side },
    )?))
}

#[rstest]
#[case("12700", "140737488355329", SceneDecodeError::Malformed)]
#[case("12700", "0", SceneDecodeError::Malformed)]
#[case(
    r#""layer":0"#,
    r#""layer":1"#,
    SceneDecodeError::Invalid(SceneError::MissingLayer)
)]
#[case(r#""layer":0"#, r#""layer":0,"layer":1"#, SceneDecodeError::Malformed)]
#[case(r#""layer":0"#, r#""layer":0,"extra":1"#, SceneDecodeError::Malformed)]
fn reject_corruption(
    page: Result<Scene, Box<dyn std::error::Error>>,
    #[case] before: &str,
    #[case] after: &str,
    #[case] expected: SceneDecodeError,
) {
    let text = SceneDocument::encode(&page.expect("page")).expect("valid document");
    let edited = text.replace(before, after);
    assert_ne!(edited, text, "mutation did not match");
    assert_eq!(
        SceneDocument::decode(&edited),
        Err(expected),
        "corruption survived"
    );
}

#[rstest]
fn maximum_embedding_depth(page: Result<Scene, Box<dyn std::error::Error>>) {
    let blank = page.expect("page");
    let mut scene = blank.clone();
    for _ in 1..16 {
        let child = Arc::new(scene);
        scene = blank.clone();
        scene.root.children.push(Node::Subscene(Subscene {
            id: NodeId(1),
            layer: LayerId(0),
            origin: OpaqueOrigin(vec![255; 64]),
            clip: Some(scene.page.media),
            scene: child,
            transform: Transform::IDENTITY,
        }));
    }
    let text = SceneDocument::encode(&scene).expect("maximum depth is valid");
    assert_eq!(
        SceneDocument::decode(&text),
        Ok(scene.clone()),
        "lost an embedding"
    );
    scene.layers.clear();
    assert_eq!(
        SceneDocument::encode(&scene),
        Err(SceneEncodeError::Invalid(SceneError::MissingLayer)),
        "published invalid scene"
    );
}

#[rstest]
fn reject_oversized_input_before_parsing() {
    let input = " ".repeat(128 * 1024 * 1024 + 1);
    assert_eq!(
        SceneDocument::decode(&input),
        Err(SceneDecodeError::TooLarge),
        "expected early byte limit"
    );
}
