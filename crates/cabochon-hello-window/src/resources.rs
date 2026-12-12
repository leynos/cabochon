//! Compile the same resource directory from immutable bytes or a host path.

use cabochon_escutcheon::{
    DirectorySource,
    LocaleChain,
    MemorySource,
    ResourceBundle,
    ResourcePath,
    compile,
};
use camino::Utf8Path;

use crate::Error;

/// Preserve relative resource names in diagnostics for both sources.
pub(crate) fn load(locale: &str, path: Option<&Utf8Path>) -> Result<ResourceBundle, Error> {
    let chain = LocaleChain::new(&[locale])?;
    if let Some(folder) = path {
        return Ok(compile(&DirectorySource::open(folder.as_str())?, &chain)?);
    }
    let source = MemorySource::new([
        (
            ResourcePath::new("hello.escutcheon.kdl")?,
            include_str!("../resources/hello.escutcheon.kdl").to_owned(),
        ),
        (
            ResourcePath::new("icons/hello.svg")?,
            include_str!("../resources/icons/hello.svg").to_owned(),
        ),
        (
            ResourcePath::new("locales/en-GB/hello.ftl")?,
            include_str!("../resources/locales/en-GB/hello.ftl").to_owned(),
        ),
    ]);
    Ok(compile(&source, &chain)?)
}
