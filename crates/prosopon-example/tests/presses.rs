//! Every press of the example answers, in a page with no rows, one row and several. A task added while the office is
//! out of reach counts at once, and the page says that only it holds the task.

use prosopon_example::added::Added;
use prosopon_example::office::{self, ADDED};
use prosopon_example::{Act, ExampleProgram};
use prosopon_store::run::Run;
use prosopon_store::server::{SERVER, Says};
use viewtree::gap::OFFLINE_UNKEPT;
use viewtree::live::{Heard, Spoken};
use viewtree::page::Msg;
use viewtree::replica::{Holds, Needs};
use viewtree::state::KnownPart;
use viewtree::{Program, silent_presses};

fn opened() -> <ExampleProgram as Program>::Model {
    let store = office::open(Run::from([1; 32]))
        .expect("a store")
        .frame(&viewtree::replica::Needs::everything())
        .expect("a frame");
    let flags = serde_json::json!({"run": Run::from([2; 32]), "actor": "ada", "epoch": 1_800_000_000_000_u64, "store": store, "device": {"type": "Barred"}, "holder": "Office"});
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

#[test]
fn a_task_added_out_of_reach_counts_at_once_and_waits() {
    let heard = |heard| Msg::Store(Spoken::Other(SERVER.to_owned(), heard));
    let mut model = opened();
    let answer = office::open(Run::from([1; 32]))
        .expect("a store")
        .frame(&Needs {
            readings: vec![ADDED.to_owned()],
            holds: Holds::Everything,
        })
        .expect("a frame");
    ExampleProgram::update(&mut model, heard(Heard::Took(Says::Server(answer))));
    ExampleProgram::update(&mut model, heard(Heard::Unreached));
    let before = model.known().expect("running").added.clone();
    assert_eq!(before.value, 2, "the office counts its two tasks");
    let waiting = |added: &KnownPart<Added>| {
        let own = added.own.values().flatten();
        own.filter(|(_, write)| !write.standing.settled()).count()
    };
    assert_eq!(waiting(&before), 0);

    ExampleProgram::update(&mut model, Msg::Act(Act::AddTask));
    let after = &model.known().expect("running").added;
    assert_eq!(after.value, 3);
    assert_eq!(after.at, before.at, "no answer came");
    assert_eq!(waiting(after), 1, "the store has said nothing of it");
    assert!(
        ExampleProgram::view(&model)
            .words()
            .contains(OFFLINE_UNKEPT),
        "the root says so once"
    );
}
