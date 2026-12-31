# Changelog

- A compiled circuit could give and keep other values than the run. It did so where a delay keeps sums of runs, another sum in the same loop hears them through `along`, with runs long enough for the loop to stop at them, and a run of what it hears ends later than the run of the same number that the first sum writes. The loop then wrote a new sum before the second sum had read the old one. The module now gives the bits of the run. Nothing to change in a program; a circuit that did not have the fault compiles to the same module.
