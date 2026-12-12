//! What `#[derive(Part)]` refuses, each with the error it gives.

#[test]
fn the_derive_refuses() {
    trybuild::TestCases::new().compile_fail("tests/refused/*.rs");
}
