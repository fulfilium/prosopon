//! Writes the TypeScript of the contract into the directory named, one file for each crate that declares a part of it, and
//! beside it `components.css`, the style sheet of the parts.
#![forbid(unsafe_code)]

use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut arguments = std::env::args_os().skip(1);
    let (Some(dir), None) = (arguments.next().map(PathBuf::from), arguments.next()) else {
        eprintln!("usage: wire <dir>");
        return ExitCode::from(64);
    };
    let files = [
        ("viewtree.ts", viewtree::contract::typescript()),
        ("prosopon.ts", prosopon::contract::typescript()),
        ("components.css", components::stylesheet::components_css()),
        ("components.ts", components::contract::typescript()),
        ("sourcefield.ts", sourcefield::contract::typescript()),
        ("tileshost.ts", tileshost::contract::typescript()),
        ("slides.ts", prosopon_slides::contract::typescript()),
    ];
    let written = std::fs::create_dir_all(&dir).and_then(|()| {
        files
            .iter()
            .try_for_each(|(name, text)| std::fs::write(dir.join(name), text))
    });
    match written {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("wire: {}: {e}", dir.display());
            ExitCode::FAILURE
        }
    }
}
