# Changelog

- `clocked`: a queue whose writer is in another memory, as a page and its audio thread are: the writer holds `Sends<T, N>`, sends bytes on a `Permission`, and hears `Write::popped`; `Crosses` is a value as bytes. `Read::pop_if` takes a queue's next value only when it is due, and `Runner::tick` gives one tick to a driver that another program steps. `docs/design-machines.md` §14 says how a page and a sound meet.
