# A language for circuits

What a `clocked::Circuit` does is Rust today, and only the compiler sees it. This note gives it a syntax, so that one definition can
be run, drawn, counted, changed and compiled for another target. `crates/circuits` has the syntax, the signals in Rust that
write it, its text, its run, starting again, the delay from an input, the work of a tick, and which layers of a changed
circuit are still the same. The compiler and the page are not built. §7 says what is tested there and what only a trial
outside this repository tried.

```text
string(cos, sin, kick) -> out
  v   = delay 0 (v * cos - (s - kick) * sin)
  s   = delay 0 out
  out = v * sin + (s - kick) * cos
```

## 1. What it means

**A name is a whole signal, and `=` is equality.** A signal on a clock is a function from that clock's ticks to values. A
name and its definition can stand for each other anywhere. There is no next value and no assignment. A circuit is a
function from its input signals to its output signals, whose value at a tick depends on no later input. It is boxes
joined by wires, with delays and loops: a box is an operation, a wire carries a signal, and the drawing of a circuit is its
string diagram. [design-circuits.md](design-circuits.md) §1 gives the same meaning to a `clocked::Circuit`, which is
written in Rust as a step; a circuit of this note is written with signals.

| Construct | Its value at tick `t` |
|---|---|
| a number `x` | `x` |
| `a + b`, and the other operations | the operation on the values at `t` |
| `if c then a else b` | `a` at `t` where `c` holds at `t`, else `b` at `t` |
| `delay x a` | `x` at the first tick, then `a` at `t - 1` |
| `latest k x a` | `a` at the last tick of the clock `k` before this one, or `x` when there was none |
| `sum n: e[n]` | the sum of `e` over the places `n`, down each of eight lanes and then across them, as `Together` adds: the place `n` is in lane `n mod 8`, and each lane and the sum of the lanes begin at `-0` |
| a call `f(a, b)` | `f`'s output, with `a` and `b` in the places of its inputs |
| a box | what a `clocked::Circuit` puts out; the syntax will know its name and its delay, and has no case for it yet (§9) |

`delay x a` is `latest k x a` where `k` is the clock that it is on: the last tick of its own clock before this one is
`t - 1`. The syntax has one case for both, and the text says `delay` where the two clocks are one.

An equation may use any name of the circuit. A name that needs itself in the same tick is refused: a loop passes a `delay`
or a `latest`, which both read an earlier tick.

A circuit has one list of inputs. A factor that never changes is an input like a knob. What does not depend on a tick can
be seen in the equations, so a compiler works it out once, and nobody has to declare it.

## 2. Choices

`if` chooses between two values, not between two circuits. Both sides live all the time, so a delay on the side that is not
heard goes on. That is what lets a definition be put in the place of its name inside an `if`. A side without delays need
not be worked out when it is not heard, and nobody can tell.

A comparison gives a truth, which is not a number. `if` takes it, and a `delay` may hold it. A signal that holds is an
equation: `held = if c then x else delay 0 held`.

**Starting again is an operation on a circuit, not on a term.** For a circuit `f` on one clock, `f` started again by `r`
gives at each tick what a new `f` gives that hears its inputs from the last tick where `r` held. This is said of the
function `f` and not of its text, so it does not matter how `f` is written. It needs no construct: put
`if r then x else delay x a` for each `delay x a` in the equations of `f` and of what it calls. What `f` is given as an
input is not `f`'s, and goes on. A term is not enough: `count = delay 0 (count + 1)` has its delay in the equation and not
in the word `count`. A circuit with a `latest` or a box inside is refused, because the rewrite does not reach what they hold.

## 3. Different clocks

An operation on signals of two clocks is refused, and `latest` is the one way across. It names the clock that it reads, so
`latest sound 0 c` means the same when `c` is replaced by its definition, also when that is a number. A name that is not on
the clock of its circuit says its own: `level on Frame = …`.

Which tick comes before which is not in the circuit: a sound card and a display decide it. So **the order of the ticks is
one more input**, and the meaning is a function of the inputs and that order. A replay needs the order or what each
crossing read, as it does today.

A `queue` stays outside. It refuses when it is full and it leaves a value until it is due (§4 of that note), so it belongs
to the runner, which gives a circuit what is due at a tick as an input. No circuit in this language needs one inside yet.

## 4. Strings that come and go

An instrument with a string for each key is a product whose size is known, and the looper already holds its strings so.
What comes and goes is only whether a string sounds.

**A name can have places.** `cos[8]` in the list of inputs is eight signals, `s[n] = …` is one equation for each place, and
`sum n: s[n]` puts them together. The size is in the type of the signal and is known before the circuit runs.

**A place at rest can be left out**, and the equations say when. Put 0 for what wakes it, the first value for each delay, and
"some finite number" for the rest, with `0 * finite = 0`. When each delay gets its first value again and the output is 0, the place
can be left out until something wakes it. The sum is then the same up to the sign of a zero. A compiler can check this for
each circuit, and today a person does. A number that decays never arrives at 0, so a circuit that wants to sleep says with an `if` from where on
it is silent.

A list whose keys a store decides, such as the rows of a page, is not this. It is `Keyed`, in Rust, and stays a box.

## 5. Numbers

There are two kinds, `f32` and `f64`, because the strings need both: the bank is narrow and the hammer is wide, and they
hear each other at each sample. `wide(x)` and `narrow(x)` go between them, and an operation on two kinds is refused. An
input or an output that does not say its kind is an `f32`.

**A number that is written down has its kind before anything is worked out.** In `x > 0 - 0.002` the kind goes from `x` into
the difference, and then the difference is worked out in that kind. In Rust that is how a literal gets its type, and the
syntax holds each number with its kind, so none is open there. Where nothing says a kind, as in `out = 1 / 3`, it is the kind
that `out` has in the type of its circuit. The text leaves the kind out where a number meets only numbers, as in
`if 0.1 < 0.2`, and it leaves out how many places a name or a `sum` has where the first line does not say it. It is for
a reader, and the syntax holds both.

The operations are `+ - * / sqrt`, `<` and `>`, and for `f64` also `floor`, `exponent(x)` (the power of two in `x`) and
`scale(x, n)` (`x` times two to the `n`). WebAssembly and Rust agree on each of them to the last bit, except on the bits of
a NaN, which are not promised, and which no operation can tell apart. `min` and `max` are not here, because the two do not agree on them. `if a < b then a else b`
says which one is meant.

**`exponent` and `scale` have a value for every number**, because both sides of an `if` are worked out. `circuits::numbers` has them.

- `exponent(x)` is the eleven bits of the exponent in `x`, less 1023. That is the power of two in every normal number, of
  either sign. It is -1023 for 0 and for the numbers below the normal ones, and 1024 for an infinity and for NaN.
- `scale(x, n)` is `x` times two to the largest whole number that is not above `n`, rounded once, as each operation is. So a
  very large `n` gives an infinity, a very small one gives a zero, and a zero and an infinity stay what they are with any
  of them. It is NaN when either of the two is.

WebAssembly has the bits of a number and an exact product with a power of two, so a function there gives the same.

Sines, exponentials and powers are definitions in the language, from these. The platforms do not agree on their last bits,
and the strings write their own for that reason already.

**What a fulfillment shares with this.** Its terms have no plain arithmetic: they are means, offsets, curves and deadlines.
So there is no common construct to take out. What they can share is the target. A term is folded today to a number at one
time, and the same fold can give the syntax of a circuit whose input is the time. Then one definition of each mean and
offset serves the store and the compiled circuit, and the law is that both give the same number. This is the second use in §9.

## 6. The hammer

The hardest thing to write that the looper has. It flies, touches, presses its felt and falls back, it has a power in it, and it
pushes the string that it hears. The strings are from `flooper`.

This is the text that `crates/circuits` writes for the hammer with its string, a group of eight modes:

```text
key(cos[8], sin[8], touch[8], mass: f64, root: f64, half: f64, give: f64, second: f64, strike: f64) -> out
  v[n]    = delay 0 (turn[n] + touch[n] * narrow(if flies then push else 0))
  hit[n]  = delay 0 s[n] - 0.001 * delay 0 out
  turn[n] = v[n] * cos[n] - hit[n] * sin[n]
  s[n]    = v[n] * sin[n] + hit[n] * cos[n]
  struck  = strike > 0
  flies   = if struck then true else delay false (if flies then pressed > -0.002 else false)
  speed   = (if struck then strike else delay 0 (if flies then speed - push / mass else 0)) - 9.81 * second
  deep    = if struck then 0 else delay 0 pressed
  wound   = if struck then 0 else delay 0 winding
  closing = speed - wide(sum n: touch[n] * turn[n])
  moved   = 1 / mass + give
  middle  = deep + 0.5 * second * closing
  touches = middle > 0
  near    = scale(middle, 0 - exponent(middle))
  above   = near > 1.4142135623730951
  m       = if above then near / 2 else near
  part    = (m - 1) / (m + 1)
  q       = part * part
  series  = (((((((((((0 * q + 0.043478260869565216) * q + 0.047619047619047616) * q + 0.05263157894736842) * q + 0.058823529411764705) * q + 0.06666666666666667) * q + 0.07692307692307693) * q + 0.09090909090909091) * q + 0.1111111111111111) * q + 0.14285714285714285) * q + 0.2) * q + 0.3333333333333333) * q + 1
  raised  = half * ((if above then exponent(middle) + 1 else exponent(middle)) * 0.6931471805599453 + 2 * part * series)
  whole   = floor(raised / 0.6931471805599453 + 0.5)
  r       = raised - whole * 0.6931471805599453
  series2 = 1 + (1 + (1 + (1 + (1 + (1 + (1 + (1 + (1 + (1 + (1 + (1 + (1 + 1 * r / 13) * r / 12) * r / 11) * r / 10) * r / 9) * r / 8) * r / 7) * r / 6) * r / 5) * r / 4) * r / 3) * r / 2) * r / 1
  stiff   = if touches then root * scale(series2, whole) else 0
  slope   = 0.5 * stiff * stiff * second + 0.15 * stiff * wound
  force   = (stiff * wound + slope * closing) / (1 + 0.5 * moved * second * slope)
  push    = if force > 0 then force * second else 0
  mean    = closing - 0.5 * moved * push
  wind    = wound + stiff * second * mean
  winding = if flies then (if touches then (if wind > 0 then wind else 0) else 0) else 0
  pressed = if flies then deep + second * mean else 0
  out     = sum n: s[n]
```

In Rust it is a function for the key, which has the string, and one each for `hammer`, `power`, `exp`, `ln` and `positive`, with
the operations of §5. A call leaves no equation of its own, so the text has what they do where they are used. The two series
are written by a `fold`.

`strike` is heard in `out` after one tick, and `cos` in the same tick, by `Circuit::delay`. A tick takes 237 operations, by
`Circuit::work`. A bank of eight counts eight for each of its equations, and both sides of an `if` count.

**When a name is worth writing.** A signal that is used once and has no name is written where it is used, and the text
calls a signal that is used twice `x`, or `x2`, when nobody named it. So a name is worth writing in two places: where a
signal is used more than once, and where its definition would hide the equation that uses it, as `series2` would hide
`stiff`. What the hammer puts out and what is left of its speed have no name in the text above, because the two equations
that use them read as well without.

**How it is said once.** The names are those of Rust's own `let`:

```rust
named! {
    let part = (m - 1.0) / (m + 1.0);
    let q = part * part;
}
```

is `let part = ((m - 1.0) / (m + 1.0)).named("part");` and the same for `q`. It takes `let name = signal;` and nothing else,
so an author has no new syntax to learn. A `let` outside it stays without a name. It costs one thing: rustfmt does not format
what is inside. Two other ways were weighed. `named!(q)` on a line after the `let` says the name twice again. An attribute on the
function that names every `let` is a rule that the line does not show, and it names what the text does not need.

The circuit gives each of 48,000 samples as the looper's Rust does, with four strikes, one of them while the hammer still
flew (`crates/circuits/tests/hammer`). In that Rust the three numbers of the hammer exist only while it flies. Here they are
always there, so five equations say `if flies`, or a hammer that left would fall for ever and its key would never be at rest.
That is the price of §2, and it is what to look at when judging how this reads.

## 7. What was tried

Each value is compared bit for bit. These are tests of `crates/circuits`, and `cargo test -p circuits` runs them:

| Law | Tested on |
|---|---|
| a run that keeps one number for each delay and each crossing gives the meaning of §1 | 500 random circuits on two clocks, each with a random order of 48 ticks |
| a definition can take the place of its name, also under a `delay` and a `latest` | the same kind of circuits |
| a circuit in which a shared value is written out at each use has the run of the one that shares it, and each copy is in the class of its original by `Circuit::same` | the same kind of circuits |
| a circuit started again is a new one that hears its inputs from there | 500 random circuits on one clock |
| the circuit of §6 is the looper's hammer on a group of eight modes, and its text is the one above | 48,000 samples |
| a change of one input from some tick on is not heard in a layer before that tick and the layer's delay from the input | the circuits on two clocks |
| what `Circuit::same` pairs has the same value at each tick, also within one circuit | the circuits on two clocks, each beside itself with one equation changed to a number or a truth |

One more test counts how many random circuits choose, cross and loop, and in how many the change of one equation parts some
delays and leaves others the same, because a circuit that does none of these proves little.

These were only tried, outside this repository:

| Law | Tried on |
|---|---|
| a circuit compiled to WebAssembly gives the samples of the same step written by hand in Rust | the string above: a module of 99 bytes, 48,000 samples |
| a string at rest that hears 0 stays at rest, up to the sign of a zero | 200,000 pairs of finite factors |

Not tried: places in a compiled circuit, places inside places, a box, the check of §4 by a circuit, and the speed of any of it.

## 8. The syntax as a type

One layer, `Layer<A>`, has a case for each construct with `A` in the places of its parts, and a circuit is a table of
layers with a name for some of them. A loop goes through a `delay` or a `latest`, so with those cut open the table has no
cycle, and a reading is one fold over the layer. The run of a tick, the text, the work, the memory and WebAssembly need no
more than that. A new tool is a new algebra and touches no other.

**Two readings close the loops after the fold.** Both go on until nothing changes, and it is one function.

- **The delay from an input** is the shortest way through the cut delays, in the (min, +) of `Wiring`. A `delay` counts one tick
  and a `latest` counts one, over the ticks of all the clocks in the order in which they come. On one clock that is the
  delay of `Wiring`.
- **Which delays are the same.** A delay in a loop is a part of its own definition. So begin with all layers in one class,
  and part those that are written differently when each part is called by its class: another construct, another first
  value, another clock or another number of places. Go on, with the classes of the round before for what a delay hears,
  until a round parts nothing. What is left together has the same value at each tick. A `latest` is kept from tick to tick
  too, so it has a class as a delay has. An input is the same as itself alone.

**The same number means the same bits.** `-0` and `0` are two first values and two numbers in an equation, though `<` cannot
tell them apart: `1 / x` can. A NaN is the same as each other NaN, since its bits are not promised.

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
- **A call leaves no layer.** It is a function of Rust, and the equations of what it calls stand in the circuit that calls it.
- **`Wiring` becomes a reading.** It is this syntax with what the boxes do forgotten, so it is computed and not a second
  description.
- **`derive(Part)` gives equations whose parts are boxes.** A page's circuit hears events and holds values that are not
  numbers, so it stays a box, and turning a page into a `clocked::Circuit` need not wait for this language.
- **Names mean nothing to the circuit and much to its reader.** `Circuit::same` does not read them. The text and the diagram keep them,
  to group what is shown.

**Changing a circuit while it runs.** State goes with a definition and not with a name. A delay of the new circuit that is in
one class with a delay of the old one takes its value. Another starts at its first value, or is played again from the
recorded input. The new circuit is one that Rust built while the old one played. A knob is an input, so turning it
changes no circuit.

## 9. In this order

1. The syntax, the signals in Rust that build it, its text, and the readings run, delay and work, with the laws of §7 as
   tests on random circuits, and §6 against its Rust. A box waits until `derive(Part)` gives equations, because nothing
   makes one before.
2. The compiler to WebAssembly: a block at a time, `sum` in lanes. **It goes on only if the compiled `key` gives the samples
   of the Rust, and takes at most twice its time, both at rest and in contact.** Otherwise the looper keeps its Rust, and
   the language is for drawing and trying.
3. The looper's page: the equations of a string beside its sound and its diagram, with the signals on its wires. Nothing
   is typed in.
4. A fulfillment and what it judges, in one arithmetic (§5). If that takes many new constructs, the language stays a
   tool for sound.

## 10. Not taken

- **A clock made by a condition**, `a when c`, as in Lustre. `if` and `delay` say a signal that holds, and a second clock in
  one sound would need rules for which signals may meet.
- **State that exists only in one case**, as Rust's `Option<Flight>`. It would save the five `if flies` of §6, and then a
  definition inside a case could not be moved out of it.
- **Functions as values, and recursion without a bound.** Without them the work of a tick has a bound that is known before
  the circuit runs.
- **Connectors, pages and stores in this language.** They read text and talk to others. They stay Rust, and a circuit sees
  them as boxes or inputs.

To read: Caspi, Pilaud, Halbwachs and Plaice, *LUSTRE* (1987), names as streams and `pre`; Liu, Cheng and Hudak, *Causal
Commutative Arrows* (2011), one function and its delays as the normal form; Elliott, *Compiling to Categories* (2017), one
circuit with several readings; Hopcroft, *An n log n algorithm for minimizing states in a finite automaton* (1971), the
classes of §8.
