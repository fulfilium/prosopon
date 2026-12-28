# Changelog

- `docs/design-machines.md` §4 names `clocked::port::Tells` as the writer of a newest value across a port, and `docs/threads.md` no longer says that it has still to do so. `docs/threads.md` also says what `away` does with a slow ask, what a program with several writers of a newest value does, and where a join that changes nothing still wakes somebody.
