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
    let session = Session::new(application, bundle, layout.clone())?;
    headless(session, options.command, &layout)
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
            shell: Shell::Headless,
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
