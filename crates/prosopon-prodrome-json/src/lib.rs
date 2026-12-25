//! The Prodrome's JSON reader that this revision of Prosopon is built with, for an application to depend on as `prodrome_json`.
//! An application renames this package in its `Cargo.toml`, so it names no revision of the Prodrome:
//!
//! ```toml
//! prodrome_json = { package = "prosopon-prodrome-json", git = "https://github.com/fulfilium/prosopon", rev = "..." }
//! ```
#![forbid(unsafe_code)]

pub use prodrome_json::*;
