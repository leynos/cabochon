//! Draw nested panels in measured order and preserve the document for export.

use cabochon_escutcheon::{Panel, StandardDialogKind};
use cabochon_lapidary::{
    AccessibilityNode,
    Transform,
    resolve,
    scene::{LayerId, Node, OpaqueOrigin, Scene, Subscene},
};

use super::{
    Furniture,
    Pass,
    paint::{CONTROL, HIGH, INK, LINE, PINE, Painter, TextStyle, WHITE},
    translate,
};
use crate::{
    AccessibleNode,
    Availability,
    ContentFrame,
    Element,
    Overlay,
    Role,
    SessionError,
    Target,
    layout::{Bounds, BoxNode, Scope, point},
};

impl Furniture<'_> {
    /// Resolve the resource's numbered controls against window-local state.
    fn measure(
        &self,
        panel: &Panel,
        identify: impl Fn(usize) -> Element,
    ) -> Result<BoxNode, SessionError> {
        let scope = Scope {
            identify: &identify,
            state: &|id| self.nav.state(id),
            value: &|key| self.values.get(key).cloned().unwrap_or_default(),
        };
        self.layout.panel(&panel.root, &scope)
    }

    /// Compose one document scene independently of window furniture.
    pub(super) fn document(
        &self,
        frame: Option<ContentFrame>,
    ) -> Result<(Scene, AccessibleNode), SessionError> {
        let panel = &self.window.panel;
        let body = self.measure(panel, Element::Body)?;
        let mut bounds = Bounds {
            x: 0,
            y: 0,
            w: (body.bounds.w + 48).max(400),
            h: body.bounds.h + 48,
        };
        let placement = point(24, bounds.h)?;
        if let Some(content) = &frame {
            let max = content.scene.page.media.max();
            let extent = |v: i64| (v + 9524).checked_div(9525).ok_or(SessionError::Layout);
            bounds.w = bounds.w.max(extent(max.x.to_emu())? + 48);
            bounds.h += extent(max.y.to_emu())? + 24;
        }
        let mut pass = Pass {
            paint: Painter::new(bounds, HIGH)?,
            caret: None,
        };
        let mut node = AccessibleNode::new(
            Role::Canvas,
            self.layout.label(&panel.title)?,
            Some(bounds.rect()?),
        );
        node.bind(Element::Canvas, self.nav.focus.as_ref());
        let left = if self.rtl() {
            bounds.w - 24 - body.bounds.w
        } else {
            24
        };
        node.children.push(self.draw(&mut pass, &body, (left, 24))?);
        if let Some(content) = frame {
            let transform = Transform {
                tx: placement.x,
                ty: placement.y,
                ..Transform::IDENTITY
            };
            let resolved = resolve(&content.scene, self.layout.font)?;
            for item in resolved.accessibility_nodes() {
                let mut child = semantic(item);
                translate(&mut child, transform)?;
                node.children.push(child);
            }
            let sub = Subscene {
                id: pass.paint.id(),
                layer: LayerId(0),
                origin: OpaqueOrigin(vec![2]),
                transform,
                clip: None,
                scene: content.scene,
            };
            pass.paint.scene.root.children.push(Node::Subscene(sub));
        }
        Ok((pass.paint.scene, node))
    }

    /// Keep the inspector on the trailing edge in either writing direction.
    pub(super) fn inspector(
        &self,
        pass: &mut Pass,
        window: Bounds,
    ) -> Result<Option<AccessibleNode>, SessionError> {
        let Some(key) = self
            .window
            .inspector
            .as_ref()
            .filter(|_| self.nav.inspector)
        else {
            return Ok(None);
        };
        let panel = self
            .layout
            .bundle
            .declarations
            .inspectors
            .get(key)
            .ok_or(SessionError::Unknown)?;
        let body = self.measure(panel, Element::Inspector)?;
        let w = (body.bounds.w + 32).max(240);
        let bounds = Bounds {
            x: if self.rtl() { 0 } else { window.w - w },
            y: 29,
            w,
            h: (window.h - 55).max(body.bounds.h + 72),
        };
        self.panel(pass, (&body, panel), (bounds, Role::Inspector))
            .map(Some)
    }

    /// Size the modal around its translated heading and minimum content.
    pub(super) fn dialog(
        &self,
        pass: &mut Pass,
        window: Bounds,
    ) -> Result<Option<AccessibleNode>, SessionError> {
        let Some(Overlay::Dialog(key)) = &self.nav.overlay else {
            return Ok(None);
        };
        let (kind, panel) = self
            .layout
            .bundle
            .declarations
            .dialogs
            .get(key)
            .ok_or(SessionError::Unknown)?;
        let body = self.measure(panel, |i| Element::Dialog(key.clone(), i))?;
        let title = self.layout.label(&panel.title)?;
        let w = (body.bounds.w.max(self.layout.width(&title)?) + 32).max(420);
        let h = body.bounds.h + 72;
        let bounds = Bounds {
            x: (window.w - w) >> 1,
            y: (window.h - h) >> 1,
            w,
            h,
        };
        let role = if *kind == StandardDialogKind::Alert {
            Role::Alert
        } else {
            Role::Dialog
        };
        self.panel(pass, (&body, panel), (bounds, role)).map(Some)
    }

    /// Build a titled inspector or dialog.
    fn panel(
        &self,
        pass: &mut Pass,
        model: (&BoxNode, &Panel),
        placement: (Bounds, Role),
    ) -> Result<AccessibleNode, SessionError> {
        let (bounds, role) = placement;
        let title = self.layout.label(&model.1.title)?;
        pass.paint.border(bounds, HIGH, LINE)?;
        let heading = Bounds { h: 40, ..bounds };
        pass.paint
            .text(&self.layout, &title, TextStyle::at(heading, 16, INK)?)?;
        let mut node = AccessibleNode::new(role, title, Some(bounds.rect()?));
        let x = if self.rtl() {
            bounds.x + bounds.w - 16 - model.0.bounds.w
        } else {
            bounds.x + 16
        };
        node.children
            .push(self.draw(pass, model.0, (x, bounds.y + 48))?);
        Ok(node)
    }

    /// Emit visual and accessible controls in one pass.
    fn draw(
        &self,
        pass: &mut Pass,
        model: &BoxNode,
        origin: (i64, i64),
    ) -> Result<AccessibleNode, SessionError> {
        let local = model.bounds;
        let b = local.at(local.x + origin.0, local.y + origin.1);
        let mut node = AccessibleNode::new(model.role, model.name.clone(), Some(b.rect()?));
        if let Some(id) = &model.element {
            node.bind(id.clone(), self.nav.focus.as_ref());
            let target = self.nav.targets.get(id);
            let allowed = match target {
                Some(Target::Command(command)) => (self.enabled)(command),
                _ => true,
            };
            node.enabled = allowed && self.nav.state(id) == Availability::Enabled;
            if node.focused {
                pass.paint.ring(b)?;
            }
            pass.paint.hit(b.rect()?);
        }
        self.paint_control(pass, (model, b), &mut node)?;
        for child in &model.children {
            node.children.push(self.draw(pass, child, (b.x, b.y))?);
        }
        Ok(node)
    }

    /// Keep text fields and buttons on the same interface type scale.
    fn paint_control(
        &self,
        pass: &mut Pass,
        item: (&BoxNode, Bounds),
        node: &mut AccessibleNode,
    ) -> Result<(), SessionError> {
        let (model, b) = item;
        let mut ink = INK;
        let mut label = b;
        match model.role {
            Role::Button => {
                let fill = if model.primary { PINE } else { CONTROL };
                if model.primary {
                    ink = WHITE;
                }
                pass.paint.border(b, fill, LINE)?;
            }
            Role::Separator => pass.paint.fill(b, LINE)?,
            Role::TextInput => return self.field_text(pass, b, (node, model)),
            Role::Panel => label.h = 24,
            _ => {}
        }
        let inset = if model.role == Role::Button { 16 } else { 2 };
        pass.paint
            .text(&self.layout, &model.text, TextStyle::at(label, inset, ink)?)
    }

    /// Scroll an active single-line value horizontally to expose its caret.
    fn field_text(
        &self,
        pass: &mut Pass,
        b: Bounds,
        item: (&mut AccessibleNode, &BoxNode),
    ) -> Result<(), SessionError> {
        let (node, model) = item;
        pass.paint.border(b, WHITE, LINE)?;
        let active = self.field.filter(|_| node.focused);
        let (value, caret) = active.map_or_else(|| (model.text.clone(), 0), crate::Field::preview);
        let prefix = value.get(..caret).ok_or(SessionError::Layout)?;
        let width = self.layout.width(prefix)?;
        let inset = 8 - (width + 16 - b.w).max(0);
        let style = TextStyle::at(
            Bounds {
                x: b.x + 1,
                w: b.w - 2,
                ..b
            },
            inset,
            INK,
        )?;
        pass.paint.text(&self.layout, &value, style)?;
        if active.is_some() {
            let cursor = Bounds {
                x: b.x + 1 + width + inset,
                y: b.y + 6,
                w: 1,
                h: 20,
            };
            pass.paint.fill(cursor, INK)?;
            pass.caret = Some(cursor.rect()?);
        }
        node.value = Some(value);
        Ok(())
    }
}

/// Preserve content hierarchy under the canvas without introducing controls.
fn semantic(item: &AccessibilityNode) -> AccessibleNode {
    let mut node = AccessibleNode::new(Role::Label, item.annotation.label.clone(), item.bounds);
    node.children = item.children.iter().map(semantic).collect();
    node
}
