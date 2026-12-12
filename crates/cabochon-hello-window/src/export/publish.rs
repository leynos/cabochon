//! Stage complete bundles under the destination's parent before publication.

use std::io;

use camino::Utf8Path;
use cap_std::{ambient_authority, fs_utf8::Dir};
use cap_tempfile::utf8::TempDir;

use crate::Error;

/// Stage all files before exposing a single directory entry.
pub(super) fn write(out: &Utf8Path, force: bool, files: super::Files) -> Result<(), Error> {
    let name = out.file_name().ok_or("expected a named export directory")?;
    let parent = out
        .parent()
        .filter(|dir| !dir.as_str().is_empty())
        .unwrap_or_else(|| Utf8Path::new("."));
    let root = Dir::open_ambient_dir(parent, ambient_authority())?;
    let replace = replace_existing(&root, name, force, out)?;
    let temporary = TempDir::new_in(&root)?;
    temporary.create_dir("bundle")?;
    let stage = temporary.open_dir("bundle")?;
    stage.create_dir("clipboard")?;
    for (file, bytes) in files {
        stage.write(file, bytes)?;
    }
    drop(stage);
    if replace {
        swap(&temporary, &root, name)?;
    } else {
        temporary.rename("bundle", &root, name)?;
    }
    temporary
        .close()
        .map_err(|_| "bundle published but cleanup failed")?;
    Ok(())
}

/// Reject links and non-directories even for explicit replacement.
fn replace_existing(root: &Dir, name: &str, force: bool, out: &Utf8Path) -> Result<bool, Error> {
    match root.symlink_metadata(name) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error.into()),
        Ok(meta) if !meta.is_dir() => return Err("destination is not a directory".into()),
        Ok(_) => {}
    }
    if Utf8Path::new(".")
        .canonicalize_utf8()?
        .starts_with(out.canonicalize_utf8()?)
    {
        return Err("cannot replace the working directory or an ancestor".into());
    }
    let nonempty = root.read_dir(name)?.next().transpose()?.is_some();
    if nonempty && !force {
        return Err("non-empty export directory requires --force".into());
    }
    Ok(nonempty)
}

/// Exchange names so even forced replacement has no missing-directory interval.
#[cfg(target_os = "linux")]
fn swap(stage: &Dir, root: &Dir, name: &str) -> Result<(), Error> {
    rustix::fs::renameat_with(
        stage,
        "bundle",
        root,
        name,
        rustix::fs::RenameFlags::EXCHANGE,
    )?;
    Ok(())
}

/// Fail closed where a portable rename cannot replace a filled directory.
#[cfg(not(target_os = "linux"))]
fn swap(_: &Dir, _: &Dir, _: &str) -> Result<(), Error> {
    Err("this host cannot atomically replace a non-empty directory".into())
}
