# Changelog

- A circuit takes the place of another while it runs. `old.becomes(&new, signals)` is a `circuits::Change`, where `signals` is a map from each layer that has another equation in `new` to the layer of `old` that it was. `Change::run` goes on from a run of the old circuit, and `Change::rows` says which bytes of the state of the old compiled module go into that of the new one. A delay of a changed signal has at the first tick what the old equation gave, and everything that the change does not touch gives the bits that it would have given.
- Breaking: `Circuit::replace` takes the change of a definition and gives the change of the circuit that calls it. Write `circuit.replace(&old.becomes(&new, [].into())).circuit()` for `circuit.replace(&old, &new)`.
