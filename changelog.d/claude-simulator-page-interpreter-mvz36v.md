# Changelog

- `simulator` runs whole systems in a plain test: programs of `Effect`, `Sub` and `Input` on their devices, a server that you give as a `World`, the network between them and the time. A schedule is a list of `Move`s and `System::run` is a fold over it. What the server does by itself is a move too. `laws::replays`, `laws::converges` and `laws::keeps` (no page loses what any page knew) are what a test asks of any schedule, and `schedules` makes schedules for a property test, which prints a shrunk one that fails, to be pasted into a test that uses `simulator::prelude`.
- `Input`, `Reply` and the types inside them are written as JSON too, in the form in which they are read.
- `viewtree::host::Host` can be driven from Rust: `told`, `listeners`, `model` and `sent` give what the browser host reads as text, and take a message of the program's own.
- The browser plays what the simulator ran: `web/e2e/tape.test.ts` takes the five runs that `crates/simulator/examples/tapes.rs` prints, and after each of their moves each program was told the same and has asked for the same.
- `simulator` runs a page of `viewtree::page` too. The device is one holder. Where a letter to another holder goes, and where that holder's letters come from, is `World::mail`. A program whose sources are a sum says with `Listening` which are the page's.
- `Line` is written as JSON too.
