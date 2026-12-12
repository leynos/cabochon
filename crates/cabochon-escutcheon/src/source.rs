//! Read only bounded UTF-8 files relative to one application resource root.

use std::{
    collections::BTreeMap,
    io::{self, Read},
};

use camino::Utf8Path;
use cap_std::{ambient_authority, fs_utf8::Dir};

/// Maximum size of any single resource.
const MAX_BYTES: usize = 262_144;

/// Portable slash-separated path. An empty path names the bundle root.
#[derive(Clone, Debug, Default, Eq, PartialEq, Ord, PartialOrd)]
pub struct ResourcePath(String);

/// Preserve the difference between an absent file and rejected content.
#[derive(Debug, thiserror::Error)]
pub enum ResourceReadError {
    /// Invalid path or entry type.
    #[error("invalid resource path or entry")]
    Invalid,
    /// Resource exhaustion.
    #[error("resource limit exceeded")]
    Limit,
    /// The adapter retains the originating I/O failure for callers.
    #[error("resource I/O failed")]
    Io(#[from] io::Error),
}

impl ResourcePath {
    /// Validate a relative name, e.g. `icons/open.svg`.
    ///
    /// # Errors
    ///
    /// Reject absolute paths, ambiguous components and platform-specific names.
    pub fn new(name: &str) -> Result<Self, ResourceReadError> {
        let valid = |part: &str| {
            !matches!(part, "" | "." | "..")
                && part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
        };
        if name.len() > 256 || !name.split('/').all(valid) {
            return Err(ResourceReadError::Invalid);
        }
        Ok(Self(name.to_owned()))
    }
    /// Access the validated spelling for a diagnostic, e.g. `app.ftl`.
    #[must_use]
    pub fn as_str(&self) -> &str { &self.0 }

    /// Prefix for direct descendants.
    fn prefix(&self) -> String {
        if self.0.is_empty() {
            String::new()
        } else {
            format!("{}/", self.0)
        }
    }
}

/// Directory and embedded adapters share the same resource namespace.
pub trait ResourceSource {
    /// Read a named file such as `icons/open.svg`.
    ///
    /// # Errors
    ///
    /// Report missing, non-UTF-8 and oversized files.
    fn read(&self, path: &ResourcePath) -> Result<String, ResourceReadError>;
    /// List immediate children, e.g. available locale directories.
    ///
    /// # Errors
    ///
    /// Preserve enumeration and path validation failures.
    fn list(&self, dir: &ResourcePath) -> Result<Vec<ResourcePath>, ResourceReadError>;
}

/// Immutable resources embedded by a host at build time.
#[derive(Default, Debug)]
pub struct MemorySource(BTreeMap<ResourcePath, String>);

impl MemorySource {
    /// Collect validated files, e.g. one KDL file and one translation.
    #[must_use]
    pub fn new(entries: impl IntoIterator<Item = (ResourcePath, String)>) -> Self {
        Self(entries.into_iter().collect())
    }
}

impl ResourceSource for MemorySource {
    fn read(&self, path: &ResourcePath) -> Result<String, ResourceReadError> {
        let text = self
            .0
            .get(path)
            .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
        check_size(text)?;
        Ok(text.clone())
    }

    fn list(&self, dir: &ResourcePath) -> Result<Vec<ResourcePath>, ResourceReadError> {
        let prefix = dir.prefix();
        let mut paths = std::collections::BTreeSet::new();
        for path in self.0.keys() {
            let Some(name) = path
                .0
                .strip_prefix(&prefix)
                .and_then(|s| s.split('/').next())
            else {
                continue;
            };
            paths.insert(ResourcePath(format!("{prefix}{name}")));
            if paths.len() > 256 {
                return Err(ResourceReadError::Limit);
            }
        }
        Ok(paths.into_iter().collect())
    }
}

/// Capability opened by the application or checker.
#[derive(Debug)]
pub struct DirectorySource(Dir);

impl DirectorySource {
    /// Open a host-selected resource root, e.g. `resources`.
    ///
    /// # Errors
    ///
    /// Preserve a missing root or permission error.
    pub fn open(root: &str) -> Result<Self, ResourceReadError> {
        Ok(Self(Dir::open_ambient_dir(
            Utf8Path::new(root),
            ambient_authority(),
        )?))
    }
}

impl ResourceSource for DirectorySource {
    fn read(&self, path: &ResourcePath) -> Result<String, ResourceReadError> {
        if !self.0.symlink_metadata(path.as_str())?.is_file() {
            return Err(ResourceReadError::Invalid);
        }
        let mut text = String::new();
        self.0
            .open(path.as_str())?
            .take(262_145)
            .read_to_string(&mut text)?;
        check_size(&text)?;
        Ok(text)
    }
    fn list(&self, dir: &ResourcePath) -> Result<Vec<ResourcePath>, ResourceReadError> {
        let prefix = dir.prefix();
        let path = if prefix.is_empty() { "." } else { dir.as_str() };
        let mut entries = Vec::new();
        for child in self.0.read_dir(path)? {
            if entries.len() == 256 {
                return Err(ResourceReadError::Limit);
            }
            let entry = child?;
            if entry.file_type()?.is_symlink() {
                return Err(ResourceReadError::Invalid);
            }
            entries.push(ResourcePath::new(&format!(
                "{prefix}{}",
                entry.file_name()?
            ))?);
        }
        entries.sort();
        Ok(entries)
    }
}

/// Stop at the same byte budget for embedded and directory data.
const fn check_size(text: &str) -> Result<(), ResourceReadError> {
    if text.len() > MAX_BYTES {
        return Err(ResourceReadError::Limit);
    }
    Ok(())
}
