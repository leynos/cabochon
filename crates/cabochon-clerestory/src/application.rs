//! The application boundary contains no host handles or renderer types.

use std::{collections::BTreeMap, sync::Arc};

use cabochon_escutcheon::{CommandId, StandardDialogKind};
use cabochon_lapidary::{Rect, Scale120, scene::Scene};

use crate::Element;

/// Application window identity, independent of a host handle.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Ord, PartialOrd)]
pub struct WindowId(pub u32);

/// Physical surface size in pixels.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct DeviceSize {
    /// Horizontal extent.
    pub width: u32,
    /// Vertical extent.
    pub height: u32,
}

/// Current window configuration for building content.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct ViewContext {
    /// Target window.
    pub window: WindowId,
    /// Drawable extent.
    pub size: DeviceSize,
    /// Physical device factor in units of 1/120.
    pub scale: Scale120,
}

/// Application-issued content change marker.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ContentRevision(pub u64);

/// A consistent, immutable snapshot for presentation and export.
#[derive(Clone, Debug)]
pub struct ContentFrame {
    /// Retained content.
    pub scene: Arc<Scene>,
    /// Revision of this snapshot.
    pub revision: ContentRevision,
}

/// Text properties keyed by the inspector resource's property names.
pub type InspectorModel = BTreeMap<String, String>;

/// A possible command recipient.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum Responder {
    /// The control that held focus when the command arrived.
    Focused(Element),
    /// The modal surface.
    Dialog,
    /// The originating window.
    Window,
    /// Last application-level handler.
    Application,
}

/// A command request may be declined, handled or vetoed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CommandOutcome {
    /// Open a specific declared dialog by resource key.
    Panel(&'static str),
    /// Offer to the next responder.
    Pass,
    /// Consumed without closing this window.
    Handled,
    /// Refuse a request, including window closure.
    Veto,
    /// Open the declared dialog of this kind.
    Dialog(StandardDialogKind),
    /// Toggle the inspector in this window.
    Inspector,
    /// End the application session.
    Quit,
}

/// Effects requested by a responder are collected before returning to the shell.
pub struct CommandContext {
    /// Document from the last successful presentation.
    pub document: Option<Arc<DocumentSnapshot>>,
    /// Originating window.
    pub window: WindowId,
    /// Destination within this window.
    pub responder: Responder,
    /// None requests full repaint after 64 distinct requests.
    pub(crate) dirty: Option<Vec<Rect>>,
}

impl CommandContext {
    /// Request repaint of a scene region, for example the edited greeting.
    pub fn invalidate(&mut self, area: Rect) {
        if let Some(regions) = &mut self.dirty {
            if regions.len() == 64 {
                self.dirty = None;
            } else {
                regions.push(area);
            }
        }
    }
}

/// Implement command handlers and return scenes without direct host access.
pub trait Application {
    /// Override a dynamic label, e.g. the export status after publication.
    fn label(&self, _window: WindowId, _key: &cabochon_escutcheon::StringKey) -> Option<String> {
        None
    }
    /// Accept a committed property edit, e.g. the inspector greeting.
    ///
    /// # Errors
    ///
    /// Reject without modifying the model if the property is read-only.
    fn set_property(
        &mut self,
        _window: WindowId,
        _key: &str,
        _value: &str,
    ) -> Result<(), crate::EditError> {
        Err(crate::EditError::Rejected)
    }
    /// Consume a wake token, for example to drain a completed job.
    fn woken(&mut self, _token: crate::shell::WakeToken) {}
    /// Commands required by the application, for example `app.quit`.
    fn commands(&self) -> &[CommandId];
    /// Return whether a command can run, for example when a selection exists.
    fn enabled(&self, command: &CommandId) -> bool;
    /// Handle or decline a request, for example veto a close with unsaved work.
    fn handle_command(
        &mut self,
        command: &CommandId,
        context: &mut CommandContext,
    ) -> CommandOutcome;
    /// Build a snapshot for a view, or return no content for an empty window.
    fn content(&self, view: &ViewContext) -> Option<ContentFrame>;
    /// Return bound inspector values, for example the greeting.
    fn inspector(&self, window: WindowId) -> Option<InspectorModel>;
}

/// Presentation-independent page and its controls at document coordinates.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DocumentSnapshot {
    /// Retained page shared by screen and exports.
    pub scene: Arc<Scene>,
    /// Semantic controls before translation to window coordinates.
    pub controls: crate::AccessibleNode,
}
