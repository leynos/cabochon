//! Compile application resources into toolkit-independent declarations.

mod source;
pub use source::{DirectorySource, MemorySource, ResourcePath, ResourceReadError, ResourceSource};
mod shortcut;
pub use shortcut::{Shortcut, ShortcutError};

mod model;
pub use model::*;

mod diagnostic;
pub use diagnostic::{CompileDiagnostics, Diagnostic, DiagnosticCode, SourceSpan};
mod parse;
pub use parse::parse_manifest;
