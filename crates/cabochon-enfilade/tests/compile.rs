//! Preserve semantic token boundaries at compile time.

use rstest::rstest;

#[rstest]
fn identity_and_trait_bounds() {
    let cases = trybuild::TestCases::new();
    cases.compile_fail("tests/ui/revision_is_not_object.rs");
    cases.compile_fail("tests/ui/plain_type_is_not_token.rs");
    cases.pass("tests/ui/semantic_tokens_compile.rs");
}
