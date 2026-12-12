//! Validate invocation and locale before opening resources or windows.

use camino::Utf8PathBuf;
use clap::{Parser, Subcommand, ValueEnum};
use mockable::Env;

/// Invocation of the substrate reference application.
#[derive(Parser)]
#[command(name = "cabochon-hello-window", version)]
pub(crate) struct Options {
    /// Replace the built-in Escutcheon directory.
    #[arg(long, global = true)]
    pub resources: Option<Utf8PathBuf>,
    /// Preferred locale tag. Defaults to the host's message language.
    #[arg(long, global = true)]
    locale: Option<String>,
    /// Font collection for this session.
    #[arg(long, global = true)]
    pub fonts: Option<Fonts>,
    /// Requested operation.
    #[command(subcommand)]
    pub command: Operation,
}

/// Application entry points.
#[derive(Subcommand)]
pub(crate) enum Operation {
    /// Run a session.
    Run {
        /// Window system.
        #[arg(long, value_enum, default_value = "hosted")]
        shell: Shell,
        /// Input events from a UTF-8 script.
        #[arg(long)]
        script: Option<Utf8PathBuf>,
        /// Stop after one successful presentation.
        #[arg(long, conflicts_with = "script")]
        exit_after_first_frame: bool,
        /// Destination for File > Export.
        #[arg(long)]
        export_dir: Option<Utf8PathBuf>,
    },
    /// Publish every output for the same document snapshot.
    Export {
        /// Directory to create or fill.
        #[arg(long)]
        out: Utf8PathBuf,
        /// Replace an existing non-empty directory and its contents.
        #[arg(long)]
        force: bool,
    },
}

/// Shell selection.
#[derive(Clone, Copy, ValueEnum)]
pub(crate) enum Shell {
    /// Present the session in a native window.
    Hosted,
    /// Run scripted events without a display.
    Headless,
}

/// Font fallback policy.
#[derive(Clone, Copy, ValueEnum, Eq, PartialEq)]
pub(crate) enum Fonts {
    /// Use the checked-in fonts.
    Bundled,
    /// Also load regular system fallback faces.
    #[value(name = "bundled+system")]
    System,
}

/// Select the first non-empty message language before stripping encoding.
pub(crate) fn language(env: &impl Env) -> String {
    let raw = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .filter_map(|key| env.string(key))
        .find(|value| !value.is_empty())
        .unwrap_or_default();
    match raw.split(['.', '@']).next().unwrap_or_default() {
        "" | "C" | "POSIX" => "en-GB".into(),
        tag => tag.replace('_', "-"),
    }
}

/// Resolve explicit options first, e.g. `run --locale ar-XB`.
pub(crate) fn parse(env: &impl Env) -> (Options, String) {
    let mut options = Options::parse();
    let locale = options.locale.take().unwrap_or_else(|| language(env));
    (options, locale)
}

#[cfg(test)]
mod tests {
    //! Mock language preferences without modifying the process.
    use mockable::MockEnv;
    use rstest::rstest;

    use super::language;

    #[rstest]
    #[case("C.UTF-8", "en-GB")]
    #[case("", "en-GB")]
    #[case("fr_CA.UTF-8", "fr-CA")]
    #[case("ar_XB@custom", "ar-XB")]
    fn locale(#[case] host: &'static str, #[case] expected: &str) {
        let mut environment = MockEnv::new();
        environment
            .expect_string()
            .returning(move |name| match name {
                "LC_ALL" => Some(String::new()),
                "LC_MESSAGES" => Some(host.to_owned()),
                _ => None,
            });
        pretty_assertions::assert_eq!(language(&environment), expected, "host normalization");
    }
}
