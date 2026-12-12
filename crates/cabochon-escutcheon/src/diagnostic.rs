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
    /// Translation or locale error.
    Locale,
    /// Unsupported or malformed icon.
    Icon,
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

impl Diagnostic {
    /// Errors without a narrower token name the start of the relevant file.
    pub(crate) fn at_start(file: &ResourcePath, code: DiagnosticCode, message: &str) -> Self {
        Self {
            file: file.clone(),
            span: SourceSpan { line: 1, column: 1 },
            code,
            message: message.into(),
        }
    }

    /// Attach translation and icon failures to their original input coordinates.
    pub(crate) fn located(
        file: &ResourcePath,
        (text, offset): (&str, usize),
        code: DiagnosticCode,
        message: &str,
    ) -> Self {
        let prefix = text.get(..offset).unwrap_or_default();
        let line = prefix.matches('\n').count() + 1;
        let column = prefix
            .rsplit('\n')
            .next()
            .unwrap_or_default()
            .chars()
            .count()
            + 1;
        Self {
            span: SourceSpan { line, column },
            ..Self::at_start(file, code, message)
        }
    }

    /// An ill-formed application directory has no particular input file.
    pub(crate) fn root(message: &str) -> Self {
        Self::at_start(&ResourcePath::default(), DiagnosticCode::Source, message)
    }

    /// Do not disclose the absolute host directory.
    pub(crate) fn source(path: &ResourcePath) -> Self {
        Self::at_start(path, DiagnosticCode::Source, "cannot read resource")
    }
}

impl From<Diagnostic> for CompileDiagnostics {
    fn from(issue: Diagnostic) -> Self { Self(vec![issue]) }
}
