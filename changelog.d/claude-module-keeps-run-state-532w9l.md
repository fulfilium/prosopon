# Changelog

- A compiled circuit could give and keep other values than the run. It did so where a delay keeps sums of runs, another sum of the same loop hears them through `along`, by runs of 24 places or more that reach past the run of the first sum, and the loop wrote the new sums before that second sum had read the old ones. The module now gives the bits of the run. Nothing to change in a program; a circuit that did not have the fault compiles to the same module.
