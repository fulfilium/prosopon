//! Prints the catalogue to standard output: the public items of the library's crates, one line each. With the name of a
//! crate, prints that crate alone with every signature. Sizes and messages go to standard error, and a broken rule fails
//! the run.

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
    let mut arguments = std::env::args().skip(1);
    let only = arguments.next();
    if let Some(extra) = arguments.next() {
        return Err(format!("`{extra}`: name one crate or none"));
    }
    let text = catalogue::render(root, only.as_deref())?;
    std::io::stdout()
        .write_all(text.as_bytes())
        .map_err(|e| format!("standard output: {e}"))
}
