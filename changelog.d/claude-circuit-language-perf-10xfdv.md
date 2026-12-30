# Changelog

- A compiled circuit skips a side of an `if` that no place needs, also in a definition that is called at many places. Before, such a call worked out both sides for each place, so a hammer at rest cost as much as one on its string.
