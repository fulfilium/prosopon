# Changelog

- A circuit of `circuits` calls a definition at each of many places. `Sheet::call_each` takes a circuit whose inputs and outputs have one place each, and signals of `N` places; each place has a state of its own, and the call has the run of `N` calls that are written by hand. The compiler works out rows of more than eight places in one loop, so the module does not grow with `N`.
- Breaking: the module of a circuit keeps rows of its own after its state, so the blocks of a caller begin at `Compiled::free` of `circuits`. Write `compiled.free` for `compiled.state.len()` where you place the first block.
- Breaking: a row of more than eight places has whole groups of eight places, in a `Record` of `circuits` and in the state of its module. Take the address of each row from `Record::rows` and `Compiled::kept`, and the length of a record from `Record::size`; begin with a new state where you kept one of such a row.
- Breaking: `Code::nth` and `Code::places` of `circuits` are gone, because an operation may hear more places than fit into local variables. Write `code.all(part, nothing, join)` in the `Coded` of an operation that hears all places of a part.
