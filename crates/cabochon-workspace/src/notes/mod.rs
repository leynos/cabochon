//! The catalogue indexes locations. Only identities travel in links and embeds.
use std::collections::HashSet;

use cabochon_enfilade::{ObjectId, Revision, Token};
use cabochon_store::{Batch, Edit, Project, fresh};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{
    Error,
    Result,
    embed::Placement,
    wire::{self, Body, Key},
};

/// Catalogue provider key.
const INDEX: &str = "cabochon.catalogue";
/// Note provider key.
pub const NOTE: &str = "cabochon.note";

/// Stable entry point shared by export and import.
fn root() -> Result<Key> { Ok(Key(ObjectId::from_bytes([10; 16])?)) }

/// A visible location attached to a semantic identity.
#[derive(Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct Entry {
    /// Stable identity independent of position.
    id: Key,
    /// Slash-separated path relative to the project.
    folder: String,
    /// Single location component.
    title: String,
}

/// Require a single bounded virtual path component.
fn name(value: &str) -> bool {
    !value.trim().is_empty()
        && value.len() <= 80
        && !matches!(value, "." | "..")
        && !value.contains(['/', '\\'])
        && !value.contains(char::is_control)
}

impl Entry {
    /// Check presentation or location bounds before publication.
    fn valid(&self) -> bool {
        let folder = &self.folder;
        name(&self.title)
            && folder.len() <= 256
            && (folder.is_empty() || folder.split('/').all(name))
    }
}

/// Each entry points to one stable note regardless of its current path.
#[derive(Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Catalogue {
    /// One unique path per note.
    entries: Vec<Entry>,
}
impl Catalogue {
    /// Only a new project may lack a catalogue.
    fn load(p: &Project) -> Result<Self> {
        let id = root()?;
        p.head(id.0).map_or_else(
            || Ok(Self::default()),
            |head| wire::read(p, id, head, INDEX),
        )
    }

    /// Prepare validated content with matching outgoing links.
    fn save(&self, p: &Project) -> Result<Edit> {
        let mut seen = HashSet::new();
        let mut ids = HashSet::new();
        if self.entries.len() > 256 {
            return Err(Error::Bounds);
        }
        for entry in &self.entries {
            let unique = ids.insert(entry.id) && seen.insert((&entry.folder, &entry.title));
            if !entry.valid() || !unique {
                return Err(Error::Bounds);
            }
        }
        let id = root()?;
        let links = self.entries.iter().map(|e| e.id.0).collect();
        Body {
            provider: INDEX,
            links,
            content: self,
        }
        .edit(id, p.head(id.0))
    }

    /// Resolve a link without interpreting the destination text.
    fn get(&self, id: Key) -> Result<&Entry> {
        self.entries
            .iter()
            .find(|e| e.id == id)
            .ok_or(Error::Missing)
    }
}

/// A note retains its own previous location so undo is independent of other notes.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Note {
    /// The location restored by undo.
    location: Entry,
    /// Original author text.
    pub text: String,
    /// Outgoing semantic references.
    links: Vec<Key>,
    /// Insertion order doubles as reading order.
    pub embeds: Vec<Placement>,
    /// Cursor for the next undo.
    previous: Option<String>,
}

/// Single reversible document operation.
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Change {
    /// Replace the complete text field.
    Text {
        /// Original author text.
        text: String,
    },
    /// Move or rename without rewriting inbound links.
    Locate {
        /// Slash-separated path relative to the project.
        folder: String,
        /// Single location component.
        title: String,
    },
    /// Reference an existing note.
    Link {
        /// Destination note identity.
        target: Key,
    },
    /// Forget the reference without deleting the destination.
    Unlink {
        /// Destination note identity.
        target: Key,
    },
    /// Give an independent source a placement.
    Insert {
        /// Independent object to present.
        source: Key,
        /// Provider presentation key.
        view: String,
        /// Desired logical width in pixels.
        width: u16,
        /// Optional revision for historical display.
        #[serde(default)]
        pin: Option<String>,
    },
    /// Remove only the placement.
    Remove {
        /// Selected instance in the note.
        placement: Key,
    },
    /// Reorder within the note.
    Move {
        /// Selected instance in the note.
        placement: Key,
        /// Position in reading order.
        index: usize,
    },
    /// Select a presentation on the same source.
    View {
        /// Selected instance in the note.
        placement: Key,
        /// Provider presentation key.
        view: String,
    },
    /// Restore a predecessor as a new revision.
    Undo,
}

impl Note {
    /// Prepare validated content with matching outgoing links.
    fn save(&self, p: &Project) -> Result<Edit> {
        let oversized = self.text.len() > 65536 || self.links.len() > 256 || self.embeds.len() > 32;
        if oversized {
            return Err(Error::Bounds);
        }
        let mut keys = HashSet::new();
        for placement in &self.embeds {
            if !keys.insert(placement.id) || !placement.valid() {
                return Err(Error::Bounds);
            }
        }
        let links = self
            .links
            .iter()
            .map(|k| k.0)
            .chain(self.embeds.iter().map(|e| e.source.0))
            .collect();
        let id = self.location.id;
        Body {
            provider: NOTE,
            links,
            content: self,
        }
        .edit(id, p.head(id.0))
    }

    /// Resolve an instance before modifying the order.
    fn index(&self, key: Key) -> Result<usize> {
        self.embeds
            .iter()
            .position(|e| e.id == key)
            .ok_or(Error::Missing)
    }

    /// Validate both positions before removing the original.
    fn reorder(&mut self, placement: Key, index: usize) -> Result<()> {
        if index >= self.embeds.len() {
            return Err(Error::Bounds);
        }
        let item = self.embeds.remove(self.index(placement)?);
        self.embeds.insert(index, item);
        Ok(())
    }

    /// A repeated link keeps its original position.
    fn link(&mut self, tree: &Catalogue, target: Key) -> Result<()> {
        tree.get(target)?;
        if !self.links.contains(&target) {
            self.links.push(target);
        }
        Ok(())
    }

    /// Apply a checked operation to the detached candidate.
    fn change(&mut self, change: Change, tree: &Catalogue, project: &Project) -> Result<()> {
        match change {
            Change::Text { text } => self.text = text,
            Change::Locate { folder, title } => {
                self.location = Entry {
                    id: self.location.id,
                    folder,
                    title,
                }
            }
            Change::Link { target } => self.link(tree, target)?,
            Change::Unlink { target } => self.links.retain(|k| *k != target),
            Change::Insert {
                source,
                view,
                width,
                pin,
            } => self.embeds.push(Placement {
                id: Key(fresh()?),
                source,
                view,
                width,
                pin,
            }),
            Change::Remove { placement } => {
                self.embeds.remove(self.index(placement)?);
            }
            Change::Move { placement, index } => {
                self.reorder(placement, index)?;
            }
            Change::View { placement, view } => {
                self.embeds
                    .iter_mut()
                    .find(|item| item.id == placement)
                    .ok_or(Error::Missing)?
                    .view = view;
            }
            Change::Undo => {
                let id = self.location.id;
                let head = project.head(id.0).ok_or(Error::Missing)?;
                *self = undo(project, id, head, self)?;
                return Ok(());
            }
        }
        Ok(())
    }
}

/// Prepare the initial catalogue and note together.
pub fn create(p: &Project, folder: String, title: String, text: String) -> Result<(Key, Batch)> {
    let mut tree = Catalogue::load(p)?;
    let id = Key(fresh()?);
    let location = Entry { id, folder, title };
    tree.entries.push(location.clone());
    let note = Note {
        location,
        text,
        links: vec![],
        embeds: vec![],
        previous: None,
    };
    Ok((id, Batch::new(vec![tree.save(p)?, note.save(p)?])))
}

/// Never copy data from another object or a non-ancestor during undo.
fn undo(p: &Project, id: Key, head: Revision, note: &Note) -> Result<Note> {
    let previous: Revision = wire::parse(note.previous.as_deref().ok_or(Error::History)?)?;
    let mut cursor = p.record(head).and_then(|r| r.parent);
    while let Some(ancestor) = cursor {
        if previous == ancestor {
            return wire::read(p, id, ancestor, NOTE);
        }
        cursor = p.record(ancestor).and_then(|r| r.parent);
    }
    Err(Error::History)
}

/// Check the requested revision and prepare the replacement.
pub fn edit(p: &Project, id: Key, expected: Revision, change: Change) -> Result<Batch> {
    if p.head(id.0) != Some(expected) {
        return Err(Error::Conflict);
    }
    let mut tree = Catalogue::load(p)?;
    let mut note: Note = wire::read(p, id, expected, NOTE)?;
    if note.location.id != id {
        return Err(Error::Invalid);
    }
    let restoring = matches!(change, Change::Undo);
    note.change(change, &tree, p)?;
    if !restoring {
        note.previous = Some(wire::token(expected));
    }
    if note.location.id != id {
        return Err(Error::Invalid);
    }
    let entry = tree
        .entries
        .iter_mut()
        .find(|e| e.id == id)
        .ok_or(Error::Missing)?;
    let mut edits = vec![note.save(p)?];
    if entry.folder != note.location.folder || entry.title != note.location.title {
        *entry = note.location;
        edits.push(tree.save(p)?);
    }
    Ok(Batch::new(edits))
}

/// Sort the virtual tree independently of creation order.
pub fn tree(p: &Project) -> Result<Value> {
    let mut catalogue = Catalogue::load(p)?;
    catalogue
        .entries
        .sort_by(|a, b| (&a.folder, &a.title).cmp(&(&b.folder, &b.title)));
    Ok(json!(catalogue.entries))
}

/// Combine the note and its current projections.
pub fn show(p: &Project, id: Key, disabled: &[String]) -> Result<Value> {
    let head = p.head(id.0).ok_or(Error::Missing)?;
    let note: Note = wire::read(p, id, head, NOTE)?;
    let views: Vec<_> = note.embeds.iter().map(|e| e.resolve(p, disabled)).collect();
    Ok(json!({"id":id,"revision":wire::token(head),"note":note,"views":views}))
}

#[cfg(test)]
mod tests;
