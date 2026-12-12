//! Reference host for tests and bounded script transcripts.

use std::{
    collections::{BTreeMap, VecDeque},
    sync::mpsc::{self, Receiver, SyncSender, TrySendError},
};

use super::{
    Dispatch,
    FrameUpdate,
    HostShell,
    HostWindowId,
    SessionWaker,
    ShellError,
    WakeToken,
    WindowSpec,
};

/// Retain only the latest frame for each open window and 256 dispatches.
#[derive(Default)]
pub struct HeadlessShell {
    /// Live surfaces.
    pub windows: BTreeMap<HostWindowId, WindowSpec>,
    /// Latest presented frames.
    pub frames: BTreeMap<HostWindowId, FrameUpdate>,
    /// Most recent command outcomes, also available after close.
    pub log: VecDeque<(HostWindowId, Dispatch)>,
    /// Never recycle a stale event's identifier.
    next: u64,
}

impl HostShell for HeadlessShell {
    fn open_window(&mut self, spec: &WindowSpec) -> Result<HostWindowId, ShellError> {
        self.next = self.next.checked_add(1).ok_or(ShellError::Delivery)?;
        let id = HostWindowId(self.next);
        self.windows.insert(id, spec.clone());
        Ok(id)
    }
    fn present(&mut self, id: HostWindowId, frame: &FrameUpdate) -> Result<(), ShellError> {
        if !self.windows.contains_key(&id) {
            return Err(ShellError::Closed);
        }
        self.frames.insert(id, frame.clone());
        Ok(())
    }
    fn dispatched(&mut self, id: HostWindowId, record: Dispatch) {
        if self.log.len() == 256 {
            self.log.pop_front();
        }
        self.log.push_back((id, record));
    }
    fn close_window(&mut self, id: HostWindowId) -> Result<(), ShellError> {
        self.windows.remove(&id).ok_or(ShellError::Closed)?;
        self.frames.remove(&id);
        Ok(())
    }
}

/// A bounded wake channel. Drop the receiver to end delivery.
#[must_use]
pub fn mailbox() -> (impl SessionWaker, Receiver<WakeToken>) {
    let (sender, receiver) = mpsc::sync_channel(32);
    (Sender(sender), receiver)
}

/// Producers never block the event loop.
struct Sender(SyncSender<WakeToken>);

impl SessionWaker for Sender {
    fn wake(&self, token: WakeToken) -> Result<(), ShellError> {
        self.0.try_send(token).map_err(|error| match error {
            TrySendError::Full(_) => ShellError::Delivery,
            TrySendError::Disconnected(_) => ShellError::Closed,
        })
    }
}
