# Changelog

- `typeset-full-wasm` built on x86_64 could come out empty (413 bytes), so that Typst did nothing on the pages that took it from the public cache, the source field's page among them. Its build keeps crane's empty manifest, and cargo took the empty crate of the dependency layer for the real source, depending on the order in which the file system lists the files. Builds over the layers now give their sources a new time, and the full typesetter is run when it is built, so that one which does not typeset is not an output.
