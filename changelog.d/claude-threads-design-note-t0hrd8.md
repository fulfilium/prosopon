# Changelog

- A design note, `docs/threads.md`, says what a program means whose parts run on several threads, where it may be cut, and which one crossing was missing: the newest value for a reader in another memory.
- `clocked::port::Tells` is the writer of a newest value for a reader in another memory: one letter on its way, then the newest value. The reader answers with the letter's number (`Versioned`). `clocked::laws::every_order` plays every order of a few turns for a test.
- Breaking: the source field's `Ask::Compile` has a number `at`, and `Answer::Compiled` has the same `at` in the place of `source`. A page that uses `sourcework.serve` changes nothing. In a worker of your own, answer `{ type: "Compiled", at: ask.at, spans, compiled }`.
- The source field does not compile a text again when that text is the last one the worker answered, and does not compile the empty text it begins with. A text that was refused, also because the worker stopped, is tried again once another text was answered between.
