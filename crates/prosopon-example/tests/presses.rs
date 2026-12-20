//! Every press of the example answers, in a page with no rows, one row and several.

use prosopon_example::office::Office;
use prosopon_example::{Act, ExampleProgram};
use viewtree::page::Msg;
use viewtree::{Program, silent_presses};

fn opened() -> <ExampleProgram as Program>::Model {
    let objects = Office::open().expect("a store").frame().objects;
    let flags =
        serde_json::json!({"actor": "ada", "epoch": 1_800_000_000_000_u64, "objects": objects});
    ExampleProgram::init(prodrome_json::from_str(&flags.to_string()).expect("flags")).0
}

fn with_rows(rows: usize) -> <ExampleProgram as Program>::Model {
    let mut model = opened();
    for _ in 0..rows {
        ExampleProgram::update(&mut model, Msg::Act(Act::AddRow));
    }
    model
}

#[test]
fn every_press_answers() {
    let silent = silent_presses::<ExampleProgram>([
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
