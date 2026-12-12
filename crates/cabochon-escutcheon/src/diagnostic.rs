//! Stable, sortable diagnostic locations independent of the input parsers.

use std::fmt;

use crate::ResourcePath;

/// One-based source coordinates, measured in Unicode scalar values.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct SourceSpan {
    /// One-based line.
    pub line: usize,
    /// One-based column.
    pub column: usize,
}

/// Categories the checker and host can distinguish.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum DiagnosticCode {
    /// I/O or resource limits.
    Source,
    /// Invalid KDL.
    Syntax,
    /// Missing or unsupported version.
    Version,
    /// Unknown or ill-typed declaration.
    Schema,
    /// Identifier or shortcut collision.
    Duplicate,
    /// Missing target.
    Reference,
}

/// A located problem, with no host directory or input excerpts.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Diagnostic {
    /// Bundle-relative name.
    pub file: ResourcePath,
    /// Start of the invalid expression.
    pub span: SourceSpan,
    /// Stable category.
    pub code: DiagnosticCode,
    /// Explanation suitable for the author.
    pub message: String,
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{}:{} {:?} {}",
            self.file.as_str(),
            self.span.line,
            self.span.column,
            self.code,
            self.message
        )
    }
}

/// Independent errors in deterministic presentation order.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CompileDiagnostics(pub Vec<Diagnostic>);
impl std::error::Error for CompileDiagnostics {}
impl fmt::Display for CompileDiagnostics {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for item in &self.0 {
            writeln!(f, "{item}")?;
        }
        Ok(())
    }
}
