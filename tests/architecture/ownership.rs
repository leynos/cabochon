//! One table of permitted dependencies and the modules that may name them.
//! The crate-level and module-level guards share it, so admitting a dependency
//! requires a single deliberate edit.

/// A permitted package and its owning top-level modules. An empty list lets
/// every module name the package.
type Row = (&'static str, &'static [&'static str]);

/// Layers above the substrate. Their packages stay forbidden even if a later
/// edit adds one to the table by mistake.
const UPPER_LAYERS: [&str; 3] = ["enfilade", "runtime", "portal"];

/// Normal and build dependencies of each workspace member. Every row must
/// match an actual dependency, so an empty metadata read cannot pass.
const RULES: [(&str, &[Row]); 4] = [
    ("cabochon", &[]),
    (
        "cabochon-enfilade",
        &[("nutype", &[]), ("the-newtype", &[]), ("thiserror", &[])],
    ),
    (
        "cabochon-lapidary",
        &[
            ("base64", &["document"]),
            ("serde", &["document"]),
            ("serde_json", &["document"]),
            ("thiserror", &[]),
            ("vstd", &["kernel"]),
        ],
    ),
    (
        "cabochon-substrate-testkit",
        &[("cabochon-lapidary", &[]), ("unicode-segmentation", &[])],
    ),
];

/// Workspace members covered by the table, e.g. `cabochon-lapidary`.
pub(crate) fn members() -> impl Iterator<Item = &'static str> {
    RULES.iter().map(|(package, _)| *package)
}

/// Permitted dependencies of one member, or a repair hint for a new member.
pub(crate) fn permitted(package: &str) -> Result<&'static [Row], String> {
    RULES
        .iter()
        .find(|(name, _)| *name == package)
        .map(|(_, rows)| *rows)
        .ok_or_else(|| format!("add a dependency policy for {package}"))
}

/// Name the upper layer that a dependency belongs to, if any.
pub(crate) fn upper_layer(dependency: &str) -> Option<&'static str> {
    UPPER_LAYERS
        .into_iter()
        .find(|layer| dependency.contains(layer))
}
