//! Bounded event scripts driving the same host events as a desktop adapter.

mod syntax;

/// Load a complete bounded script before opening the display.
pub(crate) fn load(
    path: &camino::Utf8Path,
) -> Result<Vec<cabochon_clerestory::Input>, crate::Error> {
    syntax::parse(&read(path)?)
}

use std::io::{Read, Write};

use cabochon_clerestory::{
    AccessibleNode,
    HostEvent,
    Role,
    Session,
    SessionStatus,
    shell::{HostWindowId, headless::HeadlessShell},
};
use camino::Utf8Path;
use cap_std::{ambient_authority, fs_utf8::Dir};

use crate::{Error, app::Hello};

/// Read a regular file only. Never interpret script input as shell syntax.
fn read(path: &Utf8Path) -> Result<String, Error> {
    let parent = path
        .parent()
        .filter(|p| !p.as_str().is_empty())
        .unwrap_or_else(|| Utf8Path::new("."));
    let dir = Dir::open_ambient_dir(parent, ambient_authority())?;
    let name = path.file_name().ok_or("invalid script name")?;
    if !dir.symlink_metadata(name)?.is_file() {
        return Err("expected regular script file".into());
    }
    let mut source = String::new();
    dir.open(name)?.take(65537).read_to_string(&mut source)?;
    if source.len() > 65536 {
        return Err("script exceeds 64 KiB".into());
    }
    Ok(source)
}

/// Count the emitted roles, including semantic content under the canvas.
fn count(node: &AccessibleNode) -> usize { 1 + node.children.iter().map(count).sum::<usize>() }

/// Print the application transcript independently of diagnostic tracing.
pub(crate) fn play(
    session: &mut Session<Hello>,
    host: (&mut HeadlessShell, HostWindowId),
    path: Option<&Utf8Path>,
    first: bool,
) -> Result<(), Error> {
    let (shell, id) = host;
    let mut output = std::io::stdout().lock();
    let root = &shell
        .frames
        .get(&id)
        .ok_or("missing frame")?
        .accessibility
        .root;
    let names = root
        .children
        .iter()
        .filter(|node| node.role == Role::MenuBar)
        .flat_map(|bar| bar.children.iter().map(|n| n.name.as_str()))
        .collect::<Vec<_>>();
    writeln!(
        output,
        "window={:?} menus={names:?} accessibility_nodes={}",
        root.name,
        count(root)
    )?;
    let mut frames = 1;
    if let Some(file) = path.filter(|_| !first) {
        let events = load(file)?;
        let mut trace = cabochon_clerestory_hosted::ReplayTrace::default();
        let mut observe = |reference: &HeadlessShell| {
            reference
                .frames
                .get(&id)
                .map(|f| trace.observe(f))
                .ok_or("missing frame")
        };
        let mut semantics = vec![observe(shell)?];
        for event in events {
            if session.handle(HostEvent::Window(id, event), shell)? == SessionStatus::Finished {
                break;
            }
            frames += 1;
            semantics.push(observe(shell)?);
        }
        writeln!(output, "trees={semantics:?}")?;
    }
    commands(&mut output, shell.log.iter().map(|(_, record)| record))?;
    writeln!(
        output,
        "shell=headless windows={} frames={frames}",
        shell.windows.len()
    )?;
    if session.application().failed {
        return Err("application command failed".into());
    }
    Ok(())
}

/// Emit the same ordered command transcript for desktop and reference delivery.
pub(crate) fn commands<'a>(
    output: &mut impl Write,
    log: impl IntoIterator<Item = &'a cabochon_clerestory::shell::Dispatch>,
) -> std::io::Result<()> {
    for dispatch in log {
        writeln!(
            output,
            "command={} outcome={:?}",
            dispatch.command.0, dispatch.outcome
        )?;
    }
    Ok(())
}
