//! What `load` refuses: each thing that the types of a kept desktop leave open.

use serde_json::{Value, json};
use tiles::{Desktop, Saved, Unfit, load};

use super::page::Pg;

fn window(rank: u8) -> Value {
    json!({ "Window": rank })
}

fn split(first: &Value, second: &Value) -> Value {
    json!({ "Split": { "first": first, "line": "Free", "second": second } })
}

/// The todo and, beside it, the letter: what a test changes one thing of.
fn two() -> Value {
    json!({
        "here": { "at": "/letter/m1", "above": 0 },
        "left": [{ "at": "/todo/0?at=noon&by=a_b.c-d", "above": 1 }],
        "tree": split(&window(1), &window(0)),
        "points": [{ "to": "/todo/0?at=noon&by=a_b.c-d", "last": "InChild" }],
        "habits": [],
    })
}

fn loads(kept: Value) -> Result<Desktop<Pg>, Unfit> {
    load(serde_json::from_value::<Saved<Pg>>(kept).expect("it has the form"))
}

fn with(at: &str, value: Value) -> Result<Desktop<Pg>, Unfit> {
    let mut kept = two();
    kept[at] = value;
    loads(kept)
}

#[test]
fn a_desktop_that_is_none_is_refused_with_the_reason() {
    assert!(loads(two()).is_ok());
    for tree in [
        window(0),
        split(&window(0), &window(0)),
        split(&window(1), &window(2)),
        split(&two()["tree"], &window(1)),
    ] {
        assert_eq!(with("tree", tree), Err(Unfit::Order));
    }
    let here = json!({ "at": "/letter/m1", "above": 2 });
    assert_eq!(with("here", here), Err(Unfit::Above));
    let here = json!({ "at": "/todos", "above": 0 });
    assert_eq!(with("here", here), Err(Unfit::Twice));

    let child = |last: &str| json!({ "to": "/todo/0?at=noon&by=a_b.c-d", "last": last });
    let other = json!({ "to": "/todo/1?at=noon&by=a_b.c-d", "last": "InChild" });
    for points in [
        json!([]),
        json!([other]),
        json!([child("InList")]),
        json!([child("InChild"), other]),
        json!([child("InChild"), { "to": "/todos", "last": "InList" }]),
    ] {
        assert_eq!(with("points", points), Err(Unfit::Points));
    }
    let habit =
        |line: Value| json!({ "axis": "Down", "first": "Todos", "second": "Todo", "line": line });
    assert!(with("habits", json!([habit(json!("End"))])).is_ok());
    let habits = json!([habit(json!("End")), habit(json!({ "Put": 9 }))]);
    assert_eq!(with("habits", habits), Err(Unfit::Habits));
}

#[test]
fn more_windows_than_a_desktop_may_have_are_refused() {
    let many = |count: u8| {
        let letter = |n: u8| json!({ "at": format!("/letter/m{n}"), "above": 0 });
        let tree = (1..count).fold(window(0), |tree, k| split(&tree, &window(k)));
        loads(json!({
            "here": letter(0),
            "left": (1..count).map(letter).collect::<Vec<_>>(),
            "tree": tree,
            "points": [],
            "habits": [],
        }))
    };
    assert!(many(32).is_ok());
    assert_eq!(many(33), Err(Unfit::Crowded));
}

#[test]
fn a_desktop_of_the_old_form_is_no_desktop() {
    let old = json!({ "tree": { "Pane": {} }, "focus": 0, "left": [], "habits": [] });
    assert!(serde_json::from_value::<Saved<Pg>>(old).is_err());
    let mut end = two();
    end["tree"]["Split"]["line"] = json!({ "Put": 0 });
    assert!(serde_json::from_value::<Saved<Pg>>(end).is_err());
}
