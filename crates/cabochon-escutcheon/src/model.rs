//! Typed resource declarations preserve source order independently of KDL.

use std::collections::BTreeMap;

use crate::{ResourcePath, Shortcut};

/// Application command or standard dialog action.
#[derive(Debug, Clone, Eq, Ord, PartialEq, PartialOrd)]
pub struct CommandId(pub String);

/// A message identifier in the application catalogue.
#[derive(Debug, Clone, Eq, Ord, PartialEq, PartialOrd)]
pub struct StringKey(pub String);

/// Icon name in the bundle.
#[derive(Debug, Clone, Eq, Ord, PartialEq, PartialOrd)]
pub struct IconId(pub String);

/// The values needed to present one command at any invocation site.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CommandSpec {
    /// Stable dispatch name.
    pub id: CommandId,
    /// Visible menu label.
    pub label: StringKey,
    /// Optional help.
    pub tooltip: Option<StringKey>,
    /// Optional accessibility overrides.
    pub accessible: Accessible,
    /// Reusable icon.
    pub icon: Option<IconId>,
    /// Canonical application-wide bindings.
    pub shortcuts: Vec<Shortcut>,
    /// Initial state before context updates.
    pub enabled_by_default: bool,
}

/// Names and descriptions are localized independently.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct Accessible {
    /// Explicit name overriding visible text.
    pub label: Option<StringKey>,
    /// Extra context for assistive technology.
    pub description: Option<StringKey>,
}

/// A single pull-down in an ordered bar.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Menu {
    /// Localized trigger.
    pub label: StringKey,
    /// Commands in display order.
    pub items: Vec<CommandId>,
}

/// Standard modal conventions implemented by Clerestory.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum StandardDialogKind {
    /// Information requiring acknowledgement.
    Alert,
    /// User decision.
    Confirm,
    /// Application details.
    About,
}

/// Alignment within the parent row.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum Align {
    /// Logical start edge.
    Start,
    /// Middle of available space.
    Centre,
    /// Logical end edge.
    End,
}

/// Layout nodes never contain executable actions.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ControlKind {
    /// Vertical flow.
    Column,
    /// Horizontal flow.
    Row(Align),
    /// Static message.
    Label(StringKey),
    /// Action, default and cancellation behaviour.
    Button {
        /// Activation target.
        command: CommandId,
        /// Invoked by Enter.
        default: bool,
        /// Invoked by Escape.
        cancel: bool,
    },
    /// Single-line editor bound to a property.
    TextField(String),
    /// Named property containing a value or field.
    PropertyRow(StringKey),
    /// Visual division.
    Separator,
    /// Flexible whitespace.
    Spacer,
}

/// One ordered subtree shared by inspectors, dialogs and window content.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Control {
    /// Determines allowable children.
    pub kind: ControlKind,
    /// Ordered contents.
    pub children: Vec<Self>,
    /// Localizable annotations.
    pub accessible: Accessible,
}

/// Titled panel with a single layout root.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Panel {
    /// Title shown by the shell.
    pub title: StringKey,
    /// Ordered layout.
    pub root: Control,
}

/// Window furniture and optional inspector.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Window {
    /// Main content.
    pub panel: Panel,
    /// Menu bar identifier.
    pub menu: String,
    /// Inspector identifier.
    pub inspector: Option<String>,
    /// Status message.
    pub status: Option<StringKey>,
}

/// Checked application structure, prior to loading messages and vector data.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct Declarations {
    /// Locations of message references for validation against the base locale.
    pub(crate) messages: Vec<(StringKey, crate::SourceSpan)>,
    /// App commands, excluding standard actions.
    pub commands: BTreeMap<CommandId, CommandSpec>,
    /// Named menu bars.
    pub menus: BTreeMap<String, Vec<Menu>>,
    /// Top-level windows.
    pub windows: BTreeMap<String, Window>,
    /// Dialog layouts and conventions.
    pub dialogs: BTreeMap<String, (StandardDialogKind, Panel)>,
    /// Side panels.
    pub inspectors: BTreeMap<String, Panel>,
    /// SVG assets named by the bundle.
    pub icons: BTreeMap<IconId, ResourcePath>,
}
