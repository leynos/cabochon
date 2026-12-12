//! One table of permitted dependencies and the modules that may name them.
//! The crate-level and module-level guards share it, so admitting a dependency
//! requires a single deliberate edit.

/// A permitted package and its owning modules, as paths below `src` such as
/// `backend/vello`. A module owns everything beneath it. An empty list lets
/// every module name the package.
type Row = (&'static str, &'static [&'static str]);

/// Layers above the substrate. Their packages stay forbidden even if a later
/// edit adds one to the table by mistake.
const UPPER_LAYERS: [&str; 3] = ["enfilade", "runtime", "portal"];

/// Members above the substrate, which may use upper-layer packages that their
/// table rows permit. Every other member, including a new one, is refused.
const ABOVE_SUBSTRATE: [&str; 3] = [
    "cabochon-enfilade",
    "cabochon-provider-testkit",
    "cabochon-runtime",
];

/// Normal and build dependencies of each workspace member. Every row must
/// match an actual dependency, so an empty metadata read cannot pass.
const RULES: [(&str, &[Row]); 12] = [
    ("cabochon", &[]),
    (
        "cabochon-burin",
        &[
            ("bytebudget", &["wire"]),
            ("cabochon-lapidary", &[]),
            ("fearless_simd", &["backend/vello"]),
            ("fontique", &["text"]),
            ("krilla", &["backend/krilla"]),
            ("metrics", &["observe"]),
            ("monotony", &["observe"]),
            ("parley", &["text"]),
            ("png", &["image"]),
            ("serde", &["wire"]),
            ("serde_json", &["wire"]),
            ("skrifa", &["text"]),
            ("thiserror", &[]),
            ("tracing", &["observe"]),
            ("unicode-segmentation", &["text"]),
            ("vello_cpu", &["backend/vello"]),
        ],
    ),
    (
        "cabochon-clerestory",
        &[
            ("cabochon-escutcheon", &[]),
            ("cabochon-lapidary", &[]),
            ("metrics", &["observe"]),
            ("thiserror", &[]),
            ("tracing", &["observe"]),
            ("unicode-segmentation", &["text_input"]),
        ],
    ),
    (
        "cabochon-clerestory-hosted",
        &[
            ("accesskit", &["event_loop/accessibility"]),
            ("accesskit_winit", &["event_loop/accessibility"]),
            ("cabochon-burin", &[]),
            ("cabochon-clerestory", &[]),
            ("cabochon-lapidary", &[]),
            ("softbuffer", &["present"]),
            ("thiserror", &[]),
            ("tracing", &[]),
            ("winit", &["present", "event_loop"]),
        ],
    ),
    (
        "cabochon-enfilade",
        &[("nutype", &[]), ("the-newtype", &[]), ("thiserror", &[])],
    ),
    (
        "cabochon-escutcheon",
        &[
            ("cabochon-lapidary", &[]),
            ("camino", &["source", "bin/escutcheon-check"]),
            ("cap-std", &["source", "bin/escutcheon-check"]),
            ("fluent-bundle", &["l10n"]),
            ("fluent-pseudo", &["l10n"]),
            ("kdl", &["parse"]),
            ("metrics", &["observe"]),
            ("thiserror", &[]),
            ("tracing", &["observe"]),
            ("unic-langid", &["l10n"]),
            ("usvg", &["icon"]),
        ],
    ),
    ("cabochon-fonts", &[]),
    (
        "cabochon-hello-window",
        &[
            ("cabochon-burin", &[]),
            ("cabochon-clerestory", &[]),
            ("cabochon-clerestory-hosted", &[]),
            ("cabochon-escutcheon", &[]),
            ("cabochon-fonts", &[]),
            ("cabochon-lapidary", &[]),
            ("camino", &[]),
            ("cap-std", &[]),
            ("cap-tempfile", &["export/publish"]),
            ("chumsky", &["script/syntax"]),
            ("clap", &["cli"]),
            ("logos", &["script/syntax"]),
            ("mockable", &[]),
            ("rustix", &["export/publish"]),
            ("serde", &["export/wire"]),
            ("serde_json", &["export/wire"]),
            ("tracing", &[]),
            ("tracing-subscriber", &["telemetry"]),
        ],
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
        "cabochon-provider-testkit",
        &[("cabochon-enfilade", &[]), ("thiserror", &[])],
    ),
    (
        "cabochon-runtime",
        &[
            ("cabochon-enfilade", &[]),
            ("inventory", &[]),
            ("monotony", &[]),
            ("newt-hype", &[]),
            ("nutype", &[]),
            ("thiserror", &[]),
            ("tracing", &[]),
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

/// Whether a member belongs to the substrate, the default for a new member.
pub(crate) fn is_substrate(package: &str) -> bool { !ABOVE_SUBSTRATE.contains(&package) }

/// Name the upper layer that a substrate member's dependency belongs to.
pub(crate) fn upper_layer(package: &str, dependency: &str) -> Option<&'static str> {
    UPPER_LAYERS
        .into_iter()
        .find(|layer| is_substrate(package) && dependency.contains(layer))
}
