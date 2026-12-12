//! A session owns the application and each live window's independent state.

mod editing;
mod events;
mod present;
mod route;
use std::{collections::BTreeMap, sync::Arc};

use cabochon_escutcheon::{CommandId, Localizer, LookupError, MessageArgs, ResourceBundle};
use cabochon_lapidary::{Damage, ResolveError, ResolvedScene, TextLayout};

use crate::{
    Application,
    Element,
    HostEvent,
    Input,
    Overlay,
    ViewContext,
    WindowId,
    navigation::Navigation,
    shell::{HostShell, HostWindowId, ShellError, WindowSpec},
};

/// Creation, delivery or content failure.
#[derive(Debug, thiserror::Error)]
pub enum SessionError {
    /// The measured layout exceeds the supported range.
    #[error("invalid furniture geometry")]
    Layout,
    /// A label could not be measured.
    #[error(transparent)]
    Text(#[from] cabochon_lapidary::TextLayoutError),
    /// An inspector edit failed.
    #[error(transparent)]
    Edit(#[from] crate::EditError),
    /// An application command is missing from the resource bundle.
    #[error("undeclared application command")]
    Command(CommandId),
    /// The resource does not declare the requested surface.
    #[error("unknown window or dialog")]
    Unknown,
    /// A surface was already opened or the host recycled its identifier.
    #[error("duplicate window identity")]
    Duplicate,
    /// Translation failed before presentation.
    #[error(transparent)]
    Message(#[from] LookupError),
    /// The adapter could not perform the requested operation.
    #[error(transparent)]
    Host(#[from] ShellError),
    /// The application returned invalid content.
    #[error(transparent)]
    Content(#[from] ResolveError),
}

/// Continue until the final window closes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SessionStatus {
    /// At least one window is live.
    Running,
    /// No windows remain.
    Finished,
}

/// A synchronous delivery borrows only the current window's host boundary.
struct Delivery<'a> {
    /// Resources for this application.
    bundle: &'a ResourceBundle,
    /// Destination of frames and dispatch reports.
    id: HostWindowId,
    /// Adapter borrowed for this event only.
    shell: &'a mut dyn HostShell,
}

/// State for one logical and host window pair.
struct Surface {
    /// Export commands must see the exact page last delivered to the host.
    document: Option<Arc<crate::DocumentSnapshot>>,
    /// State for the current text input focus visit.
    editor: Option<editing::Editor>,
    /// Logical instance.
    id: WindowId,
    /// Resource key of this window.
    key: String,
    /// Current focus and modality.
    nav: Navigation,
    /// Suppress input after host deactivation.
    focused: bool,
    /// Configuration is supplied by the host before the first frame.
    view: Option<ViewContext>,
    /// Last successfully published frame.
    prior: Option<ResolvedScene>,
    /// Application invalidations awaiting publication. None requests full damage.
    dirty: Option<Damage>,
}

/// Host-independent owner of application policy.
pub struct Session<A> {
    /// Application model.
    app: A,
    /// Compiled resources, including the locale preference order.
    bundle: ResourceBundle,
    /// One text service across every window.
    layout: Arc<dyn TextLayout + Send + Sync>,
    /// Live surfaces.
    windows: BTreeMap<HostWindowId, Surface>,
}

impl<A: Application> Session<A> {
    /// Check required commands before opening a window, e.g. `app.quit`.
    ///
    /// # Errors
    ///
    /// Reject applications requiring absent commands.
    pub fn new(
        app: A,
        bundle: ResourceBundle,
        layout: Arc<dyn TextLayout + Send + Sync>,
    ) -> Result<Self, SessionError> {
        for id in app.commands() {
            if !bundle.declarations.commands.contains_key(id) {
                return Err(SessionError::Command(id.clone()));
            }
        }
        Ok(Self {
            app,
            bundle,
            layout,
            windows: BTreeMap::new(),
        })
    }

    /// Open a declared window, e.g. `session.open("hello", WindowId(1), shell)`.
    ///
    /// # Errors
    ///
    /// Reject an unknown resource, duplicate identity or failed host creation.
    pub fn open(
        &mut self,
        key: &str,
        id: WindowId,
        shell: &mut dyn HostShell,
    ) -> Result<HostWindowId, SessionError> {
        if self.windows.values().any(|w| w.id == id) {
            return Err(SessionError::Duplicate);
        }
        let model = &self.bundle.declarations;
        let window = model.windows.get(key).ok_or(SessionError::Unknown)?;
        let title = self
            .bundle
            .lookup(&window.panel.title, &MessageArgs::new())?
            .text;
        let host = shell.open_window(&WindowSpec { window: id, title })?;
        if self.windows.contains_key(&host) {
            return Err(SessionError::Duplicate);
        }
        self.windows.insert(
            host,
            Surface {
                document: None,
                editor: None,
                id,
                key: key.to_owned(),
                nav: Navigation::new(model, window),
                focused: true,
                view: None,
                prior: None,
                dirty: None,
            },
        );
        Ok(host)
    }

    /// Inspect the application, for example to export its active scene.
    #[must_use]
    pub const fn application(&self) -> &A { &self.app }

    /// Read the focus owner, e.g. after Tab.
    #[must_use]
    pub fn focus(&self, id: HostWindowId) -> Option<&Element> {
        self.windows.get(&id)?.nav.focus.as_ref()
    }

    /// Inspect current field composition, e.g. before an IME commit.
    #[must_use]
    pub fn field(&self, id: HostWindowId) -> Option<&crate::Field> {
        Some(&self.windows.get(&id)?.editor.as_ref()?.field)
    }

    /// Read the active surface, e.g. an About dialog.
    #[must_use]
    pub fn overlay(&self, id: HostWindowId) -> Option<&Overlay> {
        self.windows.get(&id)?.nav.overlay.as_ref()
    }

    /// Handle a single host event, e.g. a close request.
    ///
    /// # Errors
    ///
    /// Report stale surfaces, bad resources and presentation failures. Retry
    /// delivery with a redraw, never by replaying a command.
    pub fn handle(
        &mut self,
        event: HostEvent,
        shell: &mut dyn HostShell,
    ) -> Result<SessionStatus, SessionError> {
        match event {
            HostEvent::Woken(token) => {
                self.app.woken(token);
                for (host, surface) in &mut self.windows {
                    surface.reconcile(&self.app, &self.bundle);
                    surface.sync_editor(&self.app)?;
                    surface.paint(
                        &self.app,
                        self.layout.as_ref(),
                        &mut Delivery {
                            bundle: &self.bundle,
                            id: *host,
                            shell,
                        },
                    )?;
                }
            }
            HostEvent::Window(host, input) => self.deliver(host, input, shell)?,
        }
        Ok(if self.windows.is_empty() {
            SessionStatus::Finished
        } else {
            SessionStatus::Running
        })
    }

    /// Close only those surfaces that the host confirms, even on partial quit.
    fn close(&mut self, id: HostWindowId, shell: &mut dyn HostShell) -> Result<(), SessionError> {
        shell.close_window(id)?;
        self.windows.remove(&id);
        Ok(())
    }

    /// Apply a transition before deciding which surfaces remain live.
    fn deliver(
        &mut self,
        host: HostWindowId,
        input: Input,
        shell: &mut dyn HostShell,
    ) -> Result<(), SessionError> {
        let surface = self.windows.get_mut(&host).ok_or(SessionError::Unknown)?;
        let mut delivery = Delivery {
            bundle: &self.bundle,
            id: host,
            shell,
        };
        let action = if surface.edit(&input, &mut self.app)? {
            None
        } else {
            surface.event(input, &self.app, &self.bundle)
        };
        let effect = if let Some(command) = action {
            surface.route(&command, &mut self.app, &mut delivery)?
        } else {
            Effect::Continue
        };
        surface.reconcile(&self.app, &self.bundle);
        surface.sync_editor(&self.app)?;
        match effect {
            Effect::Continue => surface.paint(&self.app, self.layout.as_ref(), &mut delivery),
            Effect::Close => self.close(host, shell),
            Effect::Quit => {
                for id in self.windows.keys().copied().collect::<Vec<_>>() {
                    self.close(id, shell)?;
                }
                Ok(())
            }
        }
    }
}

/// Session-level lifecycle changes after command handling.
enum Effect {
    /// Keep the active surface.
    Continue,
    /// Close the current window.
    Close,
    /// Close every window.
    Quit,
}
