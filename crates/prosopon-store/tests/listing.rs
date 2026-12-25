//! The list is the library's plan, filtered to the open todos: the plan is read over every entry, so a completed or
//! cancelled member counts toward its group as `prodrome list` counts it.

use std::collections::BTreeMap;

use prodrome::composed::{self, Composed};
use prodrome::event::{
    Bound, Effects, Envelope, Hash, Level, Likelihood, Move, TodoEvent, TodoId, canonical,
    canonical_envelope, mk_cancelled, mk_completed, mk_created, mk_effects_revised, mk_outcome,
    mk_spec_revised, seal_hash,
};
use prodrome::fold;
use prodrome::fpl::{self, Stores as Members, delta_from_hours, instant_of, mk_decay, mk_flat};
use prodrome::genesis::mk_genesis;
use prodrome::group::{ALL_OF, Edge, Group};
use prodrome::groups::{self, Groups, Moves, Plan, Root};
use prodrome::literal::Datetime;
use prodrome::policy::Untrusted;
use prodrome::reference::Todo;
use prodrome::schema::both::Both;
use prodrome::schema::side::Side;
use prodrome::store::{MemoryStore, Replica as _, Sender};
use prodrome::view;
use prodrome_wasm_exports::{Opening, Replica, SideReplica, append};
use proptest::prelude::*;
use proptest::sample::subsequence;
use prosopon_store::address::{Fragment, Pricing};
use prosopon_store::list::{Fetched, Listing, Object, Outcome};
use prosopon_store::names::Cut;
use serde_json::{Value, json};

type Kind = Composed<Todo>;

const SITE: &str = "https://page.example.test/";

/// Whether a todo is open, or how it was closed.
#[derive(Debug, Clone, Copy)]
enum Life {
    Open,
    Completed,
    Cancelled,
}

/// What a todo says of its own worth.
#[derive(Debug, Clone, Copy)]
enum Worth {
    Unsaid,
    /// Decays toward a deadline that has passed at `now`, or has not.
    Due {
        start: u8,
        passed: bool,
    },
    /// Raises the situation of the store.
    Raises,
    /// Raises the situation if done by a deadline, and leaves it at a level of its own once the deadline is missed.
    Stakes {
        passed: bool,
    },
}

/// Todos, and groups of them by index; `root` holds every group and the situation.
#[derive(Debug, Clone)]
struct World {
    todos: Vec<(Life, Worth)>,
    groups: Vec<(Life, Vec<usize>)>,
}

fn life() -> impl Strategy<Value = Life> {
    prop_oneof![
        2 => Just(Life::Open),
        1 => Just(Life::Completed),
        1 => Just(Life::Cancelled),
    ]
}

fn worth() -> impl Strategy<Value = Worth> {
    prop_oneof![
        Just(Worth::Unsaid),
        (0..10u8, any::<bool>()).prop_map(|(start, passed)| Worth::Due { start, passed }),
        Just(Worth::Raises),
        any::<bool>().prop_map(|passed| Worth::Stakes { passed }),
    ]
}

fn world() -> impl Strategy<Value = World> {
    prop::collection::vec((life(), worth()), 1..6).prop_flat_map(|todos| {
        let members = subsequence((0..todos.len()).collect::<Vec<_>>(), 1..=todos.len());
        prop::collection::vec((life(), members), 1..4).prop_map(move |groups| World {
            todos: todos.clone(),
            groups,
        })
    })
}

fn day(day: u32) -> Datetime {
    Datetime::new(2026, 9, day, 9, 0, 0, 0).expect("an instant")
}

fn closed(id: &str, life: Life) -> Option<TodoEvent<Todo>> {
    match life {
        Life::Open => None,
        Life::Completed => Some(mk_completed(id, day(5), "ada", "").expect("completed")),
        Life::Cancelled => Some(mk_cancelled(id, day(5), "ada", "").expect("cancelled")),
    }
}

fn group(id: &str, members: &[String]) -> [TodoEvent<Todo>; 2] {
    let edges = members
        .iter()
        .map(|member| Edge::to(TodoId::new(member.as_str()).expect("an id")))
        .collect();
    let term = Group::new(ALL_OF, edges).expect("a group").term().clone();
    [
        mk_created(id, day(1), "ada", id, "").expect("created"),
        mk_spec_revised(id, day(1), "ada", term, "").expect("a spec"),
    ]
}

fn events(world: &World) -> Vec<TodoEvent<Todo>> {
    let mut events = vec![
        mk_created("s", day(1), "ada", "A situation", "").expect("created"),
        mk_spec_revised("s", day(1), "ada", mk_flat(0.3).expect("a level"), "").expect("a spec"),
    ];
    for (n, (life, worth)) in world.todos.iter().enumerate() {
        let id = format!("t{n}");
        events.push(mk_created(&id, day(1), "ada", &id, "").expect("created"));
        match worth {
            Worth::Unsaid => {}
            Worth::Due { start, passed } => {
                let deadline = instant_of(day(if *passed { 3 } else { 20 }));
                let spec = mk_decay(
                    f64::from(*start) / 10.0,
                    0.05,
                    deadline,
                    delta_from_hours(72.0),
                    None,
                )
                .expect("a decay");
                events.push(mk_spec_revised(&id, day(1), "ada", spec, "").expect("a spec"));
            }
            Worth::Stakes { passed } => {
                let done = Move {
                    bound: Bound::AtLeast { level: Level::ONE },
                    likelihood: Likelihood::CERTAIN,
                };
                let outcome =
                    mk_outcome(done, Level::new(0.1).expect("a level")).expect("an outcome");
                let effects = Effects::Due {
                    deadline: day(if *passed { 3 } else { 20 }),
                    moves: [(TodoId::new("s").expect("an id"), outcome)].into(),
                };
                events.push(mk_effects_revised(&id, day(1), "ada", effects, "").expect("effects"));
            }
            Worth::Raises => {
                let raise = Move {
                    bound: Bound::AtLeast { level: Level::ONE },
                    likelihood: Likelihood::CERTAIN,
                };
                let effects = Effects::Open {
                    moves: [(TodoId::new("s").expect("an id"), raise)].into(),
                };
                events.push(mk_effects_revised(&id, day(1), "ada", effects, "").expect("effects"));
            }
        }
        events.extend(closed(&id, *life));
    }
    let mut under = vec!["s".to_owned()];
    for (n, (life, members)) in world.groups.iter().enumerate() {
        let id = format!("g{n}");
        let members: Vec<String> = members.iter().map(|m| format!("t{m}")).collect();
        events.extend(group(&id, &members));
        events.extend(closed(&id, *life));
        under.push(id);
    }
    events.extend(group("root", &under));
    events
}

/// The genesis and the objects of a store that holds `events`, and the replica that wrote them.
fn store(events: Vec<TodoEvent<Todo>>) -> (Hash, Vec<Value>, Replica<Kind>) {
    let genesis: Envelope<Kind> =
        Envelope::Genesis(mk_genesis("example", &"0".repeat(32)).expect("a genesis"));
    let name = seal_hash(&genesis);
    let print = canonical_envelope(&genesis).into_bytes();
    let memory = MemoryStore::<Kind>::at(composed::vocabulary::<Todo>().expect("a schema"));
    memory
        .receive([name].into(), &|_| Some(print.clone()), Sender::Stranger)
        .expect("begins");
    let mut objects =
        vec![json!({ "hash": name.to_hex(), "text": String::from_utf8(print).expect("text") })];
    let rows = Opening::keeper(&json!(objects).to_string()).expect("rows");
    let mut replica = Replica::<Kind>::composed(rows).expect("a replica");
    for event in events {
        let event: Both<_, prodrome::definitions::Definitions> = Both::of(Side::Left(event));
        let answer: Value =
            serde_json::from_str(&append(&mut replica, &canonical(&event), None).expect("appends"))
                .expect("JSON");
        objects.extend(answer["objects"].as_array().expect("objects").clone());
    }
    (name, objects, replica)
}

/// The price of each open todo, by id, in the library's own plan over every entry: the plan `prodrome list` builds, or
/// the one under `objective`.
fn library(
    replica: Replica<Kind>,
    now: Datetime,
    pricing: &Pricing,
) -> BTreeMap<String, Option<f64>> {
    let replica = SideReplica::of(replica);
    let (_, (nodes, definitions)) = replica.read().expect("a DAG");
    let view::Read { set, entries } =
        view::read_with(nodes, definitions, now, &Untrusted::none(), &Members::new())
            .expect("a reading");
    let instant = fpl::instant_of(now);
    let moves = Moves::of(&entries);
    let home = fold::prodrome_of(entries.first().and_then(|e| e.genesis.as_ref()));
    let plan = match pricing {
        Pricing::Own => match Groups::read(&entries, instant, &set).root(&home) {
            Root::One(root) => Plan::read_with(&entries, &(home, root), instant, &moves, &set),
            Root::Several(_) | Root::Missing => {
                Plan::read_unpriced(&entries, instant, &moves, &set)
            }
        },
        Pricing::Under(objective) => {
            let at = (
                prodrome::fpl::Prodrome::Genesis(objective.genesis),
                objective.id.clone(),
            );
            Plan::read_with(&entries, &at, instant, &moves, &set)
        }
    }
    .expect("a plan");
    entries
        .iter()
        .filter(|e| e.is_open())
        .map(|e| (e.key.as_str().to_owned(), plan.price(&groups::located(e))))
        .collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    #[test]
    fn each_open_todo_has_the_price_of_the_librarys_plan_over_every_entry(
        world in world(),
        under in prop::option::of(any::<prop::sample::Index>()),
    ) {
        let (genesis, objects, replica) = store(events(&world));
        let held = objects
            .iter()
            .map(|o| Object {
                hash: o["hash"].as_str().expect("a name").to_owned(),
                text: o["text"].as_str().expect("a print").to_owned(),
            })
            .collect();
        let objective = under.map_or_else(String::new, |group| {
            format!("&+{}/g{}", genesis.to_hex(), group.index(world.groups.len()))
        });
        let fragment = Fragment::read(SITE, &format!("#/?{SITE}{objective}")).expect("a link");
        let fetched = Outcome::Fetched(Fetched { cut: Cut::Whole, held, missing: Vec::new() });
        let now = day(8);
        let listing = Listing::read(&[&fetched], &fragment.scope, now).expect("a list");
        let listed: BTreeMap<String, Option<f64>> =
            listing.rows.iter().map(|row| (row.todo.id.clone(), row.price)).collect();
        let expected = library(replica, now, &fragment.scope.pricing);
        prop_assert_eq!(listed.keys().collect::<Vec<_>>(), expected.keys().collect::<Vec<_>>());
        for (id, want) in &expected {
            // The order of the entries sums the means in another order, a rounding off.
            match (listed[id], want) {
                (Some(got), Some(want)) => prop_assert!((got - want).abs() < 1e-9, "{}: {} and {}", id, got, want),
                (None, None) => {}
                (got, want) => prop_assert!(false, "{}: {:?} and {:?}", id, got, want),
            }
        }
    }
}
