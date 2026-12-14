//! Writes the fixture stores of the tests, `rooted/`, `unrooted/`, `tampered/`, `east/` and `west/`, into the directory named by the
//! argument, so the browser scene serves the stores the Rust scene reads (`tests/support/fixture.rs`). `pair.json` holds the geneses
//! of `east` and `west`, which a nonce makes new at each write and which the scene names an objective by.

#[path = "../tests/support/fixture.rs"]
mod fixture;

fn main() {
    let Some(dir) = std::env::args_os().nth(1) else {
        eprintln!("usage: fixture <directory>");
        std::process::exit(64);
    };
    let dir = std::path::Path::new(&dir);
    let written = fixture::write_all(dir)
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
