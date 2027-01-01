//! An enum that is no sum of applications does not compile, and the error is at the case to change. Each `.stderr` is the
//! compiler's answer, written by the flake's compiler (`TRYBUILD=overwrite cargo test -p tiles-derive --test diagnostics`
//! writes it again).

#[test]
fn what_is_no_sum_of_applications_is_refused_at_its_case() {
    trybuild::TestCases::new().compile_fail("tests/diagnostics/*.rs");
}
