//! Present a Clerestory application on the host desktop.

mod event_loop;
mod present;
use cabochon_clerestory::{Input, SessionError, shell::Dispatch};
pub use event_loop::{ReplayTrace, run};

/// Select an interactive session or a bounded smoke test.
pub enum Mode {
    /// Continue until the application exits.
    Interactive,
    /// Return after the initial buffer is submitted.
    FirstFrame,
    /// Replay application events through the real display adapter.
    Replay(Vec<Input>),
}

/// Bounded observations of an unattended session.
#[derive(Default)]
pub struct Report {
    /// Number of successfully submitted frames.
    pub frames: u64,
    /// Number of nodes in the first AccessKit update.
    pub accessibility_nodes: usize,
    /// Dispatched commands during replay only.
    pub commands: Vec<Dispatch>,
    /// Semantic transaction fingerprints for replay, in presentation order.
    pub semantics: Vec<u64>,
}

/// Failures returned after leaving the event loop.
#[derive(Debug, thiserror::Error)]
pub enum HostError {
    /// Display server unavailable or native event loop failure.
    #[error("desktop event loop unavailable")]
    Desktop(#[source] Box<dyn std::error::Error>),
    /// Application or presentation failure.
    #[error(transparent)]
    Session(#[from] SessionError),
    /// Bounded replay contract.
    #[error("at most 256 replay events are supported")]
    ReplayLimit,
}

impl Mode {
    /// Bound the dispatch log before opening a desktop connection.
    const fn check(&self) -> Result<(), HostError> {
        if matches!(self,Self::Replay(events) if events.len()>256) {
            return Err(HostError::ReplayLimit);
        }
        Ok(())
    }
}
