//! Every press of the example answers, in a page with no rows, one row and several.

use prosopon_example::{Example, Model, Msg};
use viewtree::silent_presses;

fn with_rows(rows: usize) -> Model {
    let (mut model, _) = Model::start("ada", 1_767_225_600_000);
    for _ in 0..rows {
        model.update(Msg::AddRow);
    }
    model
}

#[test]
fn every_press_answers() {
    let silent = silent_presses::<Example>([
        ("no rows", with_rows(0)),
        ("one row", with_rows(1)),
        ("three rows", with_rows(3)),
    ]);
    assert!(
        silent.is_empty(),
        "{}",
        silent
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n")
    );
}
