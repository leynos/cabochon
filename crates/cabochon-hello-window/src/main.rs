//! Launch a resource-defined application without an object runtime.

mod app;
mod cli;
mod export;
mod fonts;
mod resources;
mod script;
mod telemetry;

use std::{
    io::{self, Write},
    process::ExitCode,
    sync::Arc,
};

use cabochon_burin::ParleyTextLayout;
use cabochon_clerestory::{
    DeviceSize,
    HostEvent,
    Input,
    Session,
    WindowId,
    shell::headless::HeadlessShell,
};
use cabochon_lapidary::Scale120;
use cli::{Fonts, Operation, Shell};

/// Opaque errors end at the application boundary.
type Error = Box<dyn std::error::Error>;

/// Keep failed operations distinct from successful, empty output.
fn main() -> ExitCode {
    telemetry::start();
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            if writeln!(io::stderr().lock(), "hello-window: {error}").is_err() {
                return ExitCode::from(2);
            }
            ExitCode::FAILURE
        }
    }
}

/// Configure resources and font policy before host creation.
fn run() -> Result<(), Error> {
    let (options, locale) = cli::parse(&mockable::DefaultEnv);
    let bundle = resources::load(&locale, options.resources.as_deref())?;
    let (destination, default) = match &options.command {
        Operation::Run { export_dir, .. } => (export_dir.clone(), Fonts::System),
        Operation::Export { .. } => (None, Fonts::Bundled),
    };
    let layout = fonts::layout(options.fonts.unwrap_or(default))?;
    let application = app::Hello::new(&bundle, layout.clone(), destination)?;
    let mut session = Session::new(application, bundle, layout.clone())?;
    match options.command {
        Operation::Run {
            shell: Shell::Hosted,
            script,
            exit_after_first_frame,
            ..
        } => hosted(&mut session, script.as_deref(), exit_after_first_frame),
        operation => headless(session, operation, &layout),
    }
}

/// Use the same initial scene for scripted interaction and unattended export.
fn headless(
    mut session: Session<app::Hello>,
    operation: Operation,
    layout: &Arc<ParleyTextLayout>,
) -> Result<(), Error> {
    let mut shell = HeadlessShell::default();
    let id = session.open("hello", WindowId(1), &mut shell)?;
    let size = DeviceSize {
        width: 1080,
        height: 640,
    };
    let config = Input::Configure(size, Scale120::new(120).ok_or("invalid scale")?);
    session.handle(HostEvent::Window(id, config), &mut shell)?;
    let frame = shell.frames.get(&id).ok_or("missing first frame")?;
    match operation {
        Operation::Export { out, force } => {
            export::export(&frame.document, layout.as_ref(), &out, force)
        }
        Operation::Run {
            script,
            exit_after_first_frame,
            ..
        } => script::play(
            &mut session,
            (&mut shell, id),
            script.as_deref(),
            exit_after_first_frame,
        ),
    }
}

/// Report observations only after native delivery has completed.
fn hosted(
    session: &mut Session<app::Hello>,
    file: Option<&camino::Utf8Path>,
    first: bool,
) -> Result<(), Error> {
    use cabochon_clerestory_hosted::{Mode, run as desktop};
    let mode = match file {
        Some(path) => Mode::Replay(script::load(path)?),
        None if first => Mode::FirstFrame,
        None => Mode::Interactive,
    };
    let report = desktop(session, "hello", mode)?;
    let mut output = io::stdout().lock();
    if file.is_some() {
        writeln!(output, "trees={:?}", report.semantics)?;
    }
    script::commands(&mut output, &report.commands)?;
    if session.application().failed {
        return Err("application command failed".into());
    }
    writeln!(
        output,
        "hello-window: shell=hosted windows=1 frames={} accessibility_nodes={} exit=0",
        report.frames, report.accessibility_nodes
    )?;
    Ok(())
}
