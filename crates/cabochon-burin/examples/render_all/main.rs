//! Render all workstation outputs into a caller-selected directory.

mod sample;
use camino::Utf8PathBuf;
use cap_std::{ambient_authority, fs_utf8::Dir};
use sample::{Error, Outputs};

/// Consume exactly one output path. Non-UTF-8 input is a recoverable error.
fn destination() -> Result<Utf8PathBuf, Error> {
    let mut args = std::env::args_os().skip(1);
    let (Some(flag), Some(name), None) = (args.next(), args.next(), args.next()) else {
        return Err("usage: render_all --out DIRECTORY".into());
    };
    if flag != "--out" || name.is_empty() {
        return Err("expected --out DIRECTORY".into());
    }
    Ok(Utf8PathBuf::from(
        name.into_string().map_err(|_| "expected UTF-8 directory")?,
    ))
}

/// All filenames are fixed. Repeating the example repairs partial writes.
fn publish(out: &Dir, files: Outputs) -> Result<(), Error> {
    out.create_dir_all("clipboard")?;
    let frame: Vec<u8> = files.screen.rgba().flatten().collect();
    for (name, bytes) in [
        ("interactive.rgba", frame),
        ("content.pdf", files.pdf),
        ("content-print.pdf", files.print),
        ("content.png", files.raster),
        ("thumbnail.png", files.thumbnail),
        ("accessibility.json", files.accessible),
        ("hit-map.json", files.hit.geometry),
        ("clipboard/content.png", files.clipboard.png),
        ("clipboard/content.pdf", files.clipboard.pdf),
        ("clipboard/geometry.json", files.clipboard.geometry),
    ] {
        out.write(name, bytes)?;
    }
    Ok(())
}

fn main() -> Result<(), Error> {
    let path = destination()?;
    let files = sample::render(&sample::scene()?)?;
    Dir::create_ambient_dir_all(&path, ambient_authority())?;
    let out = Dir::open_ambient_dir(path, ambient_authority())?;
    publish(&out, files)
}
