//! Direct Rust authoring sample using the host's typed bindings.

use super::{Definition, Presentation};

/// Two methods over the same base amount and two ways to display it.
pub(super) fn currency() -> Definition {
    Definition {
        dynamic: None,
        provider: "cabochon.currency",
        base: "GBP",
        read: "amount.read",
        write: "amount.replace",
        views: vec![
            Presentation::new("sterling", "GBP", 1, 1),
            Presentation::new("euro", "EUR", 6, 5),
        ],
    }
}
