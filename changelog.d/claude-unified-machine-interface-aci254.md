# Changelog

- Breaking: the event clock is `clocked::Events`, and `components::events` is gone. To upgrade: read `clocked::Events` for `components::events::Events`.
- Breaking: `components::Stack` and `sourcefield::SourceField` are `clocked` machines on `Events` with a reading, and `viewtree::machine::Stepper`, `declare_stepper` and `export_stepper!` are gone. The browser's class and its JSON are the same. To upgrade: write `viewtree::export_driven!(Class = Machine)` for `viewtree::export_stepper!(Class = Machine)`; for a `Stepper` of your own, implement `clocked::Machine` with `type Clock = Events`, your event as `In<'t>` and your step as `Out`, and `clocked::Readout` with your reading; where Rust code steps one, step it with a `clocked::Runner::new(clocked::Events)`.
- `clocked::laws::replay_is_exact` takes a machine whose inputs are `Clone`, where it asked for `Copy`.
