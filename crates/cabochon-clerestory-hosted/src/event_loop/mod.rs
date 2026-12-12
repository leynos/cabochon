//! Bind session delivery to the active desktop event loop.
mod accessibility;
pub use accessibility::ReplayTrace;
mod float_boundary;
mod input;
mod window;

use accessibility::{Event, WindowEvent as Request};
use cabochon_clerestory::{
    Application,
    HostEvent,
    Input,
    Session,
    SessionError,
    SessionStatus,
    WindowId,
};
use window::{Desktop, Host, ID};
use winit::{
    application::ApplicationHandler,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, EventLoop},
    window::WindowId as NativeId,
};

use crate::{HostError, Mode, Report};

/// Group startup and runtime failures while preserving a stable category.
fn unavailable(error: winit::error::EventLoopError) -> HostError {
    tracing::warn!(category=?std::mem::discriminant(&error),"desktop event loop unavailable");
    HostError::Desktop(Box::new(error))
}

/// Open one declared application window on the main thread. For example,
/// `run(&mut session, "hello", Mode::FirstFrame)?` presents once and exits.
/// Call only once per process, as required by the native event loop.
///
/// # Errors
///
/// Report display, replay, application and presentation failures to the caller.
pub fn run<A: Application>(
    session: &mut Session<A>,
    key: &str,
    mode: Mode,
) -> Result<Report, HostError> {
    mode.check()?;
    let events = EventLoop::<Event>::with_user_event()
        .build()
        .map_err(unavailable)?;
    let desk = Desktop {
        proxy: events.create_proxy(),
        live: None,
        report: Report::default(),
        recording: matches!(mode, Mode::Replay(_)),
    };
    let mut driver = Driver {
        session,
        key,
        mode,
        desk,
        error: None,
    };
    events.run_app(&mut driver).map_err(unavailable)?;
    if let Some(error) = driver.error {
        return Err(error.into());
    }
    Ok(driver.desk.report)
}

/// One event loop handles interactive and scripted operation.
struct Driver<'a, A> {
    /// Application state remains available to the caller after shutdown.
    session: &'a mut Session<A>,
    /// Declared resource key.
    key: &'a str,
    /// Replay or normal operation.
    mode: Mode,
    /// Native handles.
    desk: Desktop,
    /// Return the first delivery failure after stopping.
    error: Option<SessionError>,
}

impl<A: Application> Driver<'_, A> {
    /// Never retry a failed command.
    fn deliver(&mut self, events: &ActiveEventLoop, input: Input) -> bool {
        let mut host = Host {
            events,
            desk: &mut self.desk,
        };
        match self.session.handle(HostEvent::Window(ID, input), &mut host) {
            Ok(SessionStatus::Running) => return true,
            Ok(SessionStatus::Finished) => {}
            Err(error) => self.error = Some(error),
        }
        events.exit();
        false
    }

    /// Stop at the first close or failed command.
    fn replay(&mut self, events: &ActiveEventLoop, inputs: Vec<Input>) {
        for input in inputs {
            if !self.deliver(events, input) {
                break;
            }
        }
    }

    /// Run the script only after a real buffer has been accepted.
    fn ready(&mut self, events: &ActiveEventLoop) {
        if self.desk.report.frames == 0 {
            return;
        }
        match std::mem::replace(&mut self.mode, Mode::Interactive) {
            Mode::Interactive => return,
            Mode::FirstFrame => {}
            Mode::Replay(inputs) => self.replay(events, inputs),
        }
        events.exit();
    }
}

impl<A: Application> ApplicationHandler<Event> for Driver<'_, A> {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.desk.live.is_some() {
            return;
        }
        let mut host = Host {
            events,
            desk: &mut self.desk,
        };
        if let Err(error) = self.session.open(self.key, WindowId(1), &mut host) {
            self.error = Some(error);
            events.exit();
        }
    }

    fn window_event(&mut self, events: &ActiveEventLoop, id: NativeId, event: WindowEvent) {
        let Some(native) = self.desk.live.as_mut().filter(|n| n.window.id() == id) else {
            return;
        };
        native.adapter.process_event(&native.window, &event);
        if events.exiting() {
            return;
        }
        let editing = self.session.field(ID).is_some();
        if let Some(input) = input::translate(native, event, editing)
            && self.deliver(events, input)
        {
            self.ready(events);
        }
    }

    fn user_event(&mut self, events: &ActiveEventLoop, event: Event) {
        let Some(native) = self
            .desk
            .live
            .as_mut()
            .filter(|n| n.window.id() == event.window_id)
        else {
            return;
        };
        match event.window_event {
            Request::InitialTreeRequested => {
                native.publish(None);
            }
            Request::ActionRequested(action) => {
                if let Some(input) = native.routes.input(&action) {
                    self.deliver(events, input);
                }
            }
            Request::AccessibilityDeactivated => {}
        }
    }
}

#[cfg(test)]
mod tests;
