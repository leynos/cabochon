//! Rectangular, typed, row-major dataframes with a persistent cell selection.
use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{Error, Projection, Provider, Result, decode};

inventory::submit! {Provider{name:"cabochon.frame",project}}

/// A column declares one non-null cell type.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    /// Signed integer.
    Integer,
    /// Boolean predicate.
    Boolean,
    /// Short UTF-8 text.
    Text,
}
impl Kind {
    /// Keep integer semantics exact across JSON transport.
    fn accepts(&self, item: &Value) -> bool {
        match self {
            Self::Integer => item.is_i64(),
            Self::Boolean => item.is_boolean(),
            Self::Text => item.as_str().is_some_and(|s| s.len() <= 128),
        }
    }
}

/// Named schema entry.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Column {
    /// Unique column label.
    name: String,
    /// All rows use this type.
    kind: Kind,
}

/// Physical row and column indices start at zero.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Frame {
    /// Ordered schema.
    columns: Vec<Column>,
    /// Bounded rectangular values.
    rows: Vec<Vec<Value>>,
    /// Selected row and column.
    #[serde(default)]
    selection: [usize; 2],
}

/// Append-only structure keeps existing addresses stable.
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
enum Edit {
    /// Replace the selected cell.
    Set {
        /// Must match the declared kind.
        value: Value,
    },
    /// Move the active cell.
    Select {
        /// Row and column.
        cell: [usize; 2],
    },
    /// Append one complete row.
    Row {
        /// In schema order.
        values: Vec<Value>,
    },
    /// Append a column to all rows.
    Column {
        /// New schema entry.
        column: Column,
        /// Initial value for each row.
        fill: Value,
    },
}

impl Frame {
    /// Validate every row before and after an edit.
    fn validate(&self) -> Result<()> {
        let mut names = HashSet::new();
        let valid = |c: &Column| !c.name.trim().is_empty() && c.name.len() <= 32;
        if !(1..=16).contains(&self.columns.len()) || !(1..=128).contains(&self.rows.len()) {
            return Err(Error::Bounds);
        }
        if !self
            .columns
            .iter()
            .all(|c| valid(c) && names.insert(&c.name))
        {
            return Err(Error::Invalid);
        }
        for row in &self.rows {
            let typed = row
                .iter()
                .zip(&self.columns)
                .all(|(v, c)| c.kind.accepts(v));
            if !typed || row.len() != self.columns.len() {
                return Err(Error::Invalid);
            }
        }
        let [r, c] = self.selection;
        self.rows
            .get(r)
            .and_then(|row| row.get(c))
            .ok_or(Error::Bounds)?;
        Ok(())
    }

    /// A failed mutation discards the detached frame.
    fn edit(&mut self, change: Edit) -> Result<()> {
        match change {
            Edit::Select { cell } => self.selection = cell,
            Edit::Set { value } => {
                let [r, c] = self.selection;
                *self
                    .rows
                    .get_mut(r)
                    .and_then(|row| row.get_mut(c))
                    .ok_or(Error::Bounds)? = value;
            }
            Edit::Row { values } => self.rows.push(values),
            Edit::Column { column, fill } => {
                self.columns.push(column);
                for row in &mut self.rows {
                    row.push(fill.clone());
                }
            }
        }
        self.validate()
    }
}

/// The editor and note receive identical cells.
fn project(source: Value, change: Option<Value>) -> Result<Projection> {
    let mut frame: Frame = decode(source)?;
    frame.validate()?;
    if let Some(request) = change {
        frame.edit(decode(request)?)?;
    }
    let summary = format!(
        "Rows {} · Columns {}",
        frame.rows.len(),
        frame.columns.len()
    );
    let body = json!(frame);
    Ok(Projection {
        full: body.clone(),
        body,
        summary,
    })
}
