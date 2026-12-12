//! Native resources for the lifetime of one session window.

use std::sync::Arc;

use cabochon_clerestory::{
    AccessibilityTree,
    Input,
    shell::{Dispatch, FrameUpdate, HostShell, HostWindowId, ShellError, WindowSpec},
};
use cabochon_lapidary::{DeviceMapping, DevicePoint};
use winit::{
    dpi::{LogicalSize, PhysicalPosition, PhysicalSize},
    event_loop::{ActiveEventLoop, EventLoopProxy},
    keyboard::ModifiersState,
    window::Window,
};

use super::accessibility::{Adapter, Event, Routes};
use crate::{Report, present::Display};

/// State retained between host callbacks.
pub(super) struct Desktop {
    /// Event port for assistive technology.
    pub proxy: EventLoopProxy<Event>,
    /// Surface exists only until a successful close.
    pub live: Option<Native>,
    /// Bounded smoke test observations.
    pub report: Report,
    /// Command retention is limited to scripted playback.
    pub recording: bool,
}

/// Borrow the active event loop only during a callback.
pub(super) struct Host<'a> {
    /// Window creation authority.
    pub events: &'a ActiveEventLoop,
    /// Persistent host data.
    pub desk: &'a mut Desktop,
}

/// The hosted entry point runs one resource window per process.
pub(super) const ID: HostWindowId = HostWindowId(1);

/// Per-window platform bindings.
pub(super) struct Native {
    /// Display and semantic adapters drop before the window.
    display: Display,
    /// Platform accessibility transport.
    pub adapter: Adapter,
    /// Most recent actions.
    pub routes: Routes,
    /// Last successful hit test data.
    pub tree: Option<(AccessibilityTree, DeviceMapping)>,
    /// Modifier state from the active keyboard.
    pub modifiers: ModifiersState,
    /// Pointer in physical pixels, cleared on leave.
    pub pointer: Option<DevicePoint>,
    /// Native handle shared with the raster adapter.
    pub window: Arc<Window>,
}

impl Native {
    /// Bind accessibility before the first visibility notification.
    fn open(
        events: &ActiveEventLoop,
        proxy: EventLoopProxy<Event>,
        spec: &WindowSpec,
    ) -> Result<Self, ShellError> {
        let attributes = Window::default_attributes()
            .with_title(&spec.title)
            .with_visible(false)
            .with_inner_size(LogicalSize::new(1080u32, 640u32))
            .with_min_inner_size(LogicalSize::new(720u32, 360u32));
        let window = Arc::new(
            events
                .create_window(attributes)
                .map_err(crate::present::delivery)?,
        );
        let adapter = Adapter::with_event_loop_proxy(events, &window, proxy);
        let display = Display::new(window.clone())?;
        window.set_visible(true);
        window.request_redraw();
        Ok(Self {
            display,
            adapter,
            routes: Routes::default(),
            tree: None,
            modifiers: ModifiersState::empty(),
            pointer: None,
            window,
        })
    }

    /// Re-send the current semantics after an asynchronous activation request.
    pub fn publish(&mut self, trace: Option<&mut Vec<u64>>) -> usize {
        let Some((tree, mapping)) = &self.tree else {
            return 0;
        };
        let update = self.routes.update(&tree.root, *mapping);
        let count = update.nodes.len();
        if let Some(log) = trace {
            log.push(super::accessibility::signature(&update));
        }
        self.adapter.update_if_active(|| update);
        count
    }

    /// Resolve the current pointer against the last committed scene.
    pub fn click(&self) -> Option<Input> {
        let (tree, mapping) = self.tree.as_ref()?;
        tree.root.hit(mapping.device_to_scene(self.pointer?).ok()?)
    }

    /// Notify the input method after focus and caret movement.
    fn caret(&self, frame: &FrameUpdate) -> Result<(), ShellError> {
        self.window.set_ime_allowed(frame.cursor.is_some());
        if let Some(rect) = frame.cursor {
            let x = i32::try_from(rect.left).map_err(crate::present::delivery)?;
            let y = i32::try_from(rect.top).map_err(crate::present::delivery)?;
            let w = u32::try_from(rect.right - rect.left).map_err(crate::present::delivery)?;
            let h = u32::try_from(rect.bottom - rect.top).map_err(crate::present::delivery)?;
            self.window
                .set_ime_cursor_area(PhysicalPosition::new(x, y), PhysicalSize::new(w, h));
        }
        Ok(())
    }
}

impl HostShell for Host<'_> {
    fn open_window(&mut self, spec: &WindowSpec) -> Result<HostWindowId, ShellError> {
        if self.desk.live.is_some() {
            return Err(ShellError::Delivery);
        }
        self.desk.live = Some(Native::open(self.events, self.desk.proxy.clone(), spec)?);
        Ok(ID)
    }
    fn present(&mut self, _: HostWindowId, frame: &FrameUpdate) -> Result<(), ShellError> {
        let live = self.desk.live.as_mut().ok_or(ShellError::Closed)?;
        live.caret(frame)?;
        live.display.paint(&live.window, frame)?;
        live.tree = Some((frame.accessibility.clone(), frame.mapping));
        let trace = self
            .desk
            .recording
            .then_some(&mut self.desk.report.semantics);
        let count = live.publish(trace);
        let report = &mut self.desk.report;
        if report.frames == 0 {
            report.accessibility_nodes = count;
        }
        report.frames += 1;
        Ok(())
    }
    fn dispatched(&mut self, _: HostWindowId, record: Dispatch) {
        if self.desk.recording {
            self.desk.report.commands.push(record);
        }
    }
    fn close_window(&mut self, _: HostWindowId) -> Result<(), ShellError> {
        self.desk.live.take().ok_or(ShellError::Closed)?;
        Ok(())
    }
}
