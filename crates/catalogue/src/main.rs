//! Writes `CATALOGUE.md` at the repository root: every public item of the library's crates, one line each.
//!
//! `catalogue` writes the file; `catalogue --check` fails when the checked-in file differs from what the sources give.

mod catalogue;
mod evidence;
mod tree;

use std::io::Write as _;
use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    match run(&root) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("catalogue: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run(root: &Path) -> Result<(), String> {
    let text = catalogue::render(root)?;
    std::io::stdout()
        .write_all(text.as_bytes())
        .map_err(|e| format!("standard output: {e}"))
}
