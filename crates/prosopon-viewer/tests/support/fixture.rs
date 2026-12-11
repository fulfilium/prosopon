//! The fixture stores, written with the library as it writes any store: synthetic ids, people and text.
//!
//! - `rooted`: the group `plan` holds the groups `build` and `docs` and the todo `triage`; `build` holds
//!   `compile` and `lint`, `docs` holds `guide` and `lint` (a todo may be in two groups). `release` is
//!   completed. `errands` is open and in no group, so it has the price 1.
//! - `unrooted`: two open todos and no group, so the store has no one root.
//!
//! - `tampered`: `rooted` with the print that says "Water the plants" changed to say "Water the lawn", under
//!   its old name, so its bytes no longer hash to it.
//!
//! The files are `objects/<name>.py` and `index.json`, which `prodrome manifest` writes.

use std::fs;
use std::path::Path;

use prodrome::composed::{self, Composed};
use prodrome::event::{TodoEvent, TodoId, mk_completed, mk_created, mk_spec_revised};
use prodrome::fpl::{delta_from_hours, instant_of, mk_decay};
use prodrome::group::{ALL_OF, Edge, Group};
use prodrome::literal::{Datetime, ProdromeError};
use prodrome::policy::Untrusted;
use prodrome::reference::Todo;
use prodrome::schema::both::Both;
use prodrome::schema::side::Side;
use prodrome::store::EventStore;

type Event = Both<TodoEvent<Todo>, prodrome::definitions::Definitions>;

fn at(day: u32, hour: u32) -> Result<Datetime, ProdromeError> {
    Datetime::new(2026, 9, day, hour, 0, 0, 0)
}

fn todo(event: TodoEvent<Todo>) -> Event {
    Both::of(Side::Left(event))
}

/// A todo that decays toward its deadline `due`, in September 2099, from the level `start`.
fn created(id: &str, text: &str, start: f64, due: u32) -> Result<Vec<Event>, ProdromeError> {
    let deadline = instant_of(Datetime::new(2099, 9, due, 17, 0, 0, 0)?);
    Ok(vec![
        todo(mk_created(id, at(1, 9)?, "ada", text, "")?),
        todo(mk_spec_revised(
            id,
            at(1, 9)?,
            "ada",
            mk_decay(start, 0.05, deadline, delta_from_hours(72.0), None)?,
            "",
        )?),
    ])
}

fn group(id: &str, text: &str, members: &[&str]) -> Result<Vec<Event>, ProdromeError> {
    let edges = members
        .iter()
        .map(|member| TodoId::new(*member).map(Edge::to))
        .collect::<Result<Vec<_>, _>>()?;
    let group = Group::new(ALL_OF, edges).map_err(|e| ProdromeError::Store(e.0))?;
    Ok(vec![
        todo(mk_created(id, at(1, 9)?, "ada", text, "")?),
        todo(mk_spec_revised(
            id,
            at(1, 9)?,
            "ada",
            group.term().clone(),
            "",
        )?),
    ])
}

fn write(dir: &Path, label: &str, events: Vec<Event>) -> Result<(), ProdromeError> {
    let store = EventStore::<Composed<Todo>, _>::at(
        dir,
        Untrusted::none(),
        composed::vocabulary::<Todo>().map_err(|c| ProdromeError::Store(c.to_string()))?,
    );
    store.init(label)?;
    for event in events {
        store.append(event)?;
    }
    let mut names: Vec<String> = fs::read_dir(dir.join("objects"))
        .map_err(|e| ProdromeError::Store(e.to_string()))?
        .filter_map(|file| file.ok()?.path().file_stem()?.to_str().map(str::to_owned))
        .collect();
    names.sort();
    fs::write(
        dir.join("index.json"),
        serde_json::to_string(&names).map_err(|e| ProdromeError::Store(e.to_string()))?,
    )
    .map_err(|e| ProdromeError::Store(e.to_string()))
}

fn io(e: &std::io::Error) -> ProdromeError {
    ProdromeError::Store(e.to_string())
}

/// Copies `from`'s files to `to`, with the one print that says `old` saying `new` instead and keeping its name.
fn tampered(from: &Path, to: &Path, old: &str, new: &str) -> Result<(), ProdromeError> {
    fs::create_dir_all(to.join("objects")).map_err(|e| io(&e))?;
    fs::copy(from.join("index.json"), to.join("index.json")).map_err(|e| io(&e))?;
    for file in fs::read_dir(from.join("objects")).map_err(|e| io(&e))? {
        let file = file.map_err(|e| io(&e))?;
        let print = fs::read_to_string(file.path()).map_err(|e| io(&e))?;
        fs::write(
            to.join("objects").join(file.file_name()),
            print.replace(old, new),
        )
        .map_err(|e| io(&e))?;
    }
    Ok(())
}

/// Writes `rooted/`, `unrooted/` and `tampered/` under `dir`.
pub fn write_all(dir: &Path) -> Result<(), ProdromeError> {
    let mut rooted = Vec::new();
    rooted.extend(group(
        "plan",
        "Ship the first release",
        &["build", "docs", "triage"],
    )?);
    rooted.extend(group("build", "Build it", &["compile", "lint"])?);
    rooted.extend(group("docs", "Write it down", &["guide", "lint"])?);
    rooted.extend(created("compile", "Compile the core", 0.9, 20)?);
    rooted.extend(created("lint", "Fix the lints", 0.6, 25)?);
    rooted.extend(created("guide", "Draft the guide", 0.7, 30)?);
    rooted.extend(created("triage", "Triage the open issues", 0.8, 18)?);
    rooted.extend(created("errands", "Water the plants", 0.5, 16)?);
    rooted.extend(created("release", "Tag the previous release", 0.9, 10)?);
    rooted.push(todo(mk_completed("release", at(5, 9)?, "ada", "")?));
    write(&dir.join("rooted"), "fixture-rooted", rooted)?;
    tampered(
        &dir.join("rooted"),
        &dir.join("tampered"),
        "Water the plants",
        "Water the lawn",
    )?;

    let mut unrooted = Vec::new();
    unrooted.extend(created("alpha", "Read the first report", 0.9, 20)?);
    unrooted.extend(created("beta", "Reply to the second", 0.6, 25)?);
    write(&dir.join("unrooted"), "fixture-unrooted", unrooted)
}
