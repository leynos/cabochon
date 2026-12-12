//! Compose a window from an independently exportable document and shell surfaces.

mod menus;
mod paint;
mod panels;

use std::sync::Arc;

use cabochon_escutcheon::{Localizer, Window};
use cabochon_lapidary::{
    DeviceMapping,
    PixelRect,
    Point,
    Rect,
    Transform,
    scene::{LayerId, Node, OpaqueOrigin, Scene, Subscene, TextDirection},
};
pub(crate) use paint::INK;
use paint::{GROUND, Painter, TextStyle};

use crate::{
    AccessibilityTree,
    AccessibleNode,
    Application,
    Field,
    InspectorModel,
    Role,
    SessionError,
    ViewContext,
    layout::{Bounds, Layout, point},
    navigation::Navigation,
};

/// Shared model for document, inspector and transient surfaces.
pub(crate) struct Furniture<'a> {
    /// Compiled controls, text and shaping.
    pub layout: Layout<'a>,
    /// Current declaration.
    pub window: &'a Window,
    /// Focus and modality.
    pub nav: &'a Navigation,
    /// Current inspector properties.
    pub values: InspectorModel,
    /// Current editor, including provisional text.
    pub field: Option<&'a Field>,
    /// Enabled commands, independent of visibility.
    pub enabled: &'a dyn Fn(&cabochon_escutcheon::CommandId) -> bool,
}

/// Presentation snapshot for native and scripted shells.
pub(crate) struct Presentation {
    /// Full scene.
    pub scene: Scene,
    /// Exportable document without window chrome.
    pub document: Arc<crate::DocumentSnapshot>,
    /// Window semantics.
    pub tree: AccessibilityTree,
    /// Active insertion point for host input methods.
    pub cursor: Option<PixelRect>,
}

/// Mutable pass for ordered paint and caret reporting.
struct Pass {
    /// Retained scene under construction.
    paint: Painter,
    /// Logical caret rectangle.
    caret: Option<Rect>,
}

impl Furniture<'_> {
    /// Screen projection excludes device scaling from authored coordinates.
    pub fn present(
        &self,
        view: &ViewContext,
        app: &impl Application,
    ) -> Result<Presentation, SessionError> {
        let extent = |pixels: u32| {
            (i64::from(pixels) * 120)
                .checked_div(i64::from(view.scale.steps()))
                .ok_or(SessionError::Layout)
        };
        let w = extent(view.size.width)?.max(1);
        let h = extent(view.size.height)?.max(1);
        let bounds = Bounds { x: 0, y: 0, w, h };
        let mut pass = Pass {
            paint: Painter::new(bounds, GROUND)?,
            caret: None,
        };
        let title = self.layout.label(&self.window.panel.title)?;
        let mut root = AccessibleNode::new(Role::Window, title, Some(bounds.rect()?));
        let (document, canvas) = self.canvas(&mut pass, view, app)?;
        root.children.push(canvas);
        if let Some(inspector) = self.inspector(&mut pass, bounds)? {
            root.children.push(inspector);
        }
        if let Some(status) = self.status(&mut pass, bounds)? {
            root.children.push(status);
        }
        root.children.push(self.menus(&mut pass, bounds)?);
        if let Some(dialog) = self.dialog(&mut pass, bounds)? {
            for child in &mut root.children {
                child.enabled = false;
            }
            root.children.push(dialog);
        }
        let mapping = DeviceMapping {
            origin: Point::ORIGIN,
            scale: view.scale,
        };
        Ok(Presentation {
            scene: pass.paint.scene,
            document,
            tree: AccessibilityTree { root },
            cursor: pass.caret.map(|r| mapping.snap_out(r)),
        })
    }

    /// Place the same document scene into the window without altering it.
    fn canvas(
        &self,
        pass: &mut Pass,
        view: &ViewContext,
        app: &impl Application,
    ) -> Result<(Arc<crate::DocumentSnapshot>, AccessibleNode), SessionError> {
        let (scene, mut node) = self.document(app.content(view))?;
        let page = Arc::new(scene);
        let document = Arc::new(crate::DocumentSnapshot {
            scene: page.clone(),
            controls: node.clone(),
        });
        let x = if self.rtl() && self.nav.inspector {
            256
        } else {
            16
        };
        let delta = point(x, 48)?;
        let transform = Transform {
            tx: delta.x,
            ty: delta.y,
            ..Transform::IDENTITY
        };
        translate(&mut node, transform)?;
        if node.focused {
            let size = page.page.media.max();
            let logical = |d: cabochon_lapidary::Emu| {
                d.to_emu().checked_div(9525).ok_or(SessionError::Layout)
            };
            pass.paint.ring(Bounds {
                x,
                y: 48,
                w: logical(size.x)?,
                h: logical(size.y)?,
            })?;
        }
        let child = Subscene {
            id: pass.paint.id(),
            layer: LayerId(0),
            origin: OpaqueOrigin(vec![1]),
            transform,
            clip: None,
            scene: page.clone(),
        };
        pass.paint.scene.root.children.push(Node::Subscene(child));
        Ok((document, node))
    }

    /// The status band remains on the bottom edge.
    fn status(
        &self,
        pass: &mut Pass,
        window: Bounds,
    ) -> Result<Option<AccessibleNode>, SessionError> {
        let Some(key) = &self.window.status else {
            return Ok(None);
        };
        let text = self.layout.display(key)?;
        let bounds = Bounds {
            y: window.h - 26,
            h: 26,
            ..window
        };
        pass.paint.fill(bounds, GROUND)?;
        pass.paint
            .text(&self.layout, &text, TextStyle::at(bounds, 12, INK)?)?;
        Ok(Some(AccessibleNode::new(
            Role::Status,
            text,
            Some(bounds.rect()?),
        )))
    }

    /// Physical placement follows the selected writing direction.
    fn rtl(&self) -> bool { self.layout.bundle.direction() == TextDirection::Rtl }
}

/// Apply the document placement to accessible descendants as well as pixels.
fn translate(node: &mut AccessibleNode, transform: Transform) -> Result<(), SessionError> {
    node.bounds = node
        .bounds
        .map(|r| transform.transform_bounds(r))
        .transpose()
        .map_err(|_| SessionError::Layout)?;
    for child in &mut node.children {
        translate(child, transform)?;
    }
    Ok(())
}
