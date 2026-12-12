//! Stable typed addresses. Resolve only inside an authorized selector invocation.
use cabochon_enfilade::Revision;
use cabochon_store::Project;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    Error,
    Result,
    notes::{NOTE, Note},
    wire::{self, Key},
};

/// The host passes the actual selection, including incompatible controls.
#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub(crate) enum Address {
    /// A complete line of the form key=integer.
    Entity {
        /// Stable note field.
        name: String,
    },
    /// Append-only frame indices.
    Cell {
        /// Zero-based row.
        row: usize,
        /// Zero-based column.
        column: usize,
    },
    /// Flowchart node identifier.
    Vertex {
        /// Case-sensitive graph name.
        name: String,
    },
    /// Source balance in GBP minor units.
    Balance,
    /// Non-numeric control selection.
    Image,
}

/// An address never depends on a title or window handle.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Selection {
    /// Source object independent of the containing application.
    pub id: Key,
    /// Selector-specific arguments.
    pub address: Address,
}

impl Selection {
    /// Declare the method and its owning provider, never a caller-supplied route.
    pub const fn method(&self) -> Option<(&'static str, &'static str)> {
        match self.address {
            Address::Entity { .. } => Some((NOTE, "entity.read")),
            Address::Cell { .. } => Some(("cabochon.frame", "cell.read")),
            Address::Vertex { .. } => Some(("cabochon.diagram", "vertex.read")),
            Address::Balance => Some(("cabochon.currency", "amount.read")),
            Address::Image => None,
        }
    }

    /// The balance method has its own provider decoder.
    pub fn scalar(&self, p: &Project, head: Revision) -> Result<i64> {
        match &self.address {
            Address::Entity { name } => {
                let note: Note = wire::read(p, self.id, head, NOTE)?;
                entity(&note.text, name)
            }
            Address::Cell { row, column } => {
                let frame = self.source(p, head)?;
                frame
                    .get("rows")
                    .and_then(|r| r.get(*row))
                    .and_then(|r| r.get(*column))
                    .and_then(Value::as_i64)
                    .ok_or(Error::Invalid)
            }
            Address::Vertex { name } => vertex(&self.source(p, head)?, name),
            _ => Err(Error::Invalid),
        }
    }

    /// Reuse the focused editor's type and dimension checks.
    fn source(&self, p: &Project, head: Revision) -> Result<Value> {
        crate::editors::view(p, self.id, head, "full")?.ok_or(Error::Missing)
    }
}

/// Duplicate note fields are ambiguous even when their values agree.
fn entity(text: &str, name: &str) -> Result<i64> {
    if name.is_empty() {
        return Err(Error::Invalid);
    }
    let mut matches = text
        .lines()
        .filter_map(|line| line.split_once('='))
        .filter(|(k, _)| k.trim() == name);
    let (_, raw) = matches.next().ok_or(Error::Invalid)?;
    if matches.next().is_some() {
        return Err(Error::Invalid);
    }
    raw.trim().parse().map_err(|_| Error::Invalid)
}

/// Unlabelled references may repeat, conflicting numeric declarations may not.
fn vertex(graph: &Value, name: &str) -> Result<i64> {
    let edges = graph
        .get("edges")
        .and_then(Value::as_array)
        .ok_or(Error::Invalid)?;
    let mut labels = edges
        .iter()
        .filter_map(Value::as_array)
        .flatten()
        .filter(|pair| pair.get(0).and_then(Value::as_str) == Some(name))
        .filter_map(|pair| pair.get(1)?.as_i64());
    let first = labels.next().ok_or(Error::Invalid)?;
    if labels.any(|n| n != first) {
        return Err(Error::Invalid);
    }
    Ok(first)
}
