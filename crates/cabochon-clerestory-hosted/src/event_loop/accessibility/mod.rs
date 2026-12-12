//! Translate a complete frame into one AccessKit transaction.
use std::collections::BTreeMap;

use accesskit::{Action, ActionRequest, Node, NodeId, Role, TreeId, TreeInfo, TreeUpdate};
pub(super) use accesskit_winit::{Adapter, Event, WindowEvent};
use cabochon_clerestory::{AccessibleNode, Input, Role as Source};
use cabochon_lapidary::DeviceMapping;
mod float_boundary;

/// Map every domain role explicitly, including the document canvas.
const fn role(source: Source) -> Role {
    match source {
        Source::Window => Role::Window,
        Source::MenuBar => Role::MenuBar,
        Source::Menu => Role::Menu,
        Source::MenuItem => Role::MenuItem,
        Source::Dialog => Role::Dialog,
        Source::Alert => Role::AlertDialog,
        Source::Button => Role::Button,
        Source::Label => Role::Label,
        Source::TextInput => Role::TextInput,
        Source::Inspector => Role::Pane,
        Source::Panel => Role::Group,
        Source::Canvas => Role::Canvas,
        Source::Status => Role::Status,
        Source::Separator => Role::Splitter,
    }
}

/// Active routes for the current tree. Keep action identities across layout
/// edits, and never reassign a removed button's id to another command.
#[derive(Default)]
pub(super) struct Routes {
    /// Persistent interactive identities.
    targets: BTreeMap<Target, NodeId>,
    /// Latest enabled actions.
    actions: BTreeMap<NodeId, Input>,
    /// Even identifiers belong to controls, odd ones to structural positions.
    next: u64,
}

/// Only these two commands from the session can activate controls.
#[derive(Ord, PartialOrd, Eq, PartialEq)]
enum Target {
    /// Command, field or canvas.
    Control(cabochon_clerestory::Element),
    /// Menu trigger.
    Menu(usize),
}

impl Routes {
    /// Route assistive technology requests through ordinary session inputs.
    pub(super) fn input(&self, request: &ActionRequest) -> Option<Input> {
        if request.target_tree != TreeId::ROOT {
            return None;
        }
        match (request.action, self.actions.get(&request.target_node)?) {
            (Action::Click, input) => Some(input.clone()),
            (Action::Focus, Input::Activate(id)) => Some(Input::Focus(id.clone())),
            _ => None,
        }
    }

    /// Rebuild the visible actions without retaining detached controls.
    pub(super) fn update(&mut self, root: &AccessibleNode, mapping: DeviceMapping) -> TreeUpdate {
        self.actions.clear();
        let mut build = Builder {
            routes: self,
            mapping,
            nodes: Vec::new(),
            focus: NodeId(1),
            position: 1,
        };
        let id = build.visit(root);
        TreeUpdate {
            nodes: build.nodes,
            tree: Some(TreeInfo::new(id)),
            tree_id: TreeId::ROOT,
            focus: build.focus,
        }
    }

    /// Use a fresh identifier when a control first appears.
    fn id(&mut self, action: Option<&Input>, fallback: NodeId) -> NodeId {
        let key = match action {
            Some(Input::Activate(id)) => Target::Control(id.clone()),
            Some(Input::Menu(index)) => Target::Menu(*index),
            _ => return fallback,
        };
        *self.targets.entry(key).or_insert_with(|| {
            self.next += 2;
            NodeId(self.next)
        })
    }
}

/// Each update has its own positional counter for passive nodes.
struct Builder<'a> {
    /// Interactive state.
    routes: &'a mut Routes,
    /// Physical coordinate conversion.
    mapping: DeviceMapping,
    /// Complete parent and child records.
    nodes: Vec<(NodeId, Node)>,
    /// Fallback to the window if no control has focus.
    focus: NodeId,
    /// Next passive node.
    position: u64,
}

impl Builder<'_> {
    /// Add the children in reading order, leaving collapsed menu items hidden.
    fn visit(&mut self, source: &AccessibleNode) -> NodeId {
        let id = self
            .routes
            .id(source.action.as_ref(), NodeId(self.position));
        self.position += 2;
        let mut node = Node::new(role(source.role));
        node.set_label(source.name.clone());
        if source.role == Source::Label {
            node.set_value(source.name.clone());
        }
        if let Some(value) = &source.value {
            node.set_value(value.clone());
        }
        if source.focused {
            self.focus = id;
        }
        if let Some(bounds) = source.bounds {
            node.set_bounds(float_boundary::bounds(self.mapping.snap_out(bounds)));
            self.bind(source, &mut node, id);
        } else if source.role == Source::MenuItem {
            node.set_hidden();
        }
        if !source.enabled {
            node.set_disabled();
        }
        for child in &source.children {
            node.push_child(self.visit(child));
        }
        self.nodes.push((id, node));
        id
    }
    /// Advertise only actions that the session accepts.
    fn bind(&mut self, source: &AccessibleNode, node: &mut Node, id: NodeId) {
        let Some(input) = source.action.as_ref().filter(|_| source.enabled) else {
            return;
        };
        node.add_action(Action::Click);
        if matches!(input, Input::Activate(_)) {
            node.add_action(Action::Focus);
        }
        self.routes.actions.insert(id, input.clone());
    }
}

/// Same-build comparison of complete desktop updates in a bounded replay.
/// The observations are ephemeral and must never be used as document ids.
#[derive(Default)]
pub struct ReplayTrace(Routes);

impl ReplayTrace {
    /// Compare consecutive frames, e.g. `trace.observe(frame)` after Tab.
    #[must_use]
    pub fn observe(&mut self, frame: &cabochon_clerestory::shell::FrameUpdate) -> u64 {
        signature(&self.0.update(&frame.accessibility.root, frame.mapping))
    }
}

/// Hash the exact transaction supplied to the platform without printing labels.
pub(super) fn signature(update: &TreeUpdate) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut state = DefaultHasher::new();
    format!("{update:?}").hash(&mut state);
    state.finish()
}

#[cfg(test)]
mod tests;
