//! Settings shared by every Cargo build that a test starts.
//!
//! The root suite and member crates include this file, so it depends only on
//! the standard library.

/// Settings that would otherwise differ between the warm-up and the suite. A
/// difference in flags, profile or linker makes Cargo rebuild dependencies.
/// Coverage tools change several of them, and the CI coverage action removes
/// the backend selection even when its workflow sets one. Offline mode keeps a
/// missing dependency from being downloaded.
pub(crate) const FIXED: [(&str, &str); 5] = [
    ("RUSTDOCFLAGS", ""),
    ("CARGO_PROFILE_DEV_CODEGEN_BACKEND", "llvm"),
    ("CARGO_PROFILE_DEV_DEBUG", "0"),
    ("CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER", "clang"),
    ("CARGO_NET_OFFLINE", "true"),
];

/// Select the lines in which Cargo names a compiled dependency.
pub(crate) fn compiled(report: &str) -> Vec<String> {
    report
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with("Compiling ") || line.starts_with("Checking "))
        .map(str::to_owned)
        .collect()
}
