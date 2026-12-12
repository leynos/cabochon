//! Resolve semantic placements without modifying their source or their container.
use cabochon_enfilade::Revision;
use cabochon_store::Project;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{
    notes::{NOTE, Note},
    wire::{self, Key},
};

/// Persistent intent independent of rendering and availability.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Placement {
    /// Stable identity independent of position.
    pub id: Key,
    /// Independent object to present.
    pub source: Key,
    /// Desired logical width in pixels.
    pub width: u16,
    /// Provider presentation key.
    pub view: String,
    /// Optional revision for historical display.
    pub pin: Option<String>,
}
impl Placement {
    /// Check presentation or location bounds before publication.
    pub fn valid(&self) -> bool {
        (32..=640).contains(&self.width)
            && !self.view.is_empty()
            && self.view.len() <= 32
            && self
                .pin
                .as_deref()
                .is_none_or(|s| wire::parse::<Revision>(s).is_ok())
    }

    /// Resolve a pin against the same source and retain its stale indication.
    pub fn resolve(&self, p: &Project, disabled: &[String]) -> Value {
        let Some(head) = p.head(self.source.0) else {
            return json!({"state":"unavailable"});
        };
        let revision = self
            .pin
            .as_deref()
            .and_then(|s| wire::parse(s).ok())
            .unwrap_or(head);
        let Some(payload) = p
            .record(revision)
            .filter(|r| r.object == self.source.0)
            .and_then(|r| r.payload.as_ref())
        else {
            return json!({"state":"unavailable"});
        };
        let provider = payload.provider.as_ref();
        if disabled.iter().any(|d| d == provider) {
            return json!({"state":"unavailable"});
        }
        if !self.valid() {
            return json!({"state":"malformed"});
        }
        let state = if revision == head {
            "available"
        } else {
            "stale"
        };
        let value = if provider == NOTE {
            let Ok(note) = wire::read::<Note>(p, self.source, revision, NOTE) else {
                return json!({"state":"malformed"});
            };
            match self.view.as_str() {
                "full" => Value::String(note.text),
                "summary" => Value::String(note.text.chars().take(80).collect()),
                _ => return json!({"state":"unavailable"}),
            }
        } else {
            match crate::editors::view(p, self.source, revision, &self.view) {
                Ok(Some(content)) => content,
                Ok(None) => return json!({"state":"opaque"}),
                Err(crate::Error::Missing) => return json!({"state":"unavailable"}),
                Err(_) => return json!({"state":"malformed"}),
            }
        };
        json!({"state":state,"revision":wire::token(revision),"value":value})
    }
}
