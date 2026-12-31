//! Scope traversal to the frontmost surface of one window.

use std::collections::BTreeMap;

use cabochon_escutcheon::{CommandId, Control, ControlKind, Declarations, Window};

/// Stable in declaration order, including disabled controls.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Element {
    /// Application content.
    Canvas,
    /// Interactive control in the window body.
    Body(usize),
    /// Interactive control in the inspector.
    Inspector(usize),
    /// A control in a named modal.
    Dialog(String, usize),
    /// Menu and item positions.
    Item(usize, usize),
}

/// A control's semantic activation target.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Target {
    /// Present application content.
    Canvas,
    /// Dispatch through the current responder chain.
    Command(CommandId),
    /// Edit one property of the active inspector model.
    Field(String),
}

/// Whether a control participates in traversal and activation.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Availability {
    /// Drawn and available.
    #[default]
    Enabled,
    /// Drawn and unavailable.
    Disabled,
    /// Absent from layout and traversal.
    Hidden,
}

/// Frontmost surface. Saving focus separately avoids hidden transfer on Tab.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Overlay {
    /// Modal resource key.
    Dialog(String),
    /// Menu position in reading order.
    Menu(usize),
}

/// Per-window focus memory and declaration order.
#[derive(Debug)]
pub(crate) struct Navigation {
    /// All interactive controls, keyed independently of their enabled state.
    pub targets: BTreeMap<Element, Target>,
    /// Per-instance overrides.
    overrides: BTreeMap<Element, Availability>,
    /// Active surface above the window.
    pub overlay: Option<Overlay>,
    /// Saved owner below a transient surface.
    saved: Option<Element>,
    /// Current owner, if any.
    pub focus: Option<Element>,
    /// Inspector visibility.
    pub inspector: bool,
}

impl Navigation {
    /// Register every potential stop before the first interaction.
    pub fn new(model: &Declarations, window: &Window) -> Self {
        let mut targets = BTreeMap::from([(Element::Canvas, Target::Canvas)]);
        register(&mut targets, &window.panel.root, Element::Body);
        let inspector = window
            .inspector
            .as_ref()
            .and_then(|key| model.inspectors.get(key));
        if let Some(panel) = inspector {
            register(&mut targets, &panel.root, Element::Inspector);
        }
        for (key, (_, panel)) in &model.dialogs {
            register(&mut targets, &panel.root, |i| {
                Element::Dialog(key.clone(), i)
            });
        }
        for (index, menu) in model
            .menus
            .get(&window.menu)
            .into_iter()
            .flatten()
            .enumerate()
        {
            for (item, id) in menu.items.iter().enumerate() {
                targets.insert(Element::Item(index, item), Target::Command(id.clone()));
            }
        }
        Self {
            targets,
            overrides: BTreeMap::new(),
            overlay: None,
            saved: None,
            focus: Some(Element::Canvas),
            inspector: inspector.is_some(),
        }
    }

    /// Window controls remain drawn beneath overlays but cannot own focus.
    fn active(&self, element: &Element) -> bool {
        match (&self.overlay, element) {
            (None, Element::Body(_) | Element::Canvas) => true,
            (None, Element::Inspector(_)) => self.inspector,
            (Some(Overlay::Dialog(key)), Element::Dialog(id, _)) => key == id,
            (Some(Overlay::Menu(key)), Element::Item(id, _)) => key == id,
            _ => false,
        }
    }

    /// Keep the overlay return address through lateral menu changes.
    pub fn open(&mut self, overlay: Overlay) {
        if self.overlay.is_none() {
            self.saved = self.focus.take();
        }
        self.overlay = Some(overlay);
        self.focus = None;
    }

    /// Restore the prior owner before reconciling changes to its availability.
    pub fn dismiss(&mut self) {
        if self.overlay.take().is_some() {
            self.focus = self.saved.take();
        }
    }

    /// Look up presentation policy even for a background control.
    pub fn state(&self, id: &Element) -> Availability {
        self.overrides.get(id).copied().unwrap_or_default()
    }

    /// Keep invalid pointer targets from growing the state table.
    pub fn set(&mut self, id: Element, state: Availability) {
        if self.targets.contains_key(&id) {
            self.overrides.insert(id, state);
        }
    }

    /// Compute focus candidates once for an event, including command state.
    pub fn stops(&self, enabled: impl Fn(&CommandId) -> bool) -> Vec<Element> {
        self.targets
            .iter()
            .filter(|(id, _)| self.active(id))
            .filter(|(id, _)| self.state(id) == Availability::Enabled)
            .filter(|(_, target)| match target {
                Target::Command(command) => enabled(command),
                _ => true,
            })
            .map(|(id, _)| id.clone())
            .collect()
    }
}

/// Cycle in either reading direction, including empty and singleton surfaces.
pub(crate) fn step(stops: &[Element], owner: Option<&Element>, reverse: bool) -> Option<Element> {
    let index = stops.iter().position(|id| Some(id) == owner);
    if reverse {
        index
            .and_then(|i| i.checked_sub(1))
            .and_then(|i| stops.get(i))
            .or_else(|| stops.last())
            .cloned()
    } else {
        index
            .and_then(|i| stops.get(i + 1))
            .or_else(|| stops.first())
            .cloned()
    }
}

/// Number only interactive descendants so static text cannot receive input.
fn register(
    targets: &mut BTreeMap<Element, Target>,
    control: &Control,
    key: impl Fn(usize) -> Element,
) {
    let mut stack = vec![control];
    let mut index = 0;
    while let Some(node) = stack.pop() {
        stack.extend(node.children.iter().rev());
        let target = match &node.kind {
            ControlKind::Button { command, .. } => Target::Command(command.clone()),
            ControlKind::TextField(name) => Target::Field(name.clone()),
            _ => continue,
        };
        targets.insert(key(index), target);
        index += 1;
    }
}
