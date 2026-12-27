# Changelog

- `#[derive(Part)]` with `every_tick` takes `input(name: T)` and `out = |a, b| -> T { .. }` on the struct and `#[part(from(..))]` on each field, so that the parts of one struct hear each other and the step is written for you.
- `clocked::Machine::wiring` describes a machine: its parts by name, who hears whom, on which clock, and how late. A machine written by hand needs nothing, unless it holds a `Prev` or a `DelayLine`, whose delay it then says there. `clocked::laws::delay_is_as_described` checks a description against what the machine does.
- `clocked::Arrivals` puts a queue before a machine that takes what is due at a tick as a slice, and the reading end of a queue, `Read<C, Queue<T, N>>`, is a machine.
