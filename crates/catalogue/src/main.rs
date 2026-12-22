//! Writes `CATALOGUE.md` at the repository root: every public item of the library's crates, one line each.
//!
//! `catalogue` writes the file; `catalogue --check` fails when the checked-in file differs from what the sources give.

mod catalogue;
mod evidence;
mod tree;

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::{env, fs};

const COMMAND: &str = "cargo run -p catalogue";

fn main() -> ExitCode {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let check = env::args().nth(1).as_deref() == Some("--check");
    match run(&root, check) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("catalogue: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run(root: &Path, check: bool) -> Result<(), String> {
    let text = catalogue::render(root)?;
    let file: PathBuf = root.join("CATALOGUE.md");
    if check {
        let current = fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        if current != text {
            return Err(format!(
                "CATALOGUE.md is stale: a public item changed and the file was not regenerated. Run `{COMMAND}` and commit the result."
            ));
        }
        Ok(())
    } else {
        fs::write(&file, text).map_err(|e| format!("{}: {e}", file.display()))
    }
}
