//! Named application controls, window-local bounds and host actions.

use cabochon_lapidary::{Point, Rect};

use crate::{Element, Input};

/// Semantic purpose mapped by each shell adapter.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Role {
    /// Top-level application surface.
    Window,
    /// Horizontal strip of menus.
    MenuBar,
    /// Pull-down trigger.
    Menu,
    /// Menu command.
    MenuItem,
    /// Modal surface.
    Dialog,
    /// Urgent modal surface.
    Alert,
    /// Pressable action.
    Button,
    /// Non-editable text.
    Label,
    /// Editable single-line value.
    TextInput,
    /// Logical group.
    Panel,
    /// Property editor pane.
    Inspector,
    /// Application document.
    Canvas,
    /// Window status.
    Status,
    /// Non-interactive divider.
    Separator,
}

/// Named control or group with ordered children. Ownership encodes parentage.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AccessibleNode {
    /// Host-neutral semantics.
    pub role: Role,
    /// Localized name.
    pub name: String,
    /// Text entry value including provisional composition.
    pub value: Option<String>,
    /// Bounds in window coordinates. Absent for collapsed menu items.
    pub bounds: Option<Rect>,
    /// Action delivered through the same path as pointer activation.
    pub action: Option<Input>,
    /// Whether input is permitted.
    pub enabled: bool,
    /// Keyboard focus.
    pub focused: bool,
    /// Reading order, independent of writing direction.
    pub children: Vec<Self>,
}

/// Exactly one root for each presented frame.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AccessibilityTree {
    /// Window and its descendants.
    pub root: AccessibleNode,
}

impl AccessibleNode {
    /// Find the foremost active target, for example a dialog button.
    #[must_use]
    pub fn hit(&self, point: Point) -> Option<Input> {
        if !self.enabled {
            return None;
        }
        let child = self.children.iter().rev().find_map(|item| item.hit(point));
        child.or_else(|| {
            self.bounds
                .filter(|r| r.contains(point))
                .and_then(|_| self.action.clone())
        })
    }

    /// Initial state before placing the node in a parent.
    pub(crate) const fn new(role: Role, name: String, bounds: Option<Rect>) -> Self {
        Self {
            role,
            name,
            bounds,
            value: None,
            action: None,
            enabled: true,
            focused: false,
            children: Vec::new(),
        }
    }

    /// Route an interactive node to an existing focus stop.
    pub(crate) fn bind(&mut self, element: Element, focus: Option<&Element>) {
        self.focused = focus == Some(&element);
        self.action = Some(Input::Activate(element));
    }
}
