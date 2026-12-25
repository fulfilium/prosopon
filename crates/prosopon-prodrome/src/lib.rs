//! The Prodrome that this revision of Prosopon is built with, for an application to depend on as `prodrome`.
//! An application renames this package in its `Cargo.toml`, so it names no revision of the Prodrome:
//!
//! ```toml
//! prodrome = { package = "prosopon-prodrome", git = "https://github.com/fulfilium/prosopon", rev = "..." }
//! ```
#![forbid(unsafe_code)]

pub use prodrome::*;
