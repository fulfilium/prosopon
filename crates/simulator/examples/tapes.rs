//! Prints the runs that `web/e2e/tape.test.ts` plays again in the browser, as JSON.

use std::collections::BTreeMap;

use serde::Serialize;
use simulator::prelude::*;
use simulator::{Line, Move, Parcel, System};

#[path = "../tests/worlds/keys.rs"]
mod keys;
#[allow(dead_code)]
#[path = "../tests/worlds/letters.rs"]
mod letters;

use letters::Who::{self, Ada, AdaToo, Bo};
use letters::{Relay, Write};

/// A move, and all that the browser must show after it.
#[derive(Serialize)]
struct Step {
    happens: Move<Who, Write>,
    /// The time after the move.
    now: i64,
    /// What happened at each place that heard of the move.
    lines: BTreeMap<Who, Vec<Line>>,
    on_their_way: Vec<Parcel<Who>>,
}

struct Tape {
    system: System<Relay>,
    steps: Vec<Step>,
}

impl Tape {
    fn new() -> Self {
        Self {
            system: System::new(Relay),
            steps: Vec::new(),
        }
    }

    fn then(mut self, moves: impl IntoIterator<Item = Move<Who, Write>>) -> Self {
        for happens in moves {
            let before = [Ada, AdaToo, Bo].map(|who| (who, self.system.log(who).len()));
            self.system = self.system.run([happens.clone()]);
            // The device answers within the move. The browser's test answers when the lines say so.
            while let Some(write) = self.write() {
                self.system = self.system.run([Arrive(write)]);
            }
            let lines = before
                .into_iter()
                .map(|(who, heard)| (who, self.system.log(who)[heard..].to_vec()))
                .filter(|(_, lines)| !lines.is_empty())
                .collect();
            self.steps.push(Step {
                happens,
                now: self.system.now(),
                lines,
                on_their_way: self.system.on_their_way().collect(),
            });
        }
        self
    }

    /// Everything arrives that is on its way, and all that is sent because of it.
    fn all_arrives(mut self) -> Self {
        while let Some(parcel) = self.next() {
            self = self.then([Arrive(parcel)]);
        }
        self
    }

    fn write(&self) -> Option<Parcel<Who>> {
        let mut parcels = self.system.on_their_way();
        parcels.find(|parcel| matches!(parcel, Keep(_)))
    }

    fn next(&self) -> Option<Parcel<Who>> {
        self.system.on_their_way().next()
    }
}

fn main() {
    let storage = Tape::new()
        .then([Open(Ada), Open(AdaToo)])
        .all_arrives()
        .then([Act(Ada, Write("Hi"))])
        .all_arrives()
        .then([Device(Ada, Unkept(NoRoom)), Act(Ada, Write("Tea?"))])
        .all_arrives()
        .then([Open(Ada)])
        .all_arrives();

    let met = || {
        Tape::new()
            .then([Open(Ada)])
            .all_arrives()
            .then([Open(Bo)])
            .all_arrives()
    };
    let stream = met()
        .then([
            Act(Ada, Write("Hi")),
            Arrive(Request(Ada, 0)),
            Lose(Frame(Bo)),
        ])
        .all_arrives()
        .then([Cut(Bo), Act(Ada, Write("Tea?"))])
        .all_arrives()
        .then([Back(Bo)])
        .all_arrives();
    let post = met()
        .then([
            Act(Ada, Write("Hi")),
            Lose(Request(Ada, 0)),
            Wait(4_999),
            Wait(1),
            Arrive(Request(Ada, 0)),
            Lose(Answer(Ada, 0)),
            Wait(5_000),
        ])
        .all_arrives()
        .then([Act(Ada, Write("Tea?")), Cut(Ada), Wait(5_000), Back(Ada)])
        .all_arrives();
    let twice = met()
        .then([
            Act(Ada, Write("Hi")),
            Again(Request(Ada, 0)),
            Again(Frame(Bo)),
        ])
        .all_arrives()
        .then([Act(Ada, Write("Tea?")), Close(Ada)])
        .all_arrives()
        .then([Open(Ada)])
        .all_arrives();
    let full = Tape::new()
        .then([Device(Ada, Unkept(NoRoom)), Open(Ada)])
        .all_arrives()
        .then([Act(Ada, Write("Hi"))])
        .all_arrives()
        .then([Wait(5_000)])
        .all_arrives();

    let tapes = BTreeMap::from([
        ("a device that keeps, and then has no room", storage.steps),
        ("a stream that drops", stream.steps),
        ("a post that fails", post.steps),
        (
            "a letter that comes twice, and a page that closes",
            twice.steps,
        ),
        ("a device that is full before its first page", full.steps),
    ]);
    println!(
        "{}",
        serde_json::to_string(&tapes).expect("a tape prints as JSON")
    );
}
