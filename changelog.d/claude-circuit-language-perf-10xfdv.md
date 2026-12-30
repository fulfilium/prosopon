# Changelog

- A compiled circuit skips a side of an `if` that no place needs, also in a definition that is called at many places. Before, such a call worked out both sides for each place, so a hammer at rest cost as much as one on its string.
- A compiled circuit adds up a `sum` in the loop that works out its places, when each run is whole eights. With the skipped sides, 88 hammers on 10,344 partials take 1.6 times the time of the Rust at rest, where they took 3, and 0.45 times with all hammers on their strings, where they took 0.58.
