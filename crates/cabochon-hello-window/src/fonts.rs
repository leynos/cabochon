//! Registration order defines stable font keys in the export manifest.

use std::{io::Read, sync::Arc};

use cabochon_burin::ParleyTextLayout;
use cabochon_fonts::{ARABIC, CANADIAN, CHINESE, HEBREW, LATIN};
use cap_std::{ambient_authority, fs_utf8::Dir};

use crate::{Error, cli::Fonts};

/// Bundled font names and checked-in bytes.
pub(crate) const FACES: [(&str, &[u8]); 5] = [
    ("Noto Sans", LATIN),
    ("Noto Sans Arabic", ARABIC),
    ("Noto Sans Hebrew", HEBREW),
    ("Noto Sans SC", CHINESE),
    ("Noto Sans Canadian Aboriginal", CANADIAN),
];

/// Use host faces only for missing clusters, in a bounded order.
pub(crate) fn layout(policy: Fonts) -> Result<Arc<ParleyTextLayout>, Error> {
    let mut fonts = FACES
        .iter()
        .map(|face| Arc::from(face.1))
        .collect::<Vec<_>>();
    if policy == Fonts::System {
        for path in [
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/dejavu-sans-fonts/DejaVuSans.ttf",
        ] {
            if let Some(bytes) = read_system(path)? {
                fonts.push(bytes.into());
                break;
            }
        }
    }
    Ok(Arc::new(ParleyTextLayout::new(fonts)?))
}

/// Missing optional faces are distinct from corrupt or unreadable ones.
fn read_system(path: &str) -> Result<Option<Vec<u8>>, Error> {
    let root = Dir::open_ambient_dir("/", ambient_authority())?;
    let mut bytes = Vec::new();
    match root.open(path.trim_start_matches('/')) {
        Ok(file) => {
            file.take(8_388_609).read_to_end(&mut bytes)?;
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    }
    if bytes.len() > 8_388_608 {
        return Err("system font exceeds eight MiB".into());
    }
    Ok(Some(bytes))
}

#[cfg(test)]
mod tests {
    //! Distinguish unavailable system faces from refused inputs.
    use pretty_assertions::assert_eq;
    use rstest::rstest;

    use super::read_system;

    #[rstest]
    fn oversized_font() -> Result<(), crate::Error> {
        let sample = tempfile::NamedTempFile::new()?;
        super::Dir::open_ambient_dir("/", super::ambient_authority())?
            .open_with(
                sample
                    .path()
                    .strip_prefix("/")?
                    .to_str()
                    .ok_or("font path")?,
                cap_std::fs::OpenOptions::new().write(true),
            )?
            .set_len(8_388_609)?;
        let path = sample.path().to_str().ok_or("path")?;
        let reason = read_system(path).expect_err("unbounded face").to_string();
        assert_eq!(reason, "system font exceeds eight MiB", "wrong font budget");
        assert_eq!(
            read_system(&format!("{path}/not-a-directory")).is_err(),
            true,
            "invalid font path ignored"
        );
        Ok(())
    }
}
