//! Host-neutral window and event contracts.

use cabochon_escutcheon::CommandId;
use cabochon_lapidary::{Damage, DeviceMapping, ResolvedScene, Scale120};

use crate::{Availability, CommandOutcome, DeviceSize, Element, Responder, WindowId};

pub mod headless;

/// Identity allocated by the host for the lifetime of an open surface.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Ord, PartialOrd)]
pub struct HostWindowId(pub u64);

/// Opening request with a localized title.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct WindowSpec {
    /// Session identity.
    pub window: WindowId,
    /// Visible name.
    pub title: String,
}

/// Host delivery failure.
#[derive(Debug, Clone, Copy, Eq, PartialEq, thiserror::Error)]
pub enum ShellError {
    /// No such window or event loop.
    #[error("host surface unavailable")]
    Closed,
    /// Native presentation or allocation failed.
    #[error("host delivery failed")]
    Delivery,
}

/// A host wake-up identifies pending application work without carrying data.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct WakeToken(pub u64);

/// Implement with a host event-loop proxy or a bounded test mailbox.
pub trait SessionWaker: Send + Sync {
    /// Schedule a token, for example after a background job finishes.
    ///
    /// # Errors
    ///
    /// Report a full or closed queue.
    fn wake(&self, token: WakeToken) -> Result<(), ShellError>;
}

/// A successful offer to a responder, independent of input device.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Dispatch {
    /// Requested action.
    pub command: CommandId,
    /// Recipient that consumed the request, or none after all declined.
    pub responder: Option<Responder>,
    /// Result of the offer.
    pub outcome: CommandOutcome,
}

/// Scene update for a single native surface.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct FrameUpdate {
    /// Same document supplied to export and display.
    pub document: std::sync::Arc<cabochon_lapidary::scene::Scene>,
    /// Accessibility hierarchy corresponding to this frame.
    pub accessibility: crate::AccessibilityTree,
    /// Input method insertion rectangle in surface pixels.
    pub cursor: Option<cabochon_lapidary::PixelRect>,
    /// Resolved geometry and text, independent of a rendering engine.
    pub scene: ResolvedScene,
    /// Requested invalidation in scene coordinates.
    pub damage: Damage,
    /// Host scale and origin.
    pub mapping: DeviceMapping,
}

/// A host owns each surface from successful open to successful close.
pub trait HostShell {
    /// Open a surface, for example for the first application window.
    ///
    /// # Errors
    ///
    /// Report creation failure without retaining a surface.
    fn open_window(&mut self, spec: &WindowSpec) -> Result<HostWindowId, ShellError>;
    /// Replace the previous frame, for example on a scale change.
    ///
    /// # Errors
    ///
    /// Preserve the previous frame on failure.
    fn present(&mut self, id: HostWindowId, frame: &FrameUpdate) -> Result<(), ShellError>;
    /// Observe a command result, for example in a script transcript.
    fn dispatched(&mut self, id: HostWindowId, record: Dispatch);
    /// Close one surface, for example after a successful close request.
    ///
    /// # Errors
    ///
    /// Retain ownership if the host cannot close the surface.
    fn close_window(&mut self, id: HostWindowId) -> Result<(), ShellError>;
}

/// Events produced by one window.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum Input {
    /// Host composition, e.g. preedit or commit.
    Ime(crate::ImeEvent),
    /// Direct keyboard text outside host composition.
    Text(String),
    /// Resize or change monitor.
    Configure(DeviceSize, Scale120),
    /// Ask the application before closing.
    Close,
    /// Logical chord and optional Latin-layout equivalent.
    Key(String, Option<String>),
    /// Focus a control after hit testing.
    Focus(Element),
    /// Activate a control after hit testing.
    Activate(Element),
    /// Open a menu by declaration position.
    Menu(usize),
    /// Reconcile a control after an application state change.
    Availability(Element, Availability),
    /// Host focus changed.
    Focused(bool),
    /// Request another presentation.
    Redraw,
}

/// Events delivered to a session.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum HostEvent {
    /// Surface-specific event.
    Window(HostWindowId, Input),
    /// Background work became available.
    Woken(WakeToken),
}
