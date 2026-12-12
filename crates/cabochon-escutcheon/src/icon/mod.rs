//! Compile a closed SVG vocabulary without loading fonts, CSS or other assets.

mod float_boundary;
use cabochon_lapidary::scene::{Path, Size};
use usvg::roxmltree::{Document, Node, ParsingOptions};

use crate::{Diagnostic, DiagnosticCode, ResourcePath};

/// Filled contours tinted by the active shell palette.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Icon {
    /// Viewport at 96 reference pixels per inch.
    pub size: Size,
    /// Paths in viewport coordinates, in document order.
    pub paths: Vec<Path>,
}

/// Only local geometry and solid fills can reach the converter.
fn supported(node: Node<'_, '_>) -> bool {
    let attributes: &[&str] = match node.tag_name().name() {
        "svg" => &["viewBox", "width", "height"],
        "path" => &["d", "fill", "fill-rule"],
        _ => return false,
    };
    node.attributes().all(|a| {
        let local = a.namespace().is_none() && attributes.contains(&a.name());
        local && (a.name() != "fill" || a.value().starts_with('#'))
    })
}

/// Check the raw tree first because converters may silently ignore unsupported nodes.
pub(crate) fn compile(file: &ResourcePath, text: &str) -> Result<Icon, Diagnostic> {
    let fail = |offset| {
        Diagnostic::located(
            file,
            (text, offset),
            DiagnosticCode::Icon,
            "unsupported SVG icon",
        )
    };
    let xml = Document::parse_with_options(
        text,
        ParsingOptions {
            nodes_limit: 1024,
            ..ParsingOptions::default()
        },
    )
    .map_err(|e| {
        let mut issue = fail(0);
        issue.span = crate::SourceSpan {
            line: e.pos().row as usize,
            column: e.pos().col as usize,
        };
        issue
    })?;
    let root = xml.root_element();
    if !root.has_tag_name("svg") || !root.has_attribute("viewBox") {
        return Err(fail(root.range().start));
    }
    let mut count = 0;
    for node in xml.descendants().filter(Node::is_element) {
        if !supported(node) {
            return Err(fail(node.range().start));
        }
        if node.has_tag_name("path") {
            count += 1;
        }
    }
    let tree = usvg::Tree::from_xmltree(&xml, &usvg::Options::default()).map_err(|_| fail(0))?;
    let size = float_boundary::viewport(tree.size()).ok_or_else(|| fail(0))?;
    let mut paths = Vec::new();
    contours(tree.root(), size, &mut paths).ok_or_else(|| fail(0))?;
    if paths.len() != count || count == 0 {
        return Err(fail(0));
    }
    Ok(Icon { size, paths })
}

/// View-box adjustment can insert a synthetic group above the authored paths.
fn contours(group: &usvg::Group, size: Size, out: &mut Vec<Path>) -> Option<()> {
    for item in group.children() {
        match item {
            usvg::Node::Group(child) => contours(child, size, out)?,
            usvg::Node::Path(path) => out.push(float_boundary::path(path, size)?),
            _ => return None,
        }
    }
    Some(())
}
