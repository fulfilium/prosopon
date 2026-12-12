//! What one store may cost the visitor, as the library's old viewer bounds it (`viewer/src/fetch.ts`, `BOUNDS`).
//! The page's host bounds the bytes of one body as they arrive (`web/src/viewer/main.ts`); this program bounds how
//! many objects it asks for, how many at once, how many bytes it keeps, and how long it waits.

/// The most objects of one store.
pub const OBJECTS: usize = 20_000;

/// The most bytes of objects of one store.
pub const STORE_BYTES: usize = 64 << 20;

/// The most requests to one store's host at once; each store of a link has as many.
pub const AT_ONCE: usize = 16;

/// The longest the page waits for the stores of a link, their listings and their objects, in milliseconds.
pub const DEADLINE_MS: u32 = 60_000;
