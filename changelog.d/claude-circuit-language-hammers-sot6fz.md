# Changelog

- Breaking in `circuits`: `Signal::across` takes the runs that an operation hears, so `x.across(op)` is now `x.across(&Spans::whole(), op)`. `Spans` cuts the places of a signal into one run for each place of another. `x.across(&spans, op)` and, of numbers, `x.sums(&spans)` give one value for each run, and `x.along(&spans)` gives each place of a run the one value of that run. `x.sum()` and `x.each()` stay.
