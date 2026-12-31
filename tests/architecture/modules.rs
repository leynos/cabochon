//! Module-level rules for the import check. The crate-level guard has no source
//! files to match, so it does not include this file.

/// Whether an owning module contains a source file's module path.
pub(crate) fn owns(owner: &str, module: &str) -> bool {
    module
        .strip_prefix(owner)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}
