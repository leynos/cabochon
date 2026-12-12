//! A failed projection yields a separate diagnostic page without changing the source.

use cabochon_lapidary::{
    Emu,
    Point,
    Rect,
    ResolvedScene,
    scene::{
        Annotation,
        Colour,
        FontRequest,
        LanguageTag,
        LayerId,
        Node,
        NodeId,
        Scene,
        SemanticRole,
        TextDirection,
        TextNode,
        TextRun,
    },
};

use crate::{RenderError, Workstation};

/// A caller must distinguish normal output from the editable diagnostic scene.
#[derive(Debug)]
pub enum RenderOutcome<T> {
    /// Completed output in the requested representation.
    Rendered(T),
    /// Preserve both a typed error and an independently renderable diagnostic.
    Failed {
        /// The original failure, for recovery policy.
        error: RenderError,
        /// A separate page whose label is safe to show in the host.
        diagnostic: Box<Scene>,
    },
}

/// Render once, e.g. for a host preview. Failure never substitutes flattened
/// content for the source and never recursively re-enters a failed backend.
pub fn render_with_fallback<W: Workstation>(
    device: &W,
    scene: &ResolvedScene,
    request: &W::Request,
) -> RenderOutcome<W::Output> {
    match device.render(scene, request) {
        Ok(output) => RenderOutcome::Rendered(output),
        Err(error) => {
            let diagnostic = Box::new(diagnostic(scene, &error));
            RenderOutcome::Failed { error, diagnostic }
        }
    }
}

/// A diagnostic names only local numeric identifiers, never opaque origins.
fn message(error: &RenderError) -> String {
    let placement = match error {
        RenderError::UndecodableImage { node }
        | RenderError::ImageSizeMismatch { node }
        | RenderError::GeometryOutOfRange { node }
        | RenderError::UnsupportedFeature { node, .. } => Some(node),
        RenderError::ResourceLimit { node, .. } | RenderError::Backend { node, .. } => {
            node.as_ref()
        }
    };
    let Some(path) = placement else {
        return format!("Frame failed: {error}");
    };
    let nodes = path
        .nodes
        .iter()
        .take(32)
        .map(|id| id.0.to_string())
        .collect::<Vec<_>>()
        .join("/");
    format!("Item {nodes}: {error}")
}

/// The host can always read the tree even if the renderer is unavailable.
fn diagnostic(scene: &ResolvedScene, error: &RenderError) -> Scene {
    let extent = Point {
        x: Emu::from(36_000_000),
        y: Emu::from(850_000),
    };
    let media = Rect::new(Point::ORIGIN, extent).unwrap_or_else(|_| scene.media());
    let mut page = Scene::blank(media);
    let text = message(error);
    let size = Emu::from(152_400);
    let origin = Point {
        x: size,
        y: Emu::from(320_000),
    };
    page.root.children.push(Node::Text(TextNode {
        id: NodeId(1),
        layer: LayerId(0),
        origin,
        annotation: Some(Annotation {
            role: SemanticRole::Text,
            label: text.clone(),
        }),
        run: TextRun {
            text,
            font: FontRequest {
                family: "Noto Sans".into(),
                size,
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
    page
}
