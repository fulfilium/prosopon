//! Writes the fixture stores of the tests, `rooted/`, `unrooted/` and `tampered/`, into the directory named by the argument, so the
//! browser scene serves the stores the Rust scene reads (`tests/support/fixture.rs`).

#[path = "../tests/support/fixture.rs"]
mod fixture;

fn main() {
    let Some(dir) = std::env::args_os().nth(1) else {
        eprintln!("usage: fixture <directory>");
        std::process::exit(64);
    };
    if let Err(e) = fixture::write_all(std::path::Path::new(&dir)) {
        eprintln!("fixture: {e}");
        std::process::exit(1);
    }
}
