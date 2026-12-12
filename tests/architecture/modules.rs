//! Module-level rules for the import check. The crate-level guard has no source
//! files to match, so it does not include this file.

/// Modules that may silence the floating-point lints. Conversions between
/// physical units and an external engine's floats belong in one of these.
const FLOAT_BOUNDARIES: [(&str, &str); 3] = [
    ("cabochon-burin", "float_boundary"),
    ("cabochon-escutcheon", "icon/float_boundary"),
    ("cabochon-clerestory-hosted", "event_loop/float_boundary"),
];

/// Whether an owning module contains a source file's module path.
pub(crate) fn owns(owner: &str, module: &str) -> bool {
    module
        .strip_prefix(owner)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// Whether a module may convert between physical units and floats.
pub(crate) fn is_float_boundary(package: &str, module: &str) -> bool {
    FLOAT_BOUNDARIES.contains(&(package, module))
}
