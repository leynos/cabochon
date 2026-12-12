//! Application sessions shared by desktop and scripted shells.

mod application;
mod navigation;
mod observe;
mod session;
pub mod shell;

pub use application::*;
pub use navigation::{Availability, Element, Overlay, Target};
pub use observe::describe_command_metrics;
pub use session::{Session, SessionError, SessionStatus};
pub use shell::{HostEvent, Input};

mod text_input;
pub use text_input::{EditError, Field, ImeEvent};
mod accessibility;
mod furniture;
mod layout;
pub use accessibility::{AccessibilityTree, AccessibleNode, Role};
