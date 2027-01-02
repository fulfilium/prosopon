//! A compiled circuit in an engine, for the tests.

use std::ops::Range;

use wasmi::{Engine, Instance, Linker, Memory, Module, Store};

use super::{Compiled, Faces, Set};

pub struct Plays<'a, S: Set, F: Faces<S>> {
    compiled: &'a Compiled<S, F>,
    module: Module,
    store: Store<()>,
    instance: Instance,
    memory: Memory,
}

impl<'a, S: Set, F: Faces<S>> Plays<'a, S, F> {
    pub fn new(compiled: &'a Compiled<S, F>) -> Self {
        let module = Module::new(&Engine::default(), &compiled.bytes);
        Self::instance(compiled, module.expect("the module is valid"))
    }

    fn instance(compiled: &'a Compiled<S, F>, module: Module) -> Self {
        let mut store = Store::new(module.engine(), ());
        let instance = Linker::new(module.engine())
            .instantiate_and_start(&mut store, &module)
            .expect("the module needs nothing");
        let memory = instance.get_memory(&store, "memory").expect("exported");
        Plays {
            compiled,
            module,
            store,
            instance,
            memory,
        }
    }

    /// A new instance of this module, which is not translated again.
    pub fn fresh(&self) -> Self {
        Self::instance(self.compiled, self.module.clone())
    }

    /// A fresh instance that has been given the state of this one.
    pub fn moved(&self) -> Self {
        let mut fresh = self.fresh();
        let state = 0..self.compiled.state.len();
        fresh.take(&[(state.clone(), state)], self.state());
        fresh
    }

    /// A module that has not played yet takes the rows of a [`Change`](circuits::Change) from this state of the old one.
    pub fn take(&mut self, rows: &[(Range<usize>, Range<usize>)], old: &[u8]) {
        let memory = self.memory.data_mut(&mut self.store);
        for (from, to) in rows {
            memory[to.clone()].copy_from_slice(&old[from.clone()]);
        }
    }

    pub fn state(&self) -> &[u8] {
        &self.memory.data(&self.store)[..self.compiled.state.len()]
    }

    /// The outputs of a block of ticks of the clock with this number, whose inputs are these.
    pub fn block(&mut self, clock: usize, inputs: &[u8], ticks: usize) -> Vec<u8> {
        let size = self.compiled.clocks[clock].outputs.size * ticks;
        let input = self.compiled.free;
        let output = (input + inputs.len()).next_multiple_of(16);
        let more = (output + size).saturating_sub(self.memory.data_size(&self.store));
        let pages = u64::try_from(more.div_ceil(1 << 16)).expect("a size");
        let grown = self.memory.grow(&mut self.store, pages);
        grown.expect("there is more");
        self.memory.data_mut(&mut self.store)[input..][..inputs.len()].copy_from_slice(inputs);
        let whole = |size| i32::try_from(size).expect("a size");
        let block = self
            .instance
            .get_typed_func::<(i32, i32, i32), ()>(&self.store, &clock.to_string());
        let taken = block
            .expect("exported")
            .call(&mut self.store, (whole(input), whole(output), whole(ticks)));
        taken.expect("nothing in it traps");
        self.memory.data(&self.store)[output..][..size].to_vec()
    }
}
