//! Validate property types and declare named application resources.

use std::collections::BTreeSet;

use kdl::{KdlNode, KdlValue};

use super::{Code, Parser, Reference, at, builtin, children, site};
use crate::{
    Accessible,
    CommandId,
    CommandSpec,
    IconId,
    ResourcePath,
    Shortcut,
    StandardDialogKind,
    StringKey,
    Window,
};

/// Identifiers are portable tokens, never translated labels or arbitrary paths.
fn valid(id: &str) -> bool {
    id.len() <= 128
        && id.starts_with(|c: char| c.is_ascii_alphabetic())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

impl Parser<'_> {
    /// Reject duplicate properties rather than silently choosing the last one.
    pub(super) fn attributes(&mut self, node: &KdlNode, keys: &[&str], named: bool) {
        let mut seen = BTreeSet::new();
        for entry in node.entries() {
            let name = entry.name().map(kdl::KdlIdentifier::value);
            let permitted = name.map_or(named, |key| keys.contains(&key));
            let plain = permitted && entry.ty().is_none();
            if !plain || !seen.insert(name) {
                self.issue(
                    entry.span().offset(),
                    Code::Schema,
                    "unexpected or repeated attribute",
                );
            }
        }
        if node.ty().is_some() {
            self.issue(at(node), Code::Schema, "type annotations are unsupported");
        }
    }

    /// Read an optional identifier without treating an invalid value as absent.
    pub(super) fn optional(&mut self, node: &KdlNode, key: &str) -> Option<String> {
        let value = node.get(key)?;
        if let Some(id) = value.as_string().filter(|s| valid(s)) {
            if matches!(
                key,
                "label"
                    | "text"
                    | "title"
                    | "status"
                    | "a11y-label"
                    | "a11y-description"
                    | "tooltip"
            ) {
                self.model
                    .messages
                    .push((StringKey(id.into()), self.span(site(node, key))));
            }
            return Some(id.to_owned());
        }
        self.issue(site(node, key), Code::Schema, format!("invalid {key}"));
        None
    }

    /// A missing field is reported at the node itself.
    pub(super) fn required(&mut self, node: &KdlNode, key: &str) -> String {
        if node.get(key).is_none() {
            self.issue(at(node), Code::Schema, format!("missing {key}"));
        }
        self.optional(node, key).unwrap_or_default()
    }

    /// Set defaults only for omitted booleans.
    pub(super) fn flag(&mut self, node: &KdlNode, key: &str, default: bool) -> bool {
        let Some(value) = node.get(key) else {
            return default;
        };
        value.as_bool().unwrap_or_else(|| {
            self.issue(
                site(node, key),
                Code::Schema,
                format!("expected boolean {key}"),
            );
            default
        })
    }

    /// Retain description and name as separate localizable strings.
    pub(super) fn accessible(&mut self, node: &KdlNode) -> Accessible {
        Accessible {
            label: self.optional(node, "a11y-label").map(StringKey),
            description: self.optional(node, "a11y-description").map(StringKey),
        }
    }

    /// Require an application name, with a default for a single menu bar.
    fn name(&mut self, node: &KdlNode) -> Option<String> {
        if node.name().value() == "menu-bar" && node.get(0).is_none() {
            return Some("main".into());
        }
        let name = node
            .get(0)
            .and_then(KdlValue::as_string)
            .filter(|s| valid(s));
        if name.is_none() {
            self.issue(at(node), Code::Schema, "missing or invalid identifier");
        }
        name.map(str::to_owned)
    }

    /// Populate each namespace independently of source order.
    pub(super) fn declare(&mut self, node: &KdlNode) {
        let Some(id) = self.name(node) else {
            return;
        };
        let duplicate = match node.name().value() {
            "command" => self.command(node, CommandId(id.clone())),
            "menu-bar" => self.menu_bar(node, id.clone()),
            "window" => self.window(node, id.clone()),
            "dialog" => self.dialog(node, id.clone()),
            "inspector" => self.inspector(node, id.clone()),
            "icon" => self.icon(node, IconId(id.clone())),
            _ => {
                self.issue(at(node), Code::Schema, "unknown declaration");
                false
            }
        };
        if duplicate {
            self.issue(
                at(node),
                Code::Duplicate,
                format!("duplicate or reserved identifier {id}"),
            );
        }
    }

    /// An icon must name a file inside the icon directory.
    fn icon(&mut self, node: &KdlNode, id: IconId) -> bool {
        self.attributes(node, &["src"], true);
        self.leaf(node);
        let path = node
            .get("src")
            .and_then(KdlValue::as_string)
            .filter(|p| {
                p.starts_with("icons/")
                    && p.rsplit_once('.')
                        .is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("svg"))
            })
            .and_then(|s| ResourcePath::new(s).ok());
        if let Some(file) = path {
            return self.model.icons.insert(id, file).is_some();
        }
        self.issue(site(node, "src"), Code::Schema, "expected icons/name.svg");
        false
    }

    /// One command has a comma-separated list of application-wide chords.
    fn command(&mut self, node: &KdlNode, id: CommandId) -> bool {
        self.attributes(
            node,
            &[
                "label",
                "tooltip",
                "a11y-label",
                "a11y-description",
                "enabled",
                "shortcut",
                "icon",
            ],
            true,
        );
        self.leaf(node);
        let icon = self.optional(node, "icon").map(IconId);
        if let Some(key) = &icon {
            self.refs
                .push((site(node, "icon"), Reference::Icon(key.clone())));
        }
        let spec = CommandSpec {
            id: id.clone(),
            label: StringKey(self.required(node, "label")),
            tooltip: self.optional(node, "tooltip").map(StringKey),
            accessible: self.accessible(node),
            icon,
            enabled_by_default: self.flag(node, "enabled", true),
            shortcuts: self.shortcuts(node),
        };
        builtin(&id.0) || self.model.commands.insert(id, spec).is_some()
    }

    /// A collision reports the original binding and the conflicting location.
    fn shortcuts(&mut self, node: &KdlNode) -> Vec<Shortcut> {
        let Some(value) = node.get("shortcut") else {
            return Vec::new();
        };
        let offset = site(node, "shortcut");
        let mut result = Vec::new();
        for chord in value.as_string().unwrap_or_default().split(',') {
            let Ok(key) = Shortcut::parse(chord) else {
                self.issue(offset, Code::Schema, "invalid shortcut");
                continue;
            };
            if let Some(first) = self.bindings.get(&key) {
                let location = self.span(*first);
                self.issue(
                    offset,
                    Code::Duplicate,
                    format!("{key} first bound at {}:{}", location.line, location.column),
                );
            } else {
                self.bindings.insert(key.clone(), offset);
                result.push(key);
            }
        }
        result
    }

    /// Validate furniture references after parsing the entire application.
    fn window(&mut self, node: &KdlNode, id: String) -> bool {
        self.attributes(node, &["title", "menu", "inspector", "status"], true);
        let menu = self.required(node, "menu");
        self.refs
            .push((site(node, "menu"), Reference::Menu(menu.clone())));
        let inspector = self.optional(node, "inspector");
        if let Some(key) = &inspector {
            self.refs
                .push((site(node, "inspector"), Reference::Inspector(key.clone())));
        }
        let status = self.optional(node, "status").map(StringKey);
        let Some(panel) = self.panel(node) else {
            return false;
        };
        self.model
            .windows
            .insert(
                id,
                Window {
                    panel,
                    menu,
                    inspector,
                    status,
                },
            )
            .is_some()
    }

    /// Record a typed modal convention.
    fn dialog(&mut self, node: &KdlNode, id: String) -> bool {
        self.attributes(node, &["title", "kind"], true);
        let kind = match self.required(node, "kind").as_str() {
            "alert" => StandardDialogKind::Alert,
            "confirm" => StandardDialogKind::Confirm,
            "about" => StandardDialogKind::About,
            _ => {
                self.issue(site(node, "kind"), Code::Schema, "unknown dialog kind");
                return false;
            }
        };
        let Some(panel) = self.panel(node) else {
            return false;
        };
        self.model.dialogs.insert(id, (kind, panel)).is_some()
    }

    /// Inspectors share the layout vocabulary with modal dialogs.
    fn inspector(&mut self, node: &KdlNode, id: String) -> bool {
        self.attributes(node, &["title"], true);
        let Some(panel) = self.panel(node) else {
            return false;
        };
        self.model.inspectors.insert(id, panel).is_some()
    }

    /// Reject nested content in terminal declarations.
    pub(super) fn leaf(&mut self, node: &KdlNode) {
        if !children(node).is_empty() {
            self.issue(at(node), Code::Schema, "unexpected children");
        }
    }
}
