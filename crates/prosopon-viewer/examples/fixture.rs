//! Writes the fixture stores of the tests, `noted/`, `rooted/`, `unrooted/`, `tampered/`, `east/` and `west/`, into the directory named by the
//! argument, so the browser scene serves the stores the Rust scene reads (`tests/support/fixture.rs`). `pair.json` holds the geneses
//! of `east` and `west`, which a nonce makes new at each write and which the scene names an objective by. `long/` is a list of
//! `LONG` rows, which only the measure reads, so the tests do not write it.

#[path = "../tests/support/fixture.rs"]
mod fixture;

use prodrome::literal::ProdromeError;

/// The rows of `long/`.
const LONG: usize = 300;

/// The texts of the open todos of `rooted`, which the rows of `long/` take in turn.
const TEXTS: [&str; 5] = [
    "Compile the core",
    "Fix the lints",
    "Draft the guide",
    "Triage the open issues",
    "Water the plants",
];

/// A list of `LONG` todos made as those of `rooted` are, in one group per text under one root.
fn write_long(dir: &std::path::Path) -> Result<(), ProdromeError> {
    let mut events = Vec::new();
    let mut groups = Vec::new();
    for (g, text) in TEXTS.iter().enumerate() {
        let members: Vec<String> = (g..LONG)
            .step_by(TEXTS.len())
            .map(|i| format!("todo-{i}"))
            .collect();
        for (i, id) in (g..LONG).step_by(TEXTS.len()).zip(&members) {
            let start = f64::from(u8::try_from(i % 10).unwrap_or(0)) / 10.0;
            let due = 1 + u32::try_from(i % 30).unwrap_or(0);
            events.extend(fixture::created(id, &format!("{text} {i}"), start, due)?);
        }
        let group = format!("group-{g}");
        let ids: Vec<&str> = members.iter().map(String::as_str).collect();
        events.extend(fixture::group(&group, text, &ids)?);
        groups.push(group);
    }
    let ids: Vec<&str> = groups.iter().map(String::as_str).collect();
    events.extend(fixture::group("all", "Ship the first release", &ids)?);
    fixture::write(dir, "fixture-long", events)
}

fn usage() -> ! {
    eprintln!("usage: fixture <directory> [--long]");
    std::process::exit(64);
}

fn main() {
    let mut args = std::env::args_os().skip(1);
    let (Some(dir), rest) = (args.next(), args.next()) else {
        usage();
    };
    let long = match rest {
        None => false,
        Some(word) if word == "--long" => true,
        Some(_) => usage(),
    };
    let dir = std::path::Path::new(&dir);
    let written = fixture::write_all(dir)
        .and_then(|pair| {
            if long {
                write_long(&dir.join("long"))?;
            }
            Ok(pair)
        })
        .map_err(|e| e.to_string())
        .and_then(|pair| {
            let geneses =
                serde_json::json!({"east": pair.east.to_hex(), "west": pair.west.to_hex()});
            std::fs::write(dir.join("pair.json"), geneses.to_string()).map_err(|e| e.to_string())
        });
    if let Err(e) = written {
        eprintln!("fixture: {e}");
        std::process::exit(1);
    }
}
