//! One bounded project request per process. Project state lives in the coordinator.
mod editors;
mod embed;
mod evaluate;
mod formula;
mod notes;
mod page;
mod panel;
mod window;
mod wire;
use std::{
    io::{Read, Write},
    process::ExitCode,
};

use cabochon_store::{Batch, Decision, LocalStore};
use serde::Deserialize;
use serde_json::Value;
use wire::Key;

/// Content-free project command failures.
#[derive(Debug, thiserror::Error)]
pub(crate) enum Error {
    /// Device failure leaves the original project untouched.
    #[error("cannot present this page")]
    Presentation,
    /// Unrecognized request or malformed data.
    #[error("invalid request, identifier or project content")]
    Invalid,
    /// Location or resource limit exceeded.
    #[error("check location, link, placement and size limits")]
    Bounds,
    /// Identifier could not be resolved.
    #[error("selected object or revision is unavailable")]
    Missing,
    /// The visible revision changed.
    #[error("reload the object before editing")]
    Conflict,
    /// No safe predecessor.
    #[error("no earlier edit to undo")]
    History,
    /// The session withheld write authority.
    #[error("write permission required")]
    Denied,
    /// Reserved identity.
    #[error(transparent)]
    Token(#[from] cabochon_enfilade::ZeroToken),
    /// Coordinator rejected publication.
    #[error(transparent)]
    Store(#[from] cabochon_store::StoreError),
    /// Device failure.
    #[error("project input or output failed")]
    Io(#[from] std::io::Error),
}

/// Shared typed command outcome.
type Result<T> = std::result::Result<T, Error>;

/// One command against the active local project.
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "kebab-case", deny_unknown_fields)]
enum Request {
    /// Open a focused editor by semantic identity.
    Focus(editors::Focus),
    /// Group locations in folder order.
    Tree,
    /// Allocate a new note and catalogue entry.
    Create {
        /// Slash-separated path relative to the project.
        folder: String,
        /// Single location component.
        title: String,
        /// Original author text.
        text: String,
    },
    /// Read one note with resolved presentations.
    Show {
        /// Stable identity independent of position.
        id: Key,
        /// Providers disabled for this inspection.
        #[serde(default)]
        disabled: Vec<String>,
    },
    /// Apply one optimistic mutation.
    Edit {
        /// Stable identity independent of position.
        id: Key,
        /// Required current revision.
        expected: String,
        /// Operation on the selected note.
        change: notes::Change,
    },
}

/// Exclusive ownership of the local coordinator.
struct Session {
    /// Local publication authority.
    store: LocalStore,
    /// Explicit user access ceiling.
    writable: bool,
}
impl Session {
    /// Force optimistic checks before the durable decision.
    fn publish(&mut self, batch: &Batch) -> Result<()> {
        if !self.writable {
            return Err(Error::Denied);
        }
        match self.store.commit(batch, || self.writable)? {
            Decision::Committed => Ok(()),
            Decision::Aborted => Err(Error::Denied),
        }
    }

    /// Dispatch against one immutable snapshot.
    fn execute(&mut self, request: Request) -> Result<Value> {
        let snapshot = self.store.snapshot()?;
        match request {
            Request::Focus(focus) => focus.open(self),
            Request::Tree => notes::tree(&snapshot),
            Request::Show { id, disabled } => notes::show(&snapshot, id, &disabled),
            Request::Create {
                folder,
                title,
                text,
            } => {
                let (id, batch) = notes::create(&snapshot, folder, title, text)?;
                self.apply(id, &batch)
            }
            Request::Edit {
                id,
                expected,
                change,
            } => {
                let batch = notes::edit(&snapshot, id, wire::parse(&expected)?, change)?;
                self.apply(id, &batch)
            }
        }
    }

    /// Publish before displaying the resulting note.
    fn apply(&mut self, id: Key, batch: &Batch) -> Result<Value> {
        self.publish(batch)?;
        let project = self.store.snapshot()?;
        notes::show(&project, id, &[])
    }
}

/// Archive imports and interactive commands have separate input budgets.
fn input(limit: u64) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    std::io::stdin()
        .lock()
        .take(limit + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(Error::Bounds);
    }
    Ok(bytes)
}

/// Select archive transfer or one standard input command.
fn run() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let root = args.next().ok_or(Error::Invalid)?;
    let mode = args.next().unwrap_or_default();
    let mode_name = mode.to_str().ok_or(Error::Invalid)?;
    if matches!(mode_name, "formula" | "formula-desktop" | "formula-hosted") {
        return formula_request(
            root.to_str().ok_or(Error::Invalid)?,
            formula::Consent::parse(args)?,
            mode_name,
        );
    }
    if args.next().is_some() {
        return Err(Error::Invalid);
    }
    let mut session = Session {
        store: LocalStore::open(root.to_str().ok_or(Error::Invalid)?)?,
        writable: mode_name.is_empty() || mode_name == "evaluate",
    };
    let mut output = std::io::stdout().lock();
    match mode_name {
        "desktop" | "hosted" => show_window(session, mode_name, &mut output)?,
        "evaluate" => measure(&mut session, &mut output)?,
        "export" => output.write_all(session.store.snapshot()?.export())?,
        "import" => session.store.install(&input(16 * 1024 * 1024)?, || true)?,
        "" | "read-only" | "pdf" | "accessibility" => {
            present(&mut session, mode_name, &mut output)?;
        }
        _ => return Err(Error::Invalid),
    }
    Ok(())
}
/// Relay the final native inspection after closing the session.
fn show_window(session: Session, mode: &str, output: &mut impl Write) -> Result<()> {
    let result = window::run(session, request()?, mode == "desktop")?;
    writeln!(output, "{result}")?;
    Ok(())
}

/// Emit only the fixed, aggregate measurement fields.
fn measure(session: &mut Session, output: &mut impl Write) -> Result<()> {
    let totals = evaluate::run(session, request()?)?;
    writeln!(output, "{}", serde_json::json!(totals))?;
    Ok(())
}

/// Decode one bounded request at the application boundary.
fn request<T: serde::de::DeserializeOwned>() -> Result<T> {
    serde_json::from_slice(&input(128 * 1024)?).map_err(|_| Error::Invalid)
}

/// Write only a complete projection or a complete inspection result.
fn present(session: &mut Session, mode_name: &str, output: &mut impl Write) -> Result<()> {
    let value = session.execute(request()?)?;
    if matches!(mode_name, "pdf" | "accessibility") {
        output.write_all(&page::export(&value, mode_name == "accessibility")?)?;
    } else {
        writeln!(output, "{value}")?;
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            if writeln!(std::io::stderr().lock(), "workspace: {error}").is_err() {
                return ExitCode::from(2);
            }
            ExitCode::FAILURE
        }
    }
}

/// Process consent is supplied by the launcher and never loaded from an archive.
fn formula_request(path: &str, consent: formula::Consent, mode: &str) -> Result<()> {
    let mut store = LocalStore::open(path)?;
    let value = if mode == "formula" {
        formula::run(&mut store, &consent, request()?)?
    } else {
        panel::run(store, consent, request()?, mode == "formula-desktop")?
    };
    writeln!(std::io::stdout().lock(), "{value}")?;
    Ok(())
}
