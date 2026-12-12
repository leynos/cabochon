//! Open a local exercise through the desktop adapter or the same direct commands.
mod options;
mod output;
mod placement;
mod project;
mod route;
mod window;

use std::{io::Write, process::ExitCode};

use cabochon_currency::CurrencyError;

/// Stable categories keep serialized input and paths out of operator messages.
#[derive(Debug, thiserror::Error)]
enum DeskError {
    /// Refused database operation.
    #[error(transparent)]
    Store(#[from] cabochon_store::StoreError),
    /// Malformed semantic token.
    #[error("invalid object or revision identifier")]
    Identity(#[from] cabochon_enfilade::ZeroToken),
    /// Ambiguous declarations are never installed.
    #[error(transparent)]
    Registry(#[from] cabochon_runtime::RegistryError),
    /// Preserve serialization failures without exposing the document body.
    #[error("cannot encode placement")]
    Encoding(#[from] placement::EncodingError),
    /// Dispatch refusal.
    #[error(transparent)]
    Denied(#[from] cabochon_runtime::Denial),
    /// A selector failed.
    #[error(transparent)]
    Currency(#[from] CurrencyError),
    /// User chose to withhold writes.
    #[error("write access required to change this document")]
    ReadOnly,
    /// Invalid edit buffer.
    #[error("enter signed integer hundredths")]
    Amount,
    /// Incompatible document.
    #[error("check the placement in the selected document")]
    Document,
    /// Missing provider.
    #[error("load the currency provider to open this object")]
    Provider,
    /// Unavailable source.
    #[error("create or restore the source amount first")]
    Missing,
    /// Wrong insertion mode.
    #[error("insert once, then choose a presentation")]
    Placement,
}

/// Preserve the cause of a command failure at the executable boundary.
type Failure = Box<dyn std::error::Error>;

/// Write command output only at the executable boundary.
fn main() -> ExitCode {
    match options::run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            if writeln!(std::io::stderr().lock(), "cabochon-desk: {error}").is_err() {
                return ExitCode::from(2);
            }
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests;
