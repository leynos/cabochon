//! KDL 2 structure and deferred checks for forward references.

mod layout;
mod schema;

use std::collections::BTreeMap;

use kdl::{KdlDocument, KdlNode};

use crate::{
    CommandId,
    CompileDiagnostics,
    Declarations,
    Diagnostic,
    DiagnosticCode as Code,
    IconId,
    ResourcePath,
    Shortcut,
    SourceSpan,
};

/// File-local byte offsets are translated once per reported position.
struct Parser<'a> {
    /// Relative resource name.
    file: &'a ResourcePath,
    /// Original bytes for column calculation.
    text: &'a str,
    /// Offsets of logical lines.
    starts: Vec<usize>,
    /// Partially checked application model.
    model: Declarations,
    /// First binding for each accelerator.
    bindings: BTreeMap<Shortcut, usize>,
    /// Forward references with their individual use sites.
    refs: Vec<(usize, Reference)>,
    /// Independent diagnostics.
    errors: Vec<Diagnostic>,
}

/// Deferred until all declaration names are known.
enum Reference {
    /// Menu or button target.
    Command(CommandId),
    /// Command decoration.
    Icon(IconId),
    /// Window menu bar.
    Menu(String),
    /// Window inspector panel.
    Inspector(String),
}

impl Parser<'_> {
    /// Resolve a source offset to a display coordinate without byte slicing.
    fn span(&self, offset: usize) -> SourceSpan {
        let line = self.starts.partition_point(|&i| i <= offset);
        let start = self
            .starts
            .get(line.saturating_sub(1))
            .copied()
            .unwrap_or_default();
        let column = self
            .text
            .get(start..offset)
            .unwrap_or_default()
            .chars()
            .count()
            + 1;
        SourceSpan { line, column }
    }

    /// Accumulate a bounded set of independent diagnostics.
    fn issue(&mut self, offset: usize, code: Code, message: impl Into<String>) {
        if self.errors.len() < 128 {
            self.errors.push(Diagnostic {
                file: self.file.clone(),
                span: self.span(offset),
                code,
                message: message.into(),
            });
        }
    }

    /// Verify navigation after parsing every declaration.
    fn check(&mut self) {
        for (offset, reference) in std::mem::take(&mut self.refs) {
            let missing = match reference {
                Reference::Command(id)
                    if !builtin(&id.0) && !self.model.commands.contains_key(&id) =>
                {
                    Some(id.0)
                }
                Reference::Icon(id) if !self.model.icons.contains_key(&id) => Some(id.0),
                Reference::Menu(id) if !self.model.menus.contains_key(&id) => Some(id),
                Reference::Inspector(id) if !self.model.inspectors.contains_key(&id) => Some(id),
                _ => None,
            };
            if let Some(name) = missing {
                self.issue(offset, Code::Reference, format!("unknown resource {name}"));
            }
        }
    }

    /// Require one version header before declarations.
    fn document(&mut self, document: &KdlDocument) {
        let Some((header, body)) = document.nodes().split_first() else {
            self.issue(0, Code::Version, "missing version");
            return;
        };
        if header.name().value() != "escutcheon"
            || header.get("version").and_then(kdl::KdlValue::as_integer) != Some(1)
        {
            self.issue(at(header), Code::Version, "expected escutcheon version=1");
            return;
        }
        self.attributes(header, &["version"], false);
        for node in body {
            self.declare(node);
        }
        self.check();
    }
}

/// Reserved standard actions do not require application bindings.
fn builtin(id: &str) -> bool { matches!(id, "dialog.ok" | "dialog.cancel" | "window.close") }

/// First character of a declaration.
fn at(node: &KdlNode) -> usize { node.name().span().offset() }

/// Return the location of a property or its containing declaration.
fn site(node: &KdlNode, key: &str) -> usize {
    node.entry(key)
        .map_or_else(|| at(node), |entry| entry.span().offset())
}

/// Enumerate nested declarations without inventing any synthetic entries.
fn children(node: &KdlNode) -> &[KdlNode] { node.children().map_or(&[], KdlDocument::nodes) }

/// Compile one structural file, e.g. `hello.escutcheon.kdl`.
///
/// # Errors
///
/// Report unsupported versions, syntax, schema and cross-reference failures.
pub fn parse_manifest(file: &ResourcePath, text: &str) -> Result<Declarations, CompileDiagnostics> {
    let mut parser = Parser {
        file,
        text,
        starts: vec![0],
        model: Declarations::default(),
        bindings: BTreeMap::new(),
        refs: Vec::new(),
        errors: Vec::new(),
    };
    if excessive(text) {
        parser.issue(0, Code::Source, "manifest exceeds resource limits");
    } else {
        parser
            .starts
            .extend(text.match_indices('\n').map(|(offset, _)| offset + 1));
        match KdlDocument::parse_v2(text) {
            Ok(doc) => parser.document(&doc),
            Err(error) => {
                for problem in error.diagnostics {
                    parser.issue(problem.span.offset(), Code::Syntax, "invalid KDL 2 syntax");
                }
            }
        }
    }
    if parser.errors.is_empty() {
        Ok(parser.model)
    } else {
        parser.errors.sort();
        Err(CompileDiagnostics(parser.errors))
    }
}

/// Limit both bytes and constructs that can recurse in the KDL reader.
fn excessive(text: &str) -> bool {
    text.len() > 262_144
        || text.matches('{').count() > 128
        || text.matches("/*").count() > 32
        || text.matches("/-").count() > 32
}
