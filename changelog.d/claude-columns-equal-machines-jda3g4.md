# Changelog

- Thousands of small equal machines step together fast enough for sound. Write the machine over any `clocked::Scalar` in place of `f32`: at `f32` it is one machine, and at `Lanes` it is eight that step at once. `Together(&mut machines)` gives one input to all of them and adds what they put out, in a stated order: down each of the eight lanes, then across them. Such a machine adds, subtracts and multiplies, and does not branch on its values. A program that steps its machines one by one does nothing; one with thousands of them makes its machine generic and holds a `Vec` of groups.
