//! Verified geometry kernels shared by validation, resolution and output.
//!
//! Cargo compiles this module as ordinary Rust, because `verus!` erases the
//! specifications. `verus/lapidary_proofs.rs` includes the same files, so
//! `make verus` proves the code that ships instead of a separate model. Keep
//! the module self-contained: it may use only `vstd` and its own siblings.

pub mod damage;
pub mod decimal;
pub mod device;
pub mod hit;
pub mod lattice;
pub mod transform;
pub mod winding;
