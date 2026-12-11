//! What one store may cost the visitor, as the library's old viewer bounds it (`viewer/src/fetch.ts`, `BOUNDS`).
//! The page's host bounds the bytes of one body as they arrive (`web/src/viewer/main.ts`); this program bounds what it
//! asks for.

/// The most objects of one store.
pub const OBJECTS: usize = 20_000;
