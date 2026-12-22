//! The wrong page of each structure (docs/components.md §3.6) does not compile, and the error names the missing piece.
//! Each case in `diagnostics/` is a few lines of that page; its `.stderr` is the compiler's answer, written by the
//! flake's compiler (`TRYBUILD=overwrite cargo test -p components --test diagnostics` writes it again).

#[test]
fn the_wrong_page_is_refused_and_the_error_names_the_missing_piece() {
    trybuild::TestCases::new().compile_fail("tests/diagnostics/*.rs");
}
