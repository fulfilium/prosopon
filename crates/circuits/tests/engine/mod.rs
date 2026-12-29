//! A compiled circuit in an engine, for the tests.

use wasmi::{Engine, Instance, Linker, Memory, Module, Store};

use super::Compiled;

pub struct Plays<'a> {
    compiled: &'a Compiled,
    store: Store<()>,
    instance: Instance,
    memory: Memory,
}

impl<'a> Plays<'a> {
    pub fn new(compiled: &'a Compiled) -> Self {
        let engine = Engine::default();
        let module = Module::new(&engine, &compiled.bytes).expect("the module is valid");
        let mut store = Store::new(&engine, ());
        let instance = Linker::new(&engine)
            .instantiate_and_start(&mut store, &module)
            .expect("the module needs nothing");
        let memory = instance.get_memory(&store, "memory").expect("exported");
        Plays {
            compiled,
            store,
            instance,
            memory,
        }
    }

    /// The outputs of a block of ticks of the clock with this number, whose inputs are these.
    pub fn block(&mut self, clock: usize, inputs: &[u8], ticks: usize) -> Vec<u8> {
        let size = self.compiled.clocks[clock].outputs.size * ticks;
        let input = self.compiled.state.len();
        let output = (input + inputs.len()).next_multiple_of(16);
        let more = (output + size).saturating_sub(self.memory.data_size(&self.store));
        let pages = u64::try_from(more.div_ceil(1 << 16)).expect("a size");
        self.memory
            .grow(&mut self.store, pages)
            .expect("there is more");
        self.memory.data_mut(&mut self.store)[input..][..inputs.len()].copy_from_slice(inputs);
        let whole = |size| i32::try_from(size).expect("a size");
        self.instance
            .get_typed_func::<(i32, i32, i32), ()>(&self.store, &clock.to_string())
            .expect("exported")
            .call(&mut self.store, (whole(input), whole(output), whole(ticks)))
            .expect("nothing in it traps");
        self.memory.data(&self.store)[output..][..size].to_vec()
    }

    /// The state, to read it or to set it.
    pub fn state(&mut self) -> &mut [u8] {
        &mut self.memory.data_mut(&mut self.store)[..self.compiled.state.len()]
    }
}
