//! Cargo policy shared by integration checks. Inspect all workspace packages,
//! including members added after this test was written.

use cargo_metadata::{Metadata, MetadataCommand};

/// Read direct declarations even for inactive targets and optional crates.
/// For example, a renamed Windows-only dependency retains its package name.
pub(crate) fn workspace() -> Result<Metadata, cargo_metadata::Error> {
    MetadataCommand::new()
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .no_deps()
        .other_options(vec!["--locked".to_owned(), "--offline".to_owned()])
        .exec()
}
