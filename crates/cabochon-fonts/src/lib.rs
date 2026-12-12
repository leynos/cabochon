//! Static regular-weight font subsets for deterministic hosted examples.

/// Latin, including Western European currencies and combining marks.
pub const LATIN: &[u8] = include_bytes!("../NotoSans/Regular.ttf");
/// Arabic shaping forms and marks.
pub const ARABIC: &[u8] = include_bytes!("../NotoSansArabic/Regular.ttf");
/// Hebrew letters and marks.
pub const HEBREW: &[u8] = include_bytes!("../NotoSansHebrew/Regular.ttf");
/// Simplified Chinese sample for the input-method fixture.
pub const CHINESE: &[u8] = include_bytes!("../NotoSansSC/Regular.ttf");
/// Canadian Aboriginal fallback for Fluent’s flipped D in ar-XB.
pub const CANADIAN: &[u8] = include_bytes!("../NotoSansCanadianAboriginal/Regular.ttf");

#[cfg(test)]
mod tests {
    //! Verify the actual bytes that downstream adapters receive.

    use sha2::{Digest, Sha256};

    use super::{ARABIC, CANADIAN, CHINESE, HEBREW, LATIN};

    #[rstest::rstest]
    #[case("NotoSans", LATIN)]
    #[case("NotoSansArabic", ARABIC)]
    #[case("NotoSansHebrew", HEBREW)]
    #[case("NotoSansSC", CHINESE)]
    #[case("NotoSansCanadianAboriginal", CANADIAN)]
    fn embedded_font_matches_manifest(#[case] family: &str, #[case] bytes: &[u8]) {
        let digest = hex::encode(Sha256::digest(bytes));
        let expected = format!("{digest}  {family}/Regular.ttf");
        assert!(
            include_str!("../SHA256SUMS")
                .lines()
                .any(|line| line == expected),
            "unrecorded subset {expected}"
        );
    }
}
