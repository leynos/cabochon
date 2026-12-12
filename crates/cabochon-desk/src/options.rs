//! CLI and trusted source selection for the currency document.
use std::io::{Read, Write};

use cabochon_currency::{Definition, Presentation};
use cabochon_enfilade::{Revision, Token};
use cabochon_store::LocalStore;
use cap_std::{ambient_authority, fs_utf8::Dir};
use clap::{Parser, ValueEnum};

use crate::{
    Failure,
    project::{Action, Desk, Fields},
    window::Window,
};

/// Direct commands and native sessions operate on the same project.
#[derive(Parser)]
struct Options {
    /// Existing local directory reserved for this exercise.
    #[arg(long)]
    project: String,
    /// Load a compact declaration relative to the project.
    #[arg(long)]
    declaration: Option<String>,
    /// Choose the installed provider implementation.
    #[arg(long, value_enum, default_value = "compact")]
    binding: Binding,
    /// Open with only read authority.
    #[arg(long)]
    read_only: bool,
    /// Deliver this operation as a native window command.
    #[arg(long)]
    hosted: bool,
    /// Optional expected revision in hexadecimal.
    #[arg(long)]
    expected: Option<String>,
    /// Desired view name for insert or select.
    #[arg(long)]
    view: Option<String>,
    /// New source balance in signed integer hundredths.
    #[arg(
        long,
        allow_negative_numbers = true,
        required_if_eq("operation", "save")
    )]
    minor: Option<i64>,
    /// Open the desktop by default.
    #[arg(value_enum, default_value = "open")]
    operation: Operation,
    /// Emit one rendering instead of the inspector on a direct inspect request.
    #[arg(long, value_enum, conflicts_with = "hosted")]
    emit: Option<crate::output::Output>,
}

/// Select exactly one authority-independent provider route.
#[derive(Clone, Copy, ValueEnum)]
enum Binding {
    /// Read a bounded compact declaration.
    Compact,
    /// Use compiled Rust methods.
    Rust,
    /// Exercise an absent provider.
    Offline,
}

/// A single command or a complete interactive session.
#[derive(Clone, Copy, ValueEnum)]
enum Operation {
    /// Interactive window.
    Open,
    /// Inspect the current committed document.
    Inspect,
    /// Initialize the currency object.
    Create,
    /// Insert the currency object into a document.
    Insert,
    /// Write the inspector amount.
    Save,
    /// Update the placement's chosen view.
    Select,
}

/// Both routes construct equivalent methods without leaking a source buffer.
fn definition(options: &Options) -> Result<Option<Definition>, Failure> {
    if matches!(options.binding, Binding::Offline) {
        return Ok(None);
    }
    if matches!(options.binding, Binding::Rust) {
        let views = vec![
            Presentation::new("sterling", "GBP", 1, 1)?,
            Presentation::new("euro", "EUR", 6, 5)?,
        ];
        return Ok(Some(Definition::new(
            "cabochon.currency",
            "GBP",
            ("amount.read", "amount.replace"),
            views,
        )?));
    }
    let source = if let Some(path) = &options.declaration {
        let directory = Dir::open_ambient_dir(&options.project, ambient_authority())?;
        let mut bytes = String::new();
        directory
            .open(path)?
            .take(4097)
            .read_to_string(&mut bytes)?;
        bytes
    } else {
        include_str!("../../cabochon-currency/currency.selectors").to_owned()
    };
    Ok(Some(Definition::parse(&source)?))
}

/// Parse a supplied optimistic token before opening the database.
fn expected(raw: &str) -> Result<Revision, Failure> {
    let mut bytes = [0; 16];
    hex::decode_to_slice(raw, &mut bytes).map_err(|_| "expected 32 hexadecimal digits")?;
    Ok(Revision::from_bytes(bytes)?)
}

/// Route one operation then expose its resulting inspector.
pub(super) fn run() -> Result<(), Failure> {
    let options = Options::parse();
    if options.declaration.is_some() && !matches!(options.binding, Binding::Compact) {
        return Err("a declaration requires the compact binding".into());
    }
    let expected = options.expected.as_deref().map(expected).transpose()?;
    let definition = definition(&options)?;
    let desk = Desk {
        definition,
        store: LocalStore::open(&options.project)?,
        read_only: options.read_only,
    };
    let page = desk.page()?;
    if let Some(device) = options.emit {
        if !matches!(options.operation, Operation::Inspect) {
            return Err("use --emit with inspect".into());
        }
        let bytes = crate::output::render(&page, device)?;
        std::io::stdout().lock().write_all(&bytes)?;
        return Ok(());
    }
    let minor = options
        .minor
        .or_else(|| page.balance.map(|b| b.amount.0))
        .map(|n| n.to_string())
        .unwrap_or_default();
    let fields = Fields {
        minor,
        view: options.view.unwrap_or_else(|| {
            if page.inspector.placement.is_some() {
                page.inspector.view.clone()
            } else {
                "euro".into()
            }
        }),
        expected,
    };
    let mut app = Window::new(desk, page, fields);
    let action = match options.operation {
        Operation::Open | Operation::Inspect => None,
        Operation::Create => Some(Action::Create),
        Operation::Insert => Some(Action::Insert),
        Operation::Save => Some(Action::Save),
        Operation::Select => Some(Action::Select),
    };
    let interactive = matches!(options.operation, Operation::Open);
    let result = if interactive || options.hosted {
        crate::window::run(app, action, interactive)?
    } else {
        if let Some(command) = action {
            app.apply(command)?;
        }
        app.report()?
    };
    writeln!(std::io::stdout().lock(), "{result}")?;
    Ok(())
}
