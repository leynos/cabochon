//! Validate one on-disk bundle through the same compiler as the host.

use std::{
    io::{self, Write},
    process::ExitCode,
};

use cabochon_escutcheon::{DirectorySource, LocaleChain, compile};

/// Keep argument handling explicit and preserve output errors.
fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args = std::env::args_os()
        .skip(1)
        .take(4)
        .map(|arg| arg.into_string().map_err(|_| "invalid UTF-8 argument"))
        .collect::<Result<Vec<_>, _>>()?;
    let (directory, tag) = match args.as_slice() {
        [directory] => (directory, "en-GB"),
        [directory, flag, tag] if flag == "--locale" => (directory, tag.as_str()),
        _ => return Err("usage: escutcheon-check DIRECTORY [--locale TAG]".into()),
    };
    let source = DirectorySource::open(directory)?;
    let resources = compile(&source, &LocaleChain::new(&[tag])?)?;
    let model = &resources.declarations;
    let menus: usize = model.menus.values().map(Vec::len).sum();
    let fields = [
        (model.commands.len(), "command"),
        (menus, "menu"),
        (model.dialogs.len(), "dialog"),
        (model.inspectors.len(), "inspector"),
        (resources.icons.len(), "icon"),
        (resources.locale_count(), "locale"),
    ];
    let summary = fields
        .map(|(n, noun)| {
            let plural = if n == 1 { "" } else { "s" };
            format!("{n} {noun}{plural}")
        })
        .join(", ");
    writeln!(io::stdout().lock(), "ok: {summary}")?;
    Ok(())
}

fn main() -> io::Result<ExitCode> {
    match run() {
        Ok(()) => Ok(ExitCode::SUCCESS),
        Err(error) => {
            writeln!(io::stderr().lock(), "{error}")?;
            Ok(ExitCode::FAILURE)
        }
    }
}
