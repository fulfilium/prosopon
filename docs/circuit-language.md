# A language for circuits

What a `clocked::Circuit` does is Rust today, and only the compiler sees it. This note gives it a syntax, so that one
definition can be run, drawn, counted, changed and compiled for another target. `crates/circuits` has the syntax, the
signals in Rust that write it, definitions and calls, its text, its run, starting again, the delay from an input, the work
of a tick, which layers of a changed circuit are still the same, and its compiler to WebAssembly. The page is not built. §7
says what is tested there and what only a trial outside this repository tried.

The language knows wiring and nothing of what a wire carries. What it carries, and the operations on that, come with a use,
as a **set of operations**. The numbers of sound are one set (§5), and the examples here are written over it.

```text
string(cos, sin, kick) -> out
  v   = delay 0 (v * cos - (s - kick) * sin)
  s   = delay 0 out
  out = v * sin + (s - kick) * cos
```

## 1. What it means

**A name is a whole signal, and `=` is equality.** A signal on a clock is a function from that clock's ticks to values. A
name and its definition can stand for each other anywhere. There is no next value and no assignment. A circuit is a function
from its input signals to its output signals, whose value at a tick depends on no later input. It is operations joined by
wires, with delays and loops, and the drawing of a circuit is its string diagram. [design-circuits.md](design-circuits.md)
§1 gives the same meaning to a `clocked::Circuit`, which is written in Rust as a step; a circuit of this note is written
with signals.

**The core has seven constructs.** Nothing in them asks what a value is, but that a truth is `true` or `false`. In words of
the literature it is the free category with products and feedback over the operations of a set.

| Construct | Its value at tick `t` | Why the others and a set cannot say it |
|---|---|---|
| an input | what comes in at `t` | nothing else comes from outside |
| a constant `x` | `x` | starting again (§2) writes the first value of a delay into an equation, for each set |
| `if c then a else b` | `a` at `t` where `c` holds at `t`, else `b` at `t` | starting again is written with it, for each kind of each set |
| `latest k x a` | `a` at the last tick of the clock `k` before this one, or `x` when there was none | an operation sees one tick |
| the value of the run that a place belongs to, `a[key[n]]` for a key (§4) | `a` at `t`, in the place that the map gives for this one | no operation gives more places than it is given. When all places belong to one, it is one value in each place, and starting again gives one truth to each place of a delay with it |
| an operation of the set, on its parts | what the set says, of the values of its parts at `t` | it is where the set comes in |
| a call `f(a, b)`, for one output of the definition `f` | what that output of `f` is at `t` when its inputs are `a` and `b` | its value they can say, with the equations of `f`. They cannot say that two calls are of one `f`, which is what somebody reads once and changes in one place. An operation of a set cannot, because `f` may hold delays. A call may stand at many places (§4), and then this is said of each place |

These are written with the others:

| Written | What it is |
|---|---|
| `delay x a` | `x` at the first tick, then `a` at `t - 1` |
| a loop | an equation that needs itself through a `delay` or a `latest` |

`delay x a` is `latest k x a` where `k` is the clock that it is on: the last tick of its own clock before this one is
`t - 1`. The syntax has one case for both, and the text says `delay` where the two clocks are one.

A `clocked::Circuit` inside a circuit of this note would be one more construct, a box. No program needs one, so there is
none (§9).

**A definition is a circuit whose inputs and outputs are on one clock**, with a name. A call names one and gives it its
inputs. **A circuit with calls has the run of the one in which each call is written out**, that is, in which the equations
of the definition stand in the place of the call, with what it is given in the places of the inputs. So two calls of one
definition have a state each, as two instances of a node of Lustre have, and so do two places of one call (§4). A definition
is not a value, so no call chooses what it calls, and it does not call itself, so the work of a tick is known before the
circuit runs.

An equation may use any name of its circuit or definition, and no other. A name that needs itself in the same tick is
refused: a loop passes a `delay` or a `latest`, which both read an earlier tick. A call counts as hearing all its inputs in
the same tick, also where the definition delays them. So a loop through a call passes a `delay` or a `latest` that stands
beside the call, or lies whole inside the definition.

A circuit has one list of inputs. A factor that never changes is an input like a knob. What does not depend on a tick can
be seen in the equations, so a compiler can work it out once, and nobody has to declare it. That of §8 does not do so yet.

## 2. Choices

`if` chooses between two values, not between two circuits. Both sides live all the time, so a delay on the side that is not
heard goes on. That is what lets a definition be put in the place of its name inside an `if`. A side without delays need
not be worked out when it is not heard, and nobody can tell.

**What the core knows of truths** is that there are two, which one is `true`, and how both are written. It is what `if` asks.
Every set has truths for that reason, and which operations give one is said by the set: a comparison for numbers. The core
has no "and" and no "not". A `delay` may hold a truth. A signal that holds is an
equation: `held = if c then x else delay 0 held`.

**Starting again is an operation on a circuit, not on a term.** For a circuit `f` on one clock, `f` started again by `r`
gives at each tick what a new `f` gives that hears its inputs from the last tick where `r` held. This is said of the
function `f` and not of its text, so it does not matter how `f` is written. It needs no construct: put
`if r then x else delay x a` for each `delay x a` in the equations of `f` and of what it calls. A definition that `f` calls
and that holds a delay gets `r` as one more input, in a version of its own, so a call of it outside `f` goes on. One that
holds no delay stays as it is. What `f` is given as an
input is not `f`'s, and goes on. To start one call of `count` again and leave another alone, wrap the one: the circuit
`Circuit::new("again", names, |_, x| count(x)).restart("r")` is a definition like any other, and no equation of `count` is
written a second time in Rust. A term is not enough: `count = delay 0 (count + 1)` has its delay in the equation and not
in the word `count`. A circuit with a `latest` is refused, because the rewrite does not reach what the other clock holds.

## 3. Different clocks

An operation on signals of two clocks is refused, and `latest` is the one way across. It names the clock that it reads, so
`latest sound 0 c` means the same when `c` is replaced by its definition, also when that is a number. A name that is not on
the clock of its circuit says its own: `level on Frame = …`.

The inputs and outputs of a definition are on one clock, which is the clock of each of its callers. A definition may hold a
`latest` of something of its own that is on another clock. A crossing of a signal of the caller stands in the caller.

Which tick comes before which is not in the circuit: a sound card and a display decide it. So **the order of the ticks is
one more input**, and the meaning is a function of the inputs and that order. A replay needs the order or what each
crossing read, as it does today.

A `queue` stays outside. It refuses when it is full and it leaves a value until it is due (§4 of that note), so it belongs
to the runner, which gives a circuit what is due at a tick as an input. No circuit in this language needs one inside yet.

## 4. Strings that come and go

An instrument with a string for each key is a product whose size is known, and the looper already holds its strings so.
What comes and goes is only whether a string sounds.

**A name can have places.** `cos[8]` in the list of inputs is eight signals, `s[n] = …` is one equation for each place, and
`sum n: s[n]` puts them together. The size is in the type of the signal and is known before the circuit runs. A definition
has its sizes in its type too, and `Sheet::call` refuses one of one place that is given eight.

**A definition can be called at each place.** `Sheet::call_each` takes a definition whose inputs and outputs have one place
each, and signals of `m` places. The value at place `i` is what the definition gives when its inputs are those at place `i`,
from the first tick on. So each place has a state of its own, and the call has the run of `m` calls that are written by
hand. A string is written once, and the circuit says how many there are:

```text
strings(push, cos[10344] on Tuning, sin[10344] on Tuning, bridge[10344] on Tuning, side[10344] on Tuning) -> force, lean
  x[n]   = latest Tuning 0 bridge[n]
  now[n] = mode(latest Tuning 0 cos[n], latest Tuning 0 sin[n], x[n] * (delay 0 force + push))
  force  = sum n: x[n] * now[n]
  lean   = sum n: latest Tuning 0 side[n] * now[n]
```

The definition may have places inside, also of a call at many places. Written out, such a layer has the places of the
definition for each place of the call: `m` times as many. The inputs and outputs of such a definition have one place, so what
has several places for each place of the call stands outside it, in one long signal, with a map.

**A map says which place each place belongs to.** The strings of a piano are 10,344 partials, and each belongs to one of 88
keys. `Spans<10344, 88>` is the map from partials to keys, and it is written as how many partials each key has. It keeps the
order, so the partials of a key are one run. It is read in two ways:

- `force.along(&key)`, written `force[key[n]]`, has at each partial the value of its key.
- `x.sums(&key)`, written `sum n in key: x[n]`, has at each key the sum of its partials. It is the `sum` of that run alone:
  the first place of the run is in the first lane, wherever the run begins.

So a hammer for each key is one call, and what it hears and what it does are two uses of one map:

```text
piano(strike[3]: f64, felt[3]: f64, cos[56], sin[56], touch[56]) -> out[56]
  x[n]     = delay 0 next[n]
  x2[n]    = delay 0 out[n]
  turn[n]  = x[n] * cos[n] - x2[n] * sin[n]
  out[n]   = x[n] * sin[n] + x2[n] * cos[n]
  speed[n] = wide(sum n in key: touch[n] * turn[n])
  push[n]  = narrow(hammer(felt[n], strike[n], speed[n]))
  next[n]  = turn[n] + touch[n] * push[key[n]]
  key      = runs 32, 16, 8
```

The lengths of the runs are constants of the circuit, and the text says them last. Runs of one length that follow each other
are written once with their number: `runs 336 (2), 320 (2), 304 (3)`. A run is a length, so no two overlap, no place is
without one, and `Spans::new` gives `None` when the lengths do not add up to the number of places. Rust refuses a signal
with another number of places. Nothing refuses two maps of the same sizes that are taken for each other, or lengths that
have the right sum and a wrong boundary. A run may be empty, and its sum is the sum of nothing.

`sum n: x[n]` and one value in each place are the case in which all places belong to one, `Spans::whole()`.

A constant has one value in all places. A row of numbers that differ from place to place is an input.

**One call takes and gives whole signals.** In `many = share(v)` one call hears all eight places of `v` and gives all of
`many`, so neither has its `[n]` there. Such a signal has a name on each side of a call, and `many[n] * 2` is then an
equation for each place. A signal of one place that is given where eight are due is that value in each of them.

**`sum` is an operation of the set and not a fold of the core.** An operation may hear a run of the places of a part, and
then it has one place for each run. The type of the part says so, and Rust refuses an operation that hears a run where one
with its own place is due. In which order it takes them is the set's to say,
because it is part of the value: the sum of §5 adds down eight lanes, for the sake of a processor, and that order would give
the letters of a text in disorder.

**What is wanted only while a truth holds is said with an `if`.** `if t then x else y` is `x` at a tick at which `t` holds
and `y` at the others, and nothing else: at such a tick the other side has no part in any value. So the equations already
say when `x` is not wanted, and the language needs no word for it. `every 512th sample then … else x` is a signal that the
program counts with a delay, and a partial that is silent is `x[n] = if sounds[key[n]] then … else 0`, because a number
that decays never arrives at 0. A compiled circuit does not work out a side on a truth of the whole circuit where the
truth does not hold. One on a truth of the owner of a run of places it leaves out where the runs are long or the side is
large. §8 says what that costs. This is a question about one tick and not about a history: what a delay gave before does
not matter.

A sum need not walk terms that are all chosen by a truth that is asked: `sum(if t[key[n]] then x[n] else z, n)` is
`if t[k] then sum(x[n], n) else sum(z, n)`, bit for bit. Here `sum(z, n)` is `-0` where `z` is `-0`, for a sum of no terms
is `-0`, and `+0` where `z` is `0` and the run has places. The compiler finds which it is with the code of the run, and
assumes nothing of the other values. `x * 0` is no constant while `x` is not known: `x` may be infinite or not a number,
and below zero it gives `-0`. So the `if` stands around the product and not in it.

A list whose keys a store decides, such as the rows of a page, is not this. It is `Keyed`, in Rust, and stays there.

## 5. Numbers, the set for sound

This set stands beside the core, in `circuits::numbers`. There are two kinds, `f32` and `f64`, because the strings need
both: the bank is narrow and the hammer is wide, and they hear each other at each sample. `wide(x)` and `narrow(x)` go
between them, and an operation on two kinds is refused. An input or an output that does not say its kind is an `f32`.

**A number that is written down has its kind before anything is worked out.** In `x > 0 - 0.002` the kind goes from `x` into
the difference, and then the difference is worked out in that kind. In Rust that is how a literal gets its type, and the
syntax holds each number with its kind, so none is open there. Where nothing says a kind, as in `out = 1 / 3`, it is the kind
that `out` has in the type of its circuit. The text leaves the kind out where a number meets only numbers, as in
`if 0.1 < 0.2`, and it leaves out how many places a name or a `sum` has where the first line does not say it. It is for
a reader, and the syntax holds both.

The operations are `+ - * / sqrt`, `<` and `>`, `sum`, and for `f64` also `floor`, `exponent(x)` (the power of two in `x`)
and `scale(x, n)` (`x` times two to the `n`). WebAssembly and Rust agree on each of them to the last bit, except on the bits
of a NaN, which are not promised, and which no operation can tell apart. `min` and `max` are not here, because the two do
not agree on them. `if a < b then a else b` says which one is meant.

`sum n: e[n]` is the sum of `e` over the places `n`, down each of eight lanes and then across them, as `Together` adds: the
place `n` is in lane `n mod 8`, and each lane and the sum of the lanes begin at `-0`. In `sum n in key: e[n]` the places of
each run are counted from its first.

**`exponent` and `scale` have a value for every number**, because the run works out both sides of an `if`.
`circuits::numbers` has them.

- `exponent(x)` is the eleven bits of the exponent in `x`, less 1023. That is the power of two in every normal number, of
  either sign. It is -1023 for 0 and for the numbers below the normal ones, and 1024 for an infinity and for NaN.
- `scale(x, n)` is `x` times two to the largest whole number that is not above `n`, rounded once, as each operation is. So a
  very large `n` gives an infinity, a very small one gives a zero, and a zero and an infinity stay what they are with any
  of them. It is NaN when either of the two is.

WebAssembly has the bits of a number and an exact product with a power of two, so a function there gives the same.

Sines, exponentials and powers are definitions in the language, from these. The platforms do not agree on their last bits,
and the strings write their own for that reason already. `exp`, `ln` and `power` stand in `circuits::numbers`.

**A fulfillment is written with this set.** A term of the Prodrome is made of means, offsets, curves and deadlines, and each
of these is a definition or a function over `f64` and truths. It brings no set of its own and no construct. §11 says how, and
what it cannot say.

## 6. The hammer

The hardest thing to write that the looper has. It flies, touches, presses its felt and falls back, it has a power in it,
and it pushes the string that it hears. The strings are from `flooper`.

This is the text that `crates/circuits` writes for the hammer with its string, a group of eight modes:

```text
key(cos[8], sin[8], touch[8], mass: f64, root: f64, half: f64, give: f64, second: f64, strike: f64) -> out
  v[n]    = delay 0 (turn[n] + touch[n] * narrow(blow))
  hit[n]  = delay 0 s[n] - 0.001 * delay 0 out
  turn[n] = v[n] * cos[n] - hit[n] * sin[n]
  s[n]    = v[n] * sin[n] + hit[n] * cos[n]
  string  = wide(sum n: touch[n] * turn[n])
  blow    = hammer(mass, root, half, give, second, strike, string)
  out     = sum n: s[n]

hammer(mass: f64, root: f64, half: f64, give: f64, second: f64, strike: f64, string: f64) -> out: f64
  struck  = strike > 0
  flies   = if struck then true else delay false (if flies then pressed > -0.002 else false)
  speed   = (if struck then strike else delay 0 (if flies then speed - push / mass else 0)) - 9.81 * second
  deep    = if struck then 0 else delay 0 pressed
  wound   = if struck then 0 else delay 0 winding
  closing = speed - string
  moved   = 1 / mass + give
  middle  = deep + 0.5 * second * closing
  touches = middle > 0
  stiff   = if touches then root * power(middle, half) else 0
  slope   = 0.5 * stiff * stiff * second + 0.15 * stiff * wound
  force   = (stiff * wound + slope * closing) / (1 + 0.5 * moved * second * slope)
  push    = if force > 0 then force * second else 0
  mean    = closing - 0.5 * moved * push
  wind    = wound + stiff * second * mean
  winding = if flies then (if touches then (if wind > 0 then wind else 0) else 0) else 0
  pressed = if flies then deep + second * mean else 0
  out     = if flies then push else 0

power(x: f64, y: f64) -> out: f64
  out = exp(y * ln(x))

exp(x: f64) -> out: f64
  whole  = floor(x / 0.6931471805599453 + 0.5)
  r      = x - whole * 0.6931471805599453
  series = 1 + (1 + (1 + (1 + (1 + (1 + (1 + (1 + (1 + (1 + (1 + (1 + (1 + 1 * r / 13) * r / 12) * r / 11) * r / 10) * r / 9) * r / 8) * r / 7) * r / 6) * r / 5) * r / 4) * r / 3) * r / 2) * r / 1
  out    = scale(series, whole)

ln(x: f64) -> out: f64
  near   = scale(x, 0 - exponent(x))
  above  = near > 1.4142135623730951
  m      = if above then near / 2 else near
  part   = (m - 1) / (m + 1)
  q      = part * part
  series = (((((((((((0 * q + 0.043478260869565216) * q + 0.047619047619047616) * q + 0.05263157894736842) * q + 0.058823529411764705) * q + 0.06666666666666667) * q + 0.07692307692307693) * q + 0.09090909090909091) * q + 0.1111111111111111) * q + 0.14285714285714285) * q + 0.2) * q + 0.3333333333333333) * q + 1
  whole  = if above then exponent(x) + 1 else exponent(x)
  out    = whole * 0.6931471805599453 + 2 * part * series
```

In Rust it is a function for the key, which has the string, and one for `hammer`, with the operations of §5. `power`, `exp`
and `ln` are methods of `circuits::numbers`, because a mean (§11) needs them too. The body of each of these four is a
`define` (§8), so the text has it as a definition, after the circuit that calls it. `positive` is a function without a
`define`, and leaves its `if wind > 0` in `winding`. The two series are written by a `fold`. The string of the key is eight
modes at once and calls one hammer for all of them, so no definition here is on one place and called with eight.

Another `power` can be put in from outside, with `Circuit::replace`. With a square root in its place the key gives other
samples, and a count of the ticks that stands beside the key keeps its class.

`strike` is heard in `out` after one tick, and `cos` in the same tick, by `Definition::delay`. A tick takes 237 operations, by
`Circuit::work`. A bank of eight counts eight for each of its equations, and both sides of an `if` count.

**When a name is worth writing.** A signal that is used once and has no name is written where it is used, unless it is
read along a map, as in `x[key[n]]`. The text calls a signal that is used twice, or along a map, `x`, or `x2`, when nobody
named it. So a name is worth writing in two places: where a signal is used more than once, and where its definition would
hide the equation that uses it, as `series` would hide `scale` in `exp`. What is left of the hammer's speed has no name in
the text above, because `speed` reads as well without.

**How it is said once.** The names are those of Rust's own `let`:

```rust
named! {
    let part = (m - 1.0) / (m + 1.0);
    let q = part * part;
}
```

is `let part = ((m - 1.0) / (m + 1.0)).named("part");` and the same for `q`. It takes `let name = signal;` and nothing else,
so an author has no new syntax to learn. A `let` outside it stays without a name. It costs one thing: rustfmt does not
format what is inside. Two other ways were weighed. `named!(q)` on a line after the `let` says the name twice again. An
attribute on the function that names every `let` is a rule that the line does not show, and it names what the text does not
need.

The circuit gives each of 48,000 samples as the looper's Rust does, with four strikes, one of them while the hammer still
flew (`crates/circuits/tests/hammer`). In that Rust the three numbers of the hammer exist only while it flies. Here they are
always there, so five equations say `if flies`, or a hammer that left would fall for ever and its key would never be at rest.
That is the price of §2, and it is what to look at when judging how this reads.

## 7. What was tried

These are tests of `crates/circuits`, and `cargo test -p circuits` runs them. Numbers are compared bit for bit, but one NaN for all. Each law but
those of the hammer and of the compiler is tested over two sets: the numbers of §5, and texts, with `after`, which puts one
text after another, `joined`, which does so with all places, and `empty`, which gives a truth. A text is not a number, Rust
does not copy it by itself, and `after` hears the order of its parts. The second set is a file of the tests and three lines
that name it.

The random circuits call up to three definitions, each at several places, on both clocks and inside loops. The definitions
have delays and crossings in them and call each other, and some calls have no output. One tape of numbers grows a circuit
in two ways: with its calls, and with the function of Rust that writes a definition writing its equations at each call.
Some calls are at each of several places, or at none, of a definition that has eleven places inside, and that may have
such a call itself. Many layers hear a part in runs or along them. The lengths of the runs are random: some maps have runs
of one length, others have empty runs and runs of one place beside longer ones.

| Law | Tested on |
|---|---|
| a circuit with calls is, written out, the one that has the equations at each call: the same layers in the same order, the same delays from the inputs to the outputs, and the same circuit when it is started again | 500 random circuits on two clocks, and on one for starting again |
| a definition that is replaced from outside gives the circuit that Rust writes with the new definition | the same circuits, with one equation of one definition changed |
| a run that keeps one number for each delay and each crossing gives the meaning of §1, which is worked out on the circuit that has no calls but those at many places, and there for each place alone, and for each run from the lengths | 500 random circuits on two clocks, each with a random order of 48 ticks |
| a definition can take the place of its name, also under a `delay` and a `latest` | the same kind of circuits |
| a circuit in which a shared value is written out at each use has the run of the one that shares it, and each copy is in the class of its original by `Circuit::same` | the same kind of circuits |
| a circuit started again is a new one that hears its inputs from there, also in what it calls | 500 random circuits on one clock |
| the circuit of §6 is the looper's hammer on a group of eight modes, and its text is the one above | 48,000 samples |
| another `power` is heard in the key, and a count beside the key keeps its class | the circuit of §6 with a count beside it |
| a change of one input from some tick on is not heard in a layer before that tick and the layer's delay from the input | the circuits on two clocks |
| a circuit that takes the place of another while it runs, and then goes back, gives the meaning in which each signal has the old equation before the change and the new one from there on (§8) | the circuits on two clocks, each with one equation changed, of its own or of a definition, or with a definition that gives other signals |
| what `Circuit::same` pairs has the same value at each tick, also within one circuit | the circuits on two clocks, each beside itself with one equation changed, of its own or of a definition: a constant, another first value, the other way of a choice, another operation, or other runs |
| the work of a tick is how many operations the meaning of §1 does for it, worked out in the same way | the circuits on two clocks |
| two circuits with one text give the same | the circuits on two clocks, each beside itself changed in the same way |
| on one clock, the text of a circuit is the `equations()` of itself and of each definition that its equations call, and that those call, each once, with an empty line between them, where no two have names that are written the same and none has a word of the language | 500 random circuits on one clock |
| a compiled circuit gives the bits of the run at each output, and keeps what the run keeps after each block: with one tick in each call, with blocks of random lengths, and with each of these blocks in a fresh module that was given the state of the one before | 500 random circuits of numbers on two clocks, each with a random order of 48 ticks |
| a compiled circuit that is changed between two blocks gives the bits of the run that is changed there | the same kind of circuits, with the changes of above |
| the compiled key gives the samples of the looper's hammer, also when its state goes to a fresh module while the hammer is on the string | 48,000 samples in blocks of 128 |

The values are compared by their bytes and not by the sameness of the set, which is under test itself. That two values are
the same, and have one constant in the text, just when their bytes are, is tested for each kind on the values where an
operation is most likely to be wrong. (All NaN count as one.)

One more test counts how many random circuits choose, cross and loop, how many call one definition with a state more
than once, or at many places, in how many the change of one equation parts some delays and leaves others the same, in
how many a delay goes on that hears a changed signal, and in how many a change of the inputs is heard at a delay exactly
when its delay says, and how many have a run of one place beside longer ones, for each set, because a circuit that does
none of these proves little. Another counts, for the compiler, how many of them test a truth in a loop, and how many
join all places of a loop, several runs of them, or the runs of two maps. A third counts how many have a loop that goes
past a run for one answer of an owner's truth (§8), in how many such a truth turns false, stays and turns true, what the
loop leaves there, how many have a run without a place, how many ask a truth of the whole circuit and how many work out
less of a stretch without going past it.

The law of the text is one for these pairs and not for any two circuits: the text leaves out what §5 says it does, so the sum
of one value in eight places reads as the sum of it in four.

That a string at rest that hears 0 stays at rest, up to the sign of a zero, was only tried, outside this repository, on
200,000 pairs of finite factors.

**The time of the compiled key** was measured outside this repository, against the key of the looper (`fulfilium/flooper` at
8a5b762). That Rust was compiled as the looper ships it: `opt-level` 3, `wasm-opt -Oz`, and `simd128` where its sources ask
for it. Both modules ran in one process of Node 22.24.0 (V8 12.4) on an Intel Xeon at 2.10 GHz, on the same strokes, in
blocks of 128 ticks, and both gave the samples of the test above.

| | The Rust, ns a tick | The compiled circuit, ns a tick | Circuit / Rust |
|---|---|---|---|
| the string rings and the hammer rests | 13.2 (13.2 to 13.3) | 13.8 (13.7 to 13.8) | 1.04 (1.03 to 1.05) |
| the hammer flies at each tick, and its felt presses in 98% of them | 193.7 (192.5 to 202.2) | 207.4 (205.8 to 215.2) | 1.07 (1.06 to 1.08) |

These are medians of 400 runs of 32 blocks, with the quartiles. The last column is of the ratios of runs that were next to
each other. The key has a module of 3,164 bytes and a state of 96. A circuit that calls it 88 times has a module of 292,883
bytes. With the compiler of that time it took 27 ns a tick for each key at rest, twice as much as one key alone. The Rust
was timed with one key only. The compiler has changed since, and the key's module takes the same time as before: the ratio
is 1.00 at rest and in contact.

**The time of 1,293 groups of strings**, the circuit of §4, was measured in the same way, against the `step` of all 88 keys
of the looper (at 750ab83) while their hammers rest. That turns the modes of all strings and adds them, without body and
dampers. The compiled circuit has a module of 1,250 bytes and a state of 248,272. Its largest function has 54 local
variables. With 80,816 groups the module has 1,280 bytes, because only the digits of its numbers grow.

| | The Rust, µs a tick | The compiled circuit, µs a tick | Circuit / Rust |
|---|---|---|---|
| all strings are at rest | 5.59 (5.56 to 5.61) | 5.30 (5.29 to 5.33) | 0.95 (0.94 to 0.96) |
| all strings sound | 5.55 (5.48 to 5.57) | 5.28 (5.21 to 5.32) | 0.95 (0.94 to 0.96) |

The two do not give the same bits, because the looper adds up each string first and then the strings. They were at most
2.2e-8 apart, where the greatest value was 0.079.

**The time of 88 hammers on their strings** was measured in the same way, with the numbers of the looper (at 750ab83): 88
keys, 236 strings and 10,344 partials, where a key has 48 to 336. The Rust is the `step` of all 88 keys, without the body,
and no key sleeps. The compiler of that time asked no owner of a run. Its circuit has a module of 35,581 bytes, of which 12,037 are its tables, and a state of 214,192. Its
largest function has 796 local variables. To compile it takes 1.1 ms.

| | The Rust, µs a tick | The compiled circuit, µs a tick | Circuit / Rust |
|---|---|---|---|
| all strings are at rest | 5.59 (5.55 to 5.65) | 8.92 (8.88 to 9.01) | 1.60 (1.58 to 1.62) |
| ten keys are held and struck | 5.66 (5.60 to 6.40) | 9.58 (9.46 to 10.86) | 1.68 (1.57 to 1.71) |
| all keys are struck again and again, and 95% of the hammers are on their strings | 28.23 (27.97 to 28.88) | 12.61 (12.50 to 13.07) | 0.45 (0.44 to 0.45) |

At 48,000 samples a second a tick has 20.8 µs. Before a loop skipped a side of an `if`, and before a `sum` was added up in
the loop over its places, the circuit took 16.8 µs at rest and 16.2 with all hammers on their strings. The first saved
about 4.5 µs at rest and the second about 3.5 more. To finish one key before the next, with all partials in the fastest
memory, saved nothing where that was tried by hand: what costs is the number of instructions and not where the rows stand.

Of what is left, the partials are the most: they are gone over once to turn them and add them up, and once more to give
them the push. A pass that gives each its push when the next tick loads it took 5.5 µs without the hammers, where both
passes took 7.8. The compiler does not do that, because then the circuit keeps something else from tick to tick.

One key alone, whose partials are 96 on three strings, gives the bits of its Rust in 12,000 samples. All 88 were at most
7.5e-8 apart from the Rust, where the greatest value was 0.057, because the looper adds the force of one key after another
and `sum` adds down eight lanes.

**The time of runs at rest** was measured with the same 88 keys (at 1bb252e of the looper), after the compiler had learned
to go past them (§8). The circuit has one more input, a truth for each key that says whether its damper is up. A key is
worked out when it is struck, when its partials had more than a small energy at the sample before, or when its damper is up
and some other key moves. Else its partials are 0, by an `if` on the truth of the key. The machine was an Intel Xeon at 2.30
GHz with Node 22.24.0, and the numbers are medians of 525 blocks of 128 ticks, in µs a tick. All four modules took each
block in turn. Two circuits with the same equations gave the same bits.

| | No `if`, before | No `if`, now | With the `if`, before | With the `if`, now |
|---|---|---|---|---|
| all keys are at rest | 8.00 | 6.89 | 14.92 | 0.92 |
| ten keys are struck and held, the others are damped | 8.01 | 6.84 | 15.62 | 2.47 |
| ten keys are struck and held, all dampers are up | 7.63 | 6.86 | 18.00 | 8.85 |
| all keys are struck, all dampers are up | 7.82 | 6.91 | 16.32 | 8.24 |
| the bytes of the module | 35,028 | 25,504 | 38,254 | 28,752 |

A circuit in which nothing rests is faster too, because its loops read what belongs to an owner once for a run and not once
for each eight. The circuits of the two tables before the hammers have no long runs, and their modules have the same bytes
as before.

The least that is worked out for a key at rest is its hammer and the constants of its rows in the first tick of a block.
With all dampers up nothing rests, and the rule makes the circuit dearer by 2 µs than it is now without the rule. That is
the energy of each partial, and the hammer's push in a second pass. The equations can give each partial its push when the
next tick begins, in the pass that turns it. Then the energy is known one tick later, so whether a key sleeps is decided one
tick later too.

**From which length a stop at a run pays** was measured on loops over 1,536 places with an `if` on the owner of each run,
against the same module without a stop, in Node on the same machine. The numbers are the time with the stop over the time
without. The small loop has one delay, a product and a sum, and the large one turns two numbers as a partial does.

| Places of a run | small: all awake | all at rest | half, new at each tick | large: all awake | all at rest | half, new at each tick |
|---|---|---|---|---|---|---|
| 8 | 0.76 | 0.46 | 3.26 | 0.77 | 0.16 | 0.72 |
| 16 | 0.55 | 0.31 | 1.37 | 0.63 | 0.12 | 0.40 |
| 24 | 0.49 | 0.28 | 0.42 | 0.57 | 0.10 | 0.34 |
| 48 | 0.43 | 0.27 | 0.35 | 0.61 | 0.07 | 0.36 |

What makes short runs dear is a truth that changes at random at each tick, because the processor guesses it wrong at each
run. From 24 places on the stop was never dearer, so a loop stops where the runs that are not empty have
that many on average.

## 8. The syntax as a type

A layer is one of the seven constructs of §1, with a layer of the table in the place of each of its parts, and a circuit is a
table of layers with a name for some of them. A loop goes through a `delay` or a `latest`, so with those cut open the table
has no cycle, and a reading is one fold over the table. A new tool is a new reading and touches no other.

**A call holds what it calls.** Beside its layers a table has its calls: a definition, which is a finished table with
inputs and outputs, and a layer for each input. The seventh case of a layer says which call it is of and which output. A
definition is a value that was finished before its call was written, so none can hold itself, and there is no list of
definitions whose order somebody has to keep. Two calls are of one definition when their definitions are equal: the name,
the equations and the names of the signals in them, though not of the maps, with the clock of each layer and the
definitions that they call. The text writes each definition once. Two definitions can have the same equations in the text
and be two, because the text leaves out a layer that nothing hears. A definition without outputs may be called. It is
heard by nobody, so the text leaves the call out, and it is worked out and counted as each layer is. A compiled circuit
works out only what an output, a delay or a crossing hears.

**Two functors meet in one type.** `Layer<S, K>` is a layer whose values are of the kind `K` of the set `S`. Its first five
cases and the seventh are the wiring, and the sixth holds a `K::Operation`, which is the set's. An operation has a part
`At<L>` for each value of the kind `L` that it takes. So an operation that gives an `f64` cannot be written where an `f32`
is due, and a choice between two kinds cannot be written at all, in the table as in a signal.

**What a set gives, and what each reading asks.** A set lists its kinds, and says which operations give a truth. Then each
reading has one trait, and a set without it has the other readings.

| Reading | What it asks of a kind and of its operations |
|---|---|
| the delay, the classes, starting again | the parts of an operation, and when two operations or two constants are the same |
| the run | what an operation gives, and a value to fill a row before its first tick, which no operation sees |
| the text | how a constant and an operation are written, what the kind is called, and which words a name may not be |
| the work | how many steps an operation takes |
| the compiled module | what a value of the kind is in WebAssembly and in memory, and the instructions of an operation |

**The laws.** The core has its own, whatever the set: those of §7 but the hammer, and that of the compiler for a set that
compiles. A set owes four things. An operation gives the same value for the same values of its parts, and has no state.
`Operation::moved` moves each of its parts, because that is how the readings find them. Two values that are the same cannot
be told apart by an operation, or the classes are wrong. And two constants or two operations that are not the same are
written differently, or the text hides a difference. A set that compiles owes a fifth: the instructions of an operation
leave the value that Rust gives. A set that has no instructions, such as the texts, keeps its other readings, and Rust
refuses `compile` on its circuits.

**How Rust refuses what does not fit.** A signal has its set, its clock, its kind and its number of places in its type.
An operation of a set is written with `Signal::with`, which takes a second signal on the same clock with the same
places, and with `Signal::across`, which gives one place for each run of a map (§4). `Sheet::call_each` takes a
definition of one place alone. A part is only given out in there, so the author of a set does not mix two clocks or two
sizes without setting out to: Rust does not refuse a part that is carried out of one operation into another.

**The author of a circuit does not meet the set.** `circuits::numbers` has `Circuit`, `Sheet` and `Signal` with the set
already in them, and the operators and the literals of the numbers. `v * sin + hit * cos` is written as Rust writes it.

**Rust has no kinds of kinds**, and this is where it shows. A circuit holds layers of several kinds, and "for each kind of
the set" cannot be written as a bound. So the macro `kinds!` writes the sum of the layers of all kinds of a set from their
list, and a reading asks a layer a question which has an answer for each kind. An author of a circuit sees neither. An
author of a set lists its kinds with `kinds!`. Rust also refuses `+` on a foreign type, so a set outside `circuits` has
methods from a trait of its own, and not operators.

**What each reading does with a call.** `Circuit::written_out` puts the equations of a definition in the place of each call,
and it is the one function that says what a call means. For a call at `m` places each layer of the definition has `m` times
its places, those of the first place of the call first. The runs of a map in the definition are then there once for each
place of the call, one copy after another: with 8 places inside each of 88, `sum` adds eight places for each of its 88. The
run, the delay, the work and the classes read the circuit written out, so
the law of §1 holds for them because they have no second account of a call. The run needs each copy anyway, since each call
has a state. The text reads the circuit as it is.

The compiler reads the circuit written out too. A row of more than eight places, or one that another hears in runs, is
worked out in a loop over its places, eight in a round, so a call at many places is a loop, and the module does not grow
with their number (§7). Layers with one number of places that stand one after another share a loop where none of them
hears another in runs. Where each run begins and ends, and which run a place belongs to, stand in tables in the memory of the
module. Where all runs end at a multiple of eight, one value is loaded for eight places that hear their run.

A `sum`, or another operation that hears nothing but runs of one map, is worked out in the loop over the places that it
joins, when each of these runs is whole eights and none is empty. A place has the same lane in its run as in the row
then, so the eight places of a round go to the eight lanes, and the bits are those of §5. The loop goes from one end of
a run to the next, and at an end the lanes are joined across and begin again. It does so for each map whose runs it
joins, however they lie. What hears the sum comes
after the loop. What a delay keeps stands in memory once, so its new value is written there in a loop only when no later
loop, and no later round of the same one, hears the old one, and else at the end of the tick. A part that has no row is
read from its owners up to the end of each run, so where a sum hears such a part, the loop writes the new owners in that
loop only if what writes them there is a sum that ends each run no sooner. Other runs are joined
after the loop that works out their places: a run is loaded eight places at a time, and what is left of it one place
after another, and so are runs of one length of at most eight.

Calls that are written one beside the other are still copies. One function for each definition would make those
smaller, and the times of §7 say when to weigh it: with one key they do not ask for it, and with 88 the time of a key at
rest doubles. The layers of a call stand together in the circuit written out, in the order of the definition, so what one
call keeps is what the definition keeps, further on in the memory. Then the law is that both forms give the same bits.

**A compiled circuit plays blocks.** `Circuit::compile` gives a module with one function for each clock of the circuit. A
call takes a block of ticks of that clock, one after another, and leaves their outputs. The functions share the state,
which stands in the memory of the module, so the order of the ticks of several clocks (§3) is the order of the calls, and
a tick of another clock ends a block. A layer of up to eight places is a local variable, or several, and a tick is a round
of a loop. A layer that is worked out in a loop over its places has eight of them in local variables while that loop runs,
and stands in memory when something outside that loop hears it. These rows stand after the state, and the blocks of a
caller come after them, from `Compiled::free` on. The module writes the state before the first tick itself when it starts.
Each delay and each crossing takes its new value at the end of the round, all at once. The state has one row for each of
them, in the order of the circuit written out, and `Compiled::kept` says where. A program can read it there. What goes from
there into the module of a changed circuit is said by `Change::rows` (below).

A layer that is heard only through one side of a choice is worked out only when the choice hears that side. This changes
no value, because an operation has no state. A side of several places is worked out when one of them hears it, or in a
loop one of the eight of the round, and the choice takes nothing of it for the others. A test that the processor guesses
wrong costs about as much as eight vectors of arithmetic, so a truth of several places is tested only for a side that
has as many of its own. A side that is tested in a loop waits for its truth, also when that comes from a later loop. So
a definition that rests behind an `if` saves its work in a call at many places too, where eight that stand together
rest. Each output of the hammer is `if flies then … else …`, so a key at rest takes a fifteenth of its time in contact.
`exp`, `ln` and `power` have no case of their own in the compiler.

**A loop stops where a run ends.** The runs of a map are whole eights of places, so no eight is in two runs. The compiler
cuts the places of a loop wherever a run ends of a map that the loop has to do with. Between two cuts each of these maps
stays in one run, and one table for each map says in which. When the loop comes to a cut it ends the sums of the runs that end
there, and reads once what the owners of the places up to the next cut have. So an owner is read once for its run, and
again where another map cuts that run. A map whose sum is taken in the loop needs whole eights alone. To read an owner so,
the runs that are not empty must have 24 places or more on average (§7), and otherwise each place looks its owner up.

**A loop asks a truth once, and has its code for each answer** (§4). A truth of the whole circuit it asks before the
loop, and a truth of the owner of a run when it comes to the run, before it reads a row. For each answer the compiler puts
the truth into the equations and works out, with the code of the run, each layer that then hears constants alone: a choice
on the truth is one of its sides, and a layer that nothing else hears has no instructions. So the rounds of an answer have
no choice and no test of that truth, and where nothing is left the loop goes past the run. Going past a silent run is this
rule when all that the loop leaves there is constant.

A constant that is still heard is left in this way:

- A row that stands at one place from tick to tick, which is what a delay keeps and what a later loop hears, gets the
  constant in the first of the ticks of one answer that come one after another in a block, after the rounds of the stretch
  have read what it held. Which answer a stretch had is remembered from tick to tick and not from block to block, so it is
  no part of the state, and a program that sets the state between two blocks cannot make it wrong.
- A row of the outputs stands elsewhere at each tick, so it gets the constant at each tick.
- A sum whose terms in a run are all known has its value without a round, at the end of the run. A sum that also has places
  of other runs takes the constant once for each eight of the run, without a row to read it from, because a sum of numbers
  with a fraction depends on how often it takes one.

A truth is asked only where the answer saves eight vectors of a round or more, or lets the loop go past. A loop asks three
truths at most on the way to one version of its code, so it has eight at most. Which of them it asks first is the one that
saves most.

A truth that a loop does not ask is tested in its rounds, as the sides of several places are. So a side on a truth of the
whole circuit that is not wanted still is not worked out: it costs one test for eight places, however many such truths a
circuit has. A sum of such terms is still added up.

**The bytes have the types of the circuit.** `Compiled<S, F>` keeps the faces of its circuit. For the face at a clock,
`write` puts an input into the bytes of one tick, and `read` takes an output from them, both by the walk over arrays and
tuples that `step` takes. So, for each history of ticks of the clocks of a circuit,

```text
read(play(compile(c), write(x))) = step(start(c), x)
```

at each tick, bit for bit but for the bits of a NaN, where `play` is the module, which keeps its state as the run keeps its own. `write` goes from
an input to bytes and `read` from bytes to an output, so they are not inverses of each other. Of one value the way there
and back is the value: a kind reads what it wrote, and the bytes beside the places of a record's rows say nothing. A set
of its own writes `Held::of` for each of its kinds, the inverse of `Held::bytes`. A block of many ticks
is one tick after another, each `inputs.size` or `outputs.size` further. A program that goes over the rows as numbers
finds the lane of each in its `Record`, and its name and places at the same position among the circuit's inputs or
outputs.

**Looking inside a call.** A value that has a name inside a call is a local variable of the module, and nobody reads it
after its tick. `Circuit::opened` is a function from circuits to circuits: it writes the calls out and adds, after the
outputs that the circuit had, each layer that the equations of the circuit or of a definition call by a name. Every other
reading takes the result as it takes any circuit, so there is no second run, compiler or `read`. The law is an equation
between two circuits: the layers, the ports and the first outputs of `c.opened()` are those of `c.written_out()`. So both
give the same bits for the outputs they share, keep the same state at the same places, and a caller of `read` does not see
the added rows, because `read` finds its rows by the ports.

The second result of `opened` says which added output is which value. It is a tree with the shape of `calls()`: at each
call, the layer of the opened circuit for each layer of that definition that has a name, and one tree for each of its calls.
So a path is the numbers of the calls, from the top, and then a layer of the definition at the end of them. Each layer of a
definition at a call has one path, and two paths may lead to one output, as a value does that goes into a call. Two calls of
one definition have two numbers, two layers with one name have two `Id`s, and a layer with two names is one value. A program that goes over `calls()` goes down the tree beside it and reads no text. A call at many
places is one path, with a row that has a place for each of its copies, those of the first copy first, as §4 says. The
added rows have the kind of their layer and no Rust type: a program finds the kind in the `Record`. A call of an opened circuit gives
the outputs of its types, as a call of the circuit does.

A value inside is what its equation gives at that tick, in the run and in the module, also when nothing hears it. The
module skips a layer that only an untaken side of a choice hears, and an output is heard, so the opened module works it out
and pays for that. Where a definition says that it has no value, as `ln` does of a number below zero, the added output is
still what its equations give, which can be any number. A program that shows it has to leave that sample out: at a rest,
this is often so inside `power`. A value on another clock than the one a program plays is in the records of its own clock.

`Compiled` has what a circuit costs in memory and in bytes: the length of its state, `free` with the rows of its loops,
and the length of its module. `crates/circuits` writes the bytes of the module itself, because the compiler needs few
instructions and seven sections. The core has the instructions of the wiring, and a set has its own. The tests run a
module in `wasmi`, an engine in Rust, so `cargo test` needs no browser. Two things limit a large circuit. Each layer has
local variables of its own, for eight places at most, and more where one hears another in runs of its places, and V8
refuses a function with more than 50,000: 220 keys that are called one by one load there, and 300 do not. And the time
to compile grows with the cube of the number of choices inside each other, at one place or at many: 1,000 took 0.7
seconds at one place and 1.4 at 48 in a release build. The 88 keys above take less than a tenth of a second.

The delay and the work of a definition could be found once and used at each call. They are not, because that would be a
second account of a call beside `written_out`. The price is that each question writes the circuit out, and a definition that
calls another twice, and that one another, doubles at each level. The run has that size too, so only a circuit too large to
run is too large to ask.

**An `Id` belongs to the circuit that gave it.** A circuit with calls and the same one written out are two circuits, and one
layer has another number in each. `layers`, `inputs`, `outputs` and `delay` speak of the circuit they are asked of.
`Circuit::same` speaks of two circuits that are written out, so its answer has these two circuits beside the layers, and
nobody has to find out which ones they are. Rust does not refuse an `Id` of another circuit: that would take a type for each
circuit, and every author would have to write it.

**One definition can be changed from outside.** `circuit.replace(&old.becomes(&new, signals))` puts `new` wherever `old` is
called, at any depth, and gives the change of the circuit that calls it. Both have the type of the definition, so the inputs
and the outputs of each call still fit. `old` is found by being equal, so it is given with the same name, the same names of
inputs and outputs, and the same body, and a circuit that does not call it stays as it is. Two things follow. One function of Rust that is called on two clocks is two definitions, and each
is replaced by itself. And a definition is another one once something that it calls is replaced, so replace the caller first.

**Two readings close the loops after the fold.** Both go on until nothing changes, and it is one function.

- **The delay from an input** is the shortest way through the cut delays, in the (min, +) of `Wiring`. A `delay` counts one
  tick and a `latest` counts one, over the ticks of all the clocks in the order in which they come. On one clock that is the
  delay of `Wiring`.
- **Which delays are the same.** A delay in a loop is a part of its own equation. So begin with all layers in one class,
  and part those that are written differently when each part is called by its class: another construct, another first
  value, another clock or another number of places. Go on, with the classes of the round before for what a delay hears,
  until a round parts nothing. What is left together has the same value at each tick. A `latest` is kept from tick to tick
  too, so it has a class as a delay has. An input is the same as itself alone. The classes are those of the circuit written
  out. So equations that are moved into a definition are in the classes that they were in.

**The same number means the same bits.** This is what the set of numbers says when it is asked. `-0` and `0` are two first
values and two numbers in an equation, though `<` cannot tell them apart: `1 / x` can. A NaN is the same as each other NaN,
since its bits are not promised.

What follows:

- **One way in: Rust.** A circuit is written with values of Rust that stand for signals, and what comes out is this syntax.
  There is no parser. The kind, the places and the clock of a signal are in its type, so Rust refuses what §3 and §5 refuse.
  A choice is a function of three signals, so the hammer is written the same way as the string. A name for a later
  definition is only given by a `delay` or a `latest`, so a loop without one cannot be written. A circuit that replaces a
  `clocked::Circuit` written by hand is held to that Rust by its samples, until that Rust is deleted. The string above is

  ```rust
  p.feedback((delay(0.0), delay(0.0)), |(v, s)| {
      let hit = s - kick;
      let out = v * sin + hit * cos;
      ((v * cos - hit * sin, out), out)
  })
  ```

  where `v` and `s` are the values one tick earlier, and what the function returns first are the same two for the next tick.
- **The text is a reading.** A circuit can be written out as the equations of this note, for a reader.
- **A circuit is asked as its `Definition`**, which is what it is without the types of its ports, and a `Circuit` derefs to
  it. `calls` gives each `Call` with its `definition`, the layers that its `inputs` hear and those that are its `outputs`,
  so a reading that goes on into what a circuit calls is one function of a definition. `names` gives the layers that the
  text names, and `equations` the text of one definition, without those that it calls (the law is in §7).
- **A call is a call of a function in Rust.** `middle.power(half)` is written so. The body of the function says
  `define("power", (("x", "y"), "out"), (x, y), |_, (x, y)| (y * x.ln()).exp())`, and Rust refuses a body that uses a signal of
  the caller. The body runs at each call, and what it gives is compared. So when one function gives other equations at its
  second call, because of a number it was given, that is a second definition, and the text calls it `power2`. Two functions
  that give one name to other equations are two definitions for the same reason. A function without `define` leaves its
  equations where it is called, as `positive` does in §6.
- **`named` names a value**, in a definition as in a circuit. A call has the name of what it calls. An output of a call that
  needs a name and was given none has the name that it has in the definition. Where a definition has several outputs, the
  text writes `a, b = f(x)`, and `_` for one that nothing hears.
- **`Wiring` becomes a reading.** It is this syntax with what the operations do forgotten, so it is computed and not a second
  description.
- **A page stays outside.** It hears events and talks to a store. Turning it into a `clocked::Circuit` need not wait for this
  language.
- **Names mean nothing to the circuit and much to its reader.** `Circuit::same` does not read them. The text and the diagram
  keep them, to group what is shown.

**Changing a circuit while it runs.** A person who writes another equation for `turn` while the string sounds means this: `turn`
is one signal, which the old equation gave until now and the new one gives from now on. A `delay` of `turn` says what `turn`
was one tick ago, and it does not ask which equation gave it. So at the tick after the change

```text
turn          = the new equation
delay x turn  = what the old equation gave for turn one tick ago
```

and this is the whole meaning. The program that changes a circuit says which signals have another equation, as a map from a
layer of the new circuit to the layer of the old one that it was. Everything else follows from the classes: **in the new
circuit, what hears a signal with another equation is compared as if it heard the old signal.** A delay of the new circuit
that is then in one class with a delay of the old one is that delay, and goes on with its value. If the signal with another
equation is a delay itself, also one that a call gives, it goes on with its own value too. Another delay hears a signal that
was not there, and begins at its first value. All this is so for a `latest` as well: it keeps what its part gave last, and
that stays until the clock of the part ticks again.

A layer of the new circuit is one signal for all that hears it. A program that gives two old signals one equation writes
that equation twice, when each is to go on. And where the new equation of a signal is an input or another signal alone, as
in `hit = far`, the program calls a definition that gives its input, because the output of a call is a layer of its own. An
input of a definition is a signal of that definition too, and not of the caller that puts something in.

With no pair this is the rule of the classes, and it serves two circuits that Rust wrote apart, or equations that moved into a
definition. `replace` needs nobody to name a pair: an output of a call is one signal of the caller, whichever definition is
behind it. So each delay outside the definition goes on, and the rule of the places follows from that of the classes. In §6
another line in `power` changes one signal of the hammer, and all seven delays of the key go on. For an equation inside a
definition with delays, the change of that definition names the pair, and `replace` carries it into each call.

The classes alone do not say which of two delays is which when they are written the same. In a circuit that was never changed
they have one value. After a change they can have two: a right channel that got the equation of the left one went on with its
own value. So the delays of a class are taken in the order of the table, the first for the first. A circuit that takes the
place of itself then keeps all it has, also after other changes. When the new circuit has fewer of them, the first ones go
on, because the two circuits do not say which of them is gone. The program says it, with the one that stays as one of its
pairs.

This is built as one value. `old.becomes(&new, signals)` is a `Change`. One function of it says which delay of the new circuit
goes on with which of the old one. Two readings of that answer make the change: `Change::run` goes on from a run, and
`Change::rows` says which bytes of the state of the old module go to which of the new one. An audio thread gets the new
module ready to play, copies these bytes between two blocks, and plays it. It compiles nothing and allocates nothing. The
laws are tests on the random circuits, with a change at one tick and the way back at a later one:

```text
run (c at 0, d from t on) = meaning (each equation as c has it before t, and as d has it from t on)
play after rows           = run after the same change
```

A circuit that takes the place of itself, and a layer that does not hear the change, are cases of the first.

Nothing fades. A signal whose value is another one at the change steps there, and what it goes into steps with it. A page that
must not click changes an equation where both forms give nearly the same value, or changes an input over some time.

The new circuit is one that Rust built while the old one played. A knob is an input, so turning it changes no circuit.

## 9. In this order

0. Done: the syntax, the signals in Rust that build it, its text, and the readings run, delay, work and classes, with the
   laws of §7 as tests on random circuits, and §6 against its Rust. The core knows wiring, a use brings the operations (§8),
   and the laws hold over two sets. A box waits until a program needs one.
1. Done: definitions and calls inside a circuit, first order and without recursion, so that `power(middle, half)` stands in
   the text and one function can be changed in one place (§8).
2. Done: the compiler to WebAssembly, a block at a time, with places and `sum` in lanes (§8). It was to go on only if the
   compiled `key` gives the samples of the Rust, and takes at most twice its time, both at rest and in contact. It gives
   them, and takes 1.04 and 1.07 times its time (§7).
3. The looper's page: the equations of a string beside its sound and its diagram, with the signals on its wires. Nothing
   is typed in.
4. Done: a fulfillment and what it judges, in one arithmetic (§11). It brought no set and no construct.
5. Done: a definition called at each of many places, each with its own state, compiled as one loop (§4, §8). It brought one
   function, `Sheet::call_each`, and no construct. The 1,293 groups of the looper's strings are a module of 1,250 bytes and
   take as long as the Rust (§7).
6. Done: a hammer for each key, which hears the partials of its key alone, where keys have different numbers of partials (§4).
   It brought one type, `Spans`, and no construct: one value in each place became the value of the run that a place belongs
   to. With 88 hammers on the 10,344 partials of the looper the circuit takes 1.6 times the time of the Rust while the
   hammers rest, and half of it while they are on their strings (§7). It was to take at most twice. For that a loop skips a
   side of an `if` that no place of the eight needs, and a `sum` is added up in the loop over its places (§8).
7. Done: a loop goes past a run whose owner is silent (§4, §8). It brought no function, no type and no construct: the author
   writes an `if` on the truth of the owner. The 88 keys take 0.9 µs a tick at rest and 2.5 with ten of them held, where
   they took 8 (§7). With all dampers up nothing rests and they take 8.9. The same rule now serves a truth of the whole
   circuit and a sum beside other work: an `if` on one saves its side where it is not wanted (§8).

8. Done: a circuit takes the place of another while it runs (§8). It brought one type, `Change`, and no construct. The page of
   item 3 is where a person is to do it.

## 10. Not taken

- **A clock made by a condition**, `a when c`, as in Lustre. `if` and `delay` say a signal that holds, and a second clock in
  one sound would need rules for which signals may meet.
- **State that exists only in one case**, as Rust's `Option<Flight>`. It would save the five `if flies` of §6, and then a
  definition inside a case could not be moved out of it.
- **Functions as values, and recursion without a bound.** Without them the work of a tick has a bound that is known before
  the circuit runs.
- **Connectors, pages and stores in this language.** They read text and talk to others. They stay Rust, and a circuit sees
  what they give as inputs.

To read: Caspi, Pilaud, Halbwachs and Plaice, *LUSTRE* (1987), names as streams and `pre`; Liu, Cheng and Hudak, *Causal
Commutative Arrows* (2011), one function and its delays as the normal form; Elliott, *Compiling to Categories* (2017), one
circuit with several readings; Swierstra, *Data types à la carte* (2008), one functor for the wiring and one for the
operations; Hopcroft, *An n log n algorithm for minimizing states in a finite automaton* (1971), the
classes of §8.

## 11. A fulfillment beside what it judges

A term of the Prodrome says how well something stands: `fulfillment(term, now, env)` is a number from 0 to 1, or nothing. The
question is whether this language can say that too, so that one compiled module holds a thing that moves and the judgment of
it. It can, with the numbers of §5 and the seven constructs of §1.

**A term is a circuit whose input is the time.** A layer of a term reads its children at `now` or at another time that it
works out from `now`. So a child is a function from a time signal to a value, and a layer that reads it elsewhere calls that
function with another signal. No reading of a term needs a `delay`: a term has no state.

| Construct | As a function of the time `t` | In the language |
|---|---|---|
| `Flat v` | `v` | a constant |
| `Absent` | nothing | the truth `false`, beside any number |
| `Decay` | 1 before the start, 0.98 before the window, then a line down to the deadline, then its end | three `if` on `t`, and a line |
| `Curve` | a line between each two landmarks, level outside them | an `if` for each landmark |
| `Conj`, `Mean` | the power mean of the children at `t` that have a value, each taken as at least 0.001. A `Conj` of no children is 0.5 | a function, which calls `power`, or `exp` and `ln` when `p` is 0 |
| `Least` | the least child that has a value | an `if` for each child |
| `Offset`, `OffsetBy` | `x` times (1 less the size of `d`), plus `d` where it is above 0 | the definition `offset`. In `OffsetBy` its `d` is a signal |
| `Gate` | the larger of the body and 1 less the gate | an `if` |
| `Importance w` | `x` to the `w` | `power`, and 0 for 0 |
| `Shift d` | the child at `t + d` | the child with another input, and no delay: nothing is heard early or late, because the only input is the time |
| `Periodic` | the child at `t` folded into one period | the same, with the remainder written with `floor` |
| `Piecewise` | the piece in force at `t` | an `if` for each knot |
| `Within` | the power mean, as above, of the child at 65 times from `t` on | 65 calls of one definition |
| `After` | the child, moved by how late the event came; before that, another child; 1 when it was cancelled; the least of these when devices disagree. What it needs says nothing about the value | the same, and what happened is an input: whether the event is done or cancelled, and when |
| `Recur` | the child, moved to the last tending; before the first, another child | the same, and the last tending is an input. See the limit below |

**A window is no look ahead.** `Within` asks about times that have not come, but it asks a function of the time, and that can
be worked out for any time. What nobody knows is what will happen, and that is not in the term: it is an input, which says
today's knowledge. `fulfillment` does the same with what its `Env` holds.

**Nothing is a truth beside the number, and not a kind.** A kind "number or nothing" would need its own `+`, `<` and `if`,
and each of these would have to say what nothing does. The terms say it differently at each layer: a mean leaves the member
out, an offset stays nothing, a gate that is nothing is no gate. So it is said there, with `if`.

**"The same" is an equal number without a power, and a bound with one.** Times are `f64` that count whole microseconds from
1970. They are exact up to 2^53, so each time that a term is read at has to be from 1684 to 2255, and no two times that it
compares may be more than 285 years apart. Every operation on them and on the values is then one that Rust and WebAssembly
round in the same way, in the order of `fulfillment`, and the bits are the same but for the sign of a 0: where `fulfillment`
keeps a `-0`, the circuit may say `0`. A power is not such an operation: `fulfillment` takes `powf` of the platform, whose
last bits the platforms do not agree on, and this language has its own `power`. So a term with a `Conj`, `Mean`, `Within` or
`Importance` is held to a bound. The last step of a mean takes the power `1/p` and makes an error in its sum so many times
larger, and `Importance w` makes an error below it up to `w` times larger. The bound therefore belongs to a range of terms,
and grows with the layers. The law draws terms of up to three layers over a leaf, with a `p` of 0 or of 1/16 to 32 in size,
weights from 0.1 to 5 and `w` from 1/4 to 8, and holds them to 1e-12. `Importance 8` twice over a `Conj` with a `p` of -1/16
is 1e-13 away. Outside this range nothing is promised: with a weight of 1e300 and a `p` of -32 the sum is infinite, and the
circuit gives no number where `fulfillment` gives 0. Nor is it promised for an `Importance` below 1 of a number that is
almost 0, because a root makes a small error there large. Whether there is a value has no bound: it is the same.

**The judgment stands in the module of the thing.** `crates/prosopon-balancingpole/tests/judged` has the fold, its laws, and
this circuit: the pole of `balancingpole` on its cart, pushed by a motor but without the finger and the brake, and a term that
says how well it stands. The term is a mean
of how upright the pole is, with the weight 3, and how far the cart is from the ends of the rail, with the weight 1, and it
is lenient for the first second. The pole keeps its state in delays and the judgment keeps nothing. The run gives what
`fulfillment` gives at each tick, within the bound, and the compiled module gives the bits of the run. The definitions
that it calls stand after it in its text, and are left out here:

```text
judged(newtons: f64, now: f64) -> place: f64, lean: f64, upright: f64, centred: f64, good: f64, judged: truth
  speed    = delay 0 moves
  x        = delay 0 lean
  spin     = delay 0 (if lies then 0 else turns)
  sin, cos = turned(x)
  free     = 1.5 * (9.81 * sin)
  push     = newtons + 0.1 * spin * spin * sin
  driven   = speed + 0.001 * (push - 0.1 * free * cos) / (0.8 - 0.15000000000000002 * cos * cos)
  ahead    = delay 0 place + driven * 0.001
  stops    = if ahead > 1.2 then true else ahead < -1.2
  moves    = if stops then 0 else driven
  turns    = spin + free * 0.001 - 1.5 * cos * (moves - speed)
  leans    = x + turns * 0.001
  lies     = if leans > 1.5707963267948966 then true else leans < -1.5707963267948966
  place    = if ahead > 1.2 then 1.2 else if ahead < -1.2 then -1.2 else ahead
  lean     = if leans > 1.5707963267948966 then 1.5707963267948966 else if leans < -1.5707963267948966 then -1.5707963267948966 else leans
  upright  = 1 - (if lean > 0 then lean else 0 - lean) / 1.5707963267948966
  centred  = 1 - (if place > 0 then place else 0 - place) / 1.2
  out      = offset(centred, 0.5)
  judged   = if true then true else if true then true else false
  out2     = power((0 + (if true then 3 * power(if upright > 0.001 then upright else 0.001, -2) else 0) + (if true then 1 * power(if out > 0.001 then out else 0.001, -2) else 0)) / (0 + (if true then 3 else 0) + (if true then 1 else 0)), -0.5)
  good     = if true then offset(out2, if now > 1772323200000000 then (if now > 1772323201000000 then 0 else 0.3 + (-0.3) * ((now - 1772323200000000) / 1000000)) else 0.3) else out2
```

`if true` stands there because the pole always has both values and this language does not work out what is constant.

**What it cannot say:**

- *A signal at another time.* A term may refer to the thing it judges, by a `Ref`. Its value is known at this tick only, so
  a `Ref` below a `Shift`, `Within`, `Periodic`, or the moved child of `After` and `Recur` says what it says now: the term is
  read with each `Ref` replaced with its present value. The past of a signal could be kept by delays, as many as there are
  ticks in the longest look back. Its future could not be kept by anything. This is a limit of what is judged and not of the
  language.
- *A history without a bound.* `Recur` below something that moves back in time asks for the last tending before then, and
  that is an earlier one than the last. An input has a size, so a circuit is given one tending. It gives what `fulfillment`
  gives when nothing above the `Recur` moves the time, or when there was only one. An `After` is given one completion and
  one cancellation. Two devices that completed an event at different times are the same limit, and so is one device that has
  it open while another completed it, where `fulfillment` also reads the child for an open event. More of them are more
  inputs, up to a number that the author picks.
- *A window over a large term, compiled.* The fold writes 65 calls and the compiler writes out each, so a window has 65
  copies of its term. A `Decay` without a start has 30 layers. A window over it has 6,525 with a `p` of 0 and 11,595 with
  another, and a window over a mean of three of them, both with a `p` of -1, has 53,650. V8 refuses a function with more
  than 50,000 local variables (§8), and `wasmi`, the engine of the tests, more than 30,000. The run has no such limit. One
  call at 65 places (§4) would have one copy of the term. It needs the 65 times as one row, and a row of numbers that differ
  from place to place is an input, so the circuit would have one more. The fold does not do so.
- *A list as an input of a definition.* The ports of a definition are in its type, and how many members a mean has is in the
  term. So a mean is a function of Rust that writes its equations where it stands, and calls definitions for its powers.
- *The ends of the calendar.* `fulfillment` stops a time there. The circuit does not, and is exact in the years above only.
