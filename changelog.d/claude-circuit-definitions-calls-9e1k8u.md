# Changelog

- A circuit of `circuits` holds definitions and calls them. `define("power", (("x", "y"), "out"), (x, y), |_, (x, y)| …)` in the body of a function of Rust makes the function a definition, and it is called as before; `Sheet::call` calls a finished circuit. The text writes each definition once, each call has a state of its own, `Circuit::written_out` is the circuit with the equations at each call, and `Circuit::replace` puts one definition in the place of another at each call.
- Breaking: `Circuit::same` of `circuits` answers with a `Same`, which has the two circuits written out beside the layers, because a layer belongs to one of these. Write `old.same(&new).layers` for the map, and look its layers up in the `old` and `new` of the answer.
- Breaking: `Node::parts` of `circuits` is gone, because the part of an output of a call is known to the circuit alone. Write `circuit.parts(id)` for `circuit.layer(id).parts()`.
- Breaking: `Run` of `circuits` has no lifetime, because it holds the circuit written out. Write `Run<S, F>` for `Run<'_, S, F>`.
