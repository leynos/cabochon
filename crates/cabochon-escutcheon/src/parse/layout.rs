//! Ordered menus and declarative layout trees, independent of measurement.

use kdl::KdlNode;

use super::{Code, Parser, Reference, at, children, site};
use crate::{Align, CommandId, Control, ControlKind as Kind, Menu, Panel, StringKey};

impl Parser<'_> {
    /// Remember each menu or button use site separately.
    fn target(&mut self, node: &KdlNode) -> CommandId {
        let id = CommandId(self.required(node, "command"));
        self.refs
            .push((site(node, "command"), Reference::Command(id.clone())));
        id
    }

    /// Preserve menu order and reject empty bars.
    pub(super) fn menu_bar(&mut self, node: &KdlNode, id: String) -> bool {
        self.attributes(node, &[], true);
        let mut menus = Vec::new();
        for child in children(node) {
            if child.name().value() == "menu" {
                menus.push(self.menu(child));
            } else {
                self.issue(at(child), Code::Schema, "expected menu");
            }
        }
        if menus.is_empty() {
            self.issue(at(node), Code::Schema, "empty menu bar");
        }
        self.model.menus.insert(id, menus).is_some()
    }

    /// Menu commands may be declared after the bar.
    fn menu(&mut self, node: &KdlNode) -> Menu {
        self.attributes(node, &["label"], false);
        let label = StringKey(self.required(node, "label"));
        let mut items = Vec::new();
        for item in children(node) {
            self.attributes(item, &["command"], false);
            self.leaf(item);
            if item.name().value() != "item" {
                self.issue(at(item), Code::Schema, "expected item");
            }
            items.push(self.target(item));
        }
        if items.is_empty() {
            self.issue(at(node), Code::Schema, "empty menu");
        }
        Menu { label, items }
    }

    /// A single layout root keeps panel sizing deterministic.
    pub(super) fn panel(&mut self, node: &KdlNode) -> Option<Panel> {
        let title = StringKey(self.required(node, "title"));
        let [root] = children(node) else {
            self.issue(at(node), Code::Schema, "expected one layout root");
            return None;
        };
        Some(Panel {
            title,
            root: self.control(root, 0)?,
        })
    }

    /// Bound recursion before translating subtrees.
    fn control(&mut self, node: &KdlNode, depth: u8) -> Option<Control> {
        if depth >= 16 {
            self.issue(at(node), Code::Source, "layout too deep");
            return None;
        }
        let kind = self.kind(node)?;
        let accessible = self.accessible(node);
        let contents = children(node);
        match kind {
            Kind::Column | Kind::Row(_) => {}
            Kind::PropertyRow(_)
                if contents.len() == 1
                    && matches!(contents.first()?.name().value(), "text-field" | "label") => {}
            Kind::PropertyRow(_) => self.issue(at(node), Code::Schema, "expected property value"),
            Kind::TextField(_) if accessible.label.is_none() => {
                self.issue(at(node), Code::Schema, "text field requires a11y-label");
            }
            _ => self.leaf(node),
        }
        let children = contents
            .iter()
            .filter_map(|child| self.control(child, depth + 1))
            .collect();
        Some(Control {
            kind,
            children,
            accessible,
        })
    }

    /// Separate permitted attributes from their typed interpretation.
    fn kind(&mut self, node: &KdlNode) -> Option<Kind> {
        let name = node.name().value();
        let mut keys = vec!["a11y-label", "a11y-description"];
        let kind = match name {
            "column" => Kind::Column,
            "row" => {
                keys.push("align");
                Kind::Row(self.alignment(node))
            }
            "label" => {
                keys.push("text");
                Kind::Label(StringKey(self.required(node, "text")))
            }
            "button" => {
                keys.extend(["command", "default", "cancel"]);
                self.button(node)
            }
            "text-field" => {
                keys.push("property");
                Kind::TextField(self.required(node, "property"))
            }
            "property-row" => {
                keys.push("label");
                Kind::PropertyRow(StringKey(self.required(node, "label")))
            }
            "spacer" => Kind::Spacer,
            "separator" => Kind::Separator,
            _ => {
                self.issue(at(node), Code::Schema, "unknown layout control");
                return None;
            }
        };
        self.attributes(node, &keys, false);
        Some(kind)
    }

    /// Logical edges adapt to right-to-left layout.
    fn alignment(&mut self, node: &KdlNode) -> Align {
        match self.optional(node, "align").as_deref() {
            None | Some("start") => Align::Start,
            Some("centre") => Align::Centre,
            Some("end") => Align::End,
            _ => {
                self.issue(site(node, "align"), Code::Schema, "unknown alignment");
                Align::Start
            }
        }
    }

    /// A command cannot both confirm and cancel a decision.
    fn button(&mut self, node: &KdlNode) -> Kind {
        let default = self.flag(node, "default", false);
        let cancel = self.flag(node, "cancel", false);
        if default && cancel {
            self.issue(at(node), Code::Schema, "ambiguous dialog button");
        }
        Kind::Button {
            command: self.target(node),
            default,
            cancel,
        }
    }
}
