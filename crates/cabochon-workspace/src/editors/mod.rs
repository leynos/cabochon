//! Focused editors and note projections share typed provider entry points.
mod diagram;
mod frame;
mod paint;

use cabochon_enfilade::Revision;
use cabochon_store::{Batch, Project, fresh};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{
    Error,
    Result,
    Session,
    wire::{self, Body, Key},
};

/// Linked implementations own decoding, mutation and view derivation.
struct Provider {
    /// Stable contract declared in the envelope.
    name: &'static str,
    /// Apply an optional edit to typed source and compute its projection.
    project: fn(Value, Option<Value>) -> Result<Projection>,
}
inventory::collect!(Provider);

/// A rendering is a disposable view of editable content.
struct Projection {
    /// Canonical provider data after validation.
    body: Value,
    /// Document content in reading order.
    full: Value,
    /// Brief representation for narrow placements.
    summary: String,
}

/// Lookup is exact and capability-neutral.
fn provider(name: &str) -> Option<&'static Provider> {
    inventory::iter::<Provider>
        .into_iter()
        .find(|entry| entry.name == name)
}

/// Each undo creates a new head with the older body's own cursor.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Stored {
    /// Provider-owned typed data.
    body: Value,
    /// Optional ancestor used for undo.
    previous: Option<String>,
}

/// A missing identity creates a source. Existing writes require a revision.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Focus {
    /// Editor provider key.
    editor: String,
    /// Omit only on creation.
    id: Option<Key>,
    /// Optimistic head.
    expected: Option<String>,
    /// New source value on creation.
    initial: Option<Value>,
    /// Focused edit or undo.
    change: Option<Value>,
    /// Installed component exclusions.
    #[serde(default)]
    disabled: Vec<String>,
}

/// The document asks the same linked editor to interpret the retained source.
pub fn view(p: &Project, id: Key, head: Revision, intent: &str) -> Result<Option<Value>> {
    let payload = p
        .record(head)
        .and_then(|r| r.payload.as_ref())
        .ok_or(Error::Missing)?;
    let Some(component) = provider(payload.provider.as_ref()) else {
        return Ok(None);
    };
    let source: Stored = wire::read(p, id, head, component.name)?;
    let result = (component.project)(source.body, None)?;
    match intent {
        "full" => Ok(Some(result.full)),
        "summary" => Ok(Some(Value::String(result.summary))),
        _ => Err(Error::Missing),
    }
}

impl Focus {
    /// Operation context for aggregate switch counts, never a metric label.
    pub(crate) fn context(&self) -> &str { &self.editor }
    /// Validate provider identity before interpreting any operation.
    pub fn open(self, session: &mut Session) -> Result<Value> {
        let component = provider(&self.editor).ok_or(Error::Missing)?;
        if self.disabled.contains(&self.editor) {
            return Err(Error::Missing);
        }
        let project = session.store.snapshot()?;
        let id = self.id.map_or_else(|| fresh().map(Key), Ok)?;
        let parent = project.head(id.0);
        let save = self.change.is_some() || self.id.is_none();
        let (stored, edit) = self.prepare(&project, id, component)?;
        let projected = (component.project)(stored.body, edit)?;
        let revision = if save {
            let value = Stored {
                body: projected.body.clone(),
                previous: stored.previous,
            };
            publish(session, component, id, (parent, &value))?
        } else {
            parent.ok_or(Error::Missing)?
        };
        Ok(
            json!({"id":id,"revision":wire::token(revision),"editor":component.name,"source":projected.body,"value":projected.full,"summary":projected.summary}),
        )
    }

    /// Load committed content, or stage the requested creation or undo.
    fn prepare(
        self,
        p: &Project,
        id: Key,
        component: &Provider,
    ) -> Result<(Stored, Option<Value>)> {
        if self.id.is_none() {
            if self.change.is_some() || self.expected.is_some() {
                return Err(Error::Invalid);
            }
            let body = self.initial.ok_or(Error::Invalid)?;
            return Ok((
                Stored {
                    body,
                    previous: None,
                },
                None,
            ));
        }
        if self.initial.is_some() {
            return Err(Error::Invalid);
        }
        let head = p.head(id.0).ok_or(Error::Missing)?;
        let mut source: Stored = wire::read(p, id, head, component.name)?;
        let Some(edit) = self.change else {
            return Ok((source, None));
        };
        if self.expected.as_deref() != Some(wire::token(head).as_str()) {
            return Err(Error::Conflict);
        }
        if edit == json!({"kind":"undo"}) {
            let cursor = source.previous.as_deref().ok_or(Error::History)?;
            let revision = wire::ancestor(p, head, cursor)?;
            let old = wire::read(p, id, revision, component.name)?;
            return Ok((old, None));
        }
        source.previous = Some(wire::token(head));
        Ok((source, Some(edit)))
    }
}

/// Write only validated source. Never store disposable rendering data.
fn publish(
    session: &mut Session,
    component: &Provider,
    id: Key,
    update: (Option<Revision>, &Stored),
) -> Result<Revision> {
    let (parent, content) = update;
    let edit = Body {
        provider: component.name,
        links: vec![],
        content,
    }
    .edit(id, parent)?;
    session.publish(&Batch::new(vec![edit]))?;
    session.store.snapshot()?.head(id.0).ok_or(Error::Missing)
}

/// Only provider adapters decode editor-specific command fields.
fn decode<T: serde::de::DeserializeOwned>(value: Value) -> Result<T> {
    serde_json::from_value(value).map_err(|_| Error::Invalid)
}
