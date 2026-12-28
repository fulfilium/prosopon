# A language for machines

What a machine does is Rust today, and only the compiler sees it. This note gives it a syntax, so that one definition can
be run, drawn, counted, changed and compiled for another target. Nothing of it is built. A trial outside this repository
tested what §6 says it did.

```text
string(cos, sin) : kick -> out
  v   = delay 0 (v * cos - (s - kick) * sin)
  s   = delay 0 out
  out = v * sin + (s - kick) * cos
```

## 1. What it means

**A name is a whole signal, and `=` is equality.** A signal on a clock is a function from that clock's ticks to values. A
name and its definition can stand for each other anywhere. There is no next value and no assignment. A program is a
function from its input signals to its output signals, whose value at a tick depends on no later input: a machine, as
[design-machines.md](design-machines.md) §1 has it.

| Construct | Its value at tick `t` |
|---|---|
| a number `x` | `x` |
| `a + b`, and the other operations | the operation on the values at `t` |
| `if c then a else b` | `a` at `t` where `c` holds at `t`, else `b` at `t` |
| `delay x a` | `x` at the first tick, then `a` at `t - 1` |
| `latest x a`, where `a` is on another clock | `a` at that clock's last tick before this one, or `x` when there was none |
| `sum n < N: e` | the sum of `e` with `n` put to 0, 1, …, in the order that `Together` states |
| a call `f(p) a` | `f`'s output, with `p` and `a` in their places |
| a box | what a machine in Rust puts out; the syntax knows its name and its delay |

An equation may use any name of the program. A name that needs itself in the same tick is refused: a loop passes a
`delay`, as in §15 of that note.

## 2. Choices

`if` chooses between two values, not between two programs. Both sides live all the time, so a delay on the side that is not
heard goes on. That is what lets a definition be put in the place of its name inside an `if`. A side without delays need
not be worked out when it is not heard, and nobody can tell.

A signal that holds is an equation: `held = if c then x else delay 0 held`.

**Starting again is a rewrite, not a construct.** To start `e` again when `r` holds, put
`if r then x else delay x a` for each `delay x a` in `e`. The law is that from such a tick on, `e` is a new `e` that hears
the inputs from there. In Rust this is `Reset`, written for each machine by hand. Here it is one function on the syntax.

## 3. Different clocks

Each name has one clock. An operation on two clocks is refused, and `latest` is the one way across. Which tick comes
before which is not in the program: a sound card and a display decide it. So **the order of the ticks is one more input**,
and the meaning is a function of the inputs and that order. Substitution holds across clocks for each order, and a replay
needs the order or what each crossing read, as it does today.

A `queue` stays outside. It refuses when it is full and it leaves a value until it is due (§4 of that note), so it belongs
to the runner, which gives a program what is due at a tick as an input. No program in this language needs one inside yet.

## 4. Strings that come and go

They need nothing new. An instrument with a string for each key is `sum n < KEYS`, a product whose size is known, and the
looper already holds its strings so. What comes and goes is only whether a string sounds.

A place that sleeps costs nothing, and the syntax says when that is allowed. If each delay is at its first value and the
input is 0, put those numbers in the equations: when each delay gets its first value again and the output is 0, the place
can be left out until its input is something else. A compiler can check this for each program, and today a person
does. Two things to know: a number that decays never arrives at 0, so a program that wants to sleep says from where on it is
silent, with an `if`; and what comes back can be `-0`, which a sum that starts from `0` does not show.

A list whose keys a store decides, such as the rows of a page, is not this. It is `Keyed`, in Rust, and stays a box.

## 5. The operations

`+ - * / sqrt`, `min`, `max` and comparisons, each as WebAssembly and Rust both define it to the last bit. Sines, exponentials and powers are
definitions in the language, from these. The platforms do not agree on their last bits, and the strings write their own for
that reason already.

A program is generic in its number, as a machine over a `Scalar` is, and one program has one kind of number.

**What a fulfillment shares with this.** Its terms have no plain arithmetic: they are means, offsets, curves and deadlines.
So there is no common construct to take out. What they can share is the target. A term is folded today to a number at one
time, and the same fold can give the syntax of a program whose input is the time. Then one definition of each mean and
offset serves the store and the compiled program, and the law is that both give the same number. This is the second use in
§8, and it needs the powers of this section first.

## 6. What was tried

Each value was compared bit for bit.

| Law | Tried on |
|---|---|
| a program read from text and compiled is the machine in Rust | the string above: a module of 99 bytes, 48,000 samples |
| a run that keeps one number for each delay and each crossing gives the meaning of §1 | 4,000 random programs on two clocks, each with a random order of ticks |
| a definition can take the place of its name | the same programs |
| starting again, as a rewrite, is a new life | 4,000 random programs on one clock |
| a string at rest that hears 0 stays at rest | 100,000 pairs of factors, equal but for the sign of zero |

A crossing that reads one tick too old and a restart that begins at the wrong number both fail them. Not tried: `sum` in a
compiled program, a box, `sqrt` and `/`, the speed of any of it, and a program that changes while it runs.

## 7. The syntax as a type

One layer, `Layer<A>`, has a case for each construct with `A` in the places of its parts, and a program is a table of
layers with a name for some of them. A loop goes through a `delay`, so with the delays cut open the table has no cycle
and **every reading is one fold over the same layer**: the run, the text, the diagram, the delay from an input, the work and
the memory of a tick, the hash, WebAssembly. A new tool is a new algebra and touches no other.

- **Two ways in.** The text has a parser. A machine that Rust writes over a `Scalar` gives its syntax when it is run once on symbols, which
  is how a test holds the two together. Such a machine takes its input as the same kind of number.
- **`Wiring` becomes a reading.** It is this syntax with what the boxes do forgotten, so it is computed and not a second
  description.
- **`derive(Part)` gives equations whose parts are boxes.** A page's program hears events and holds values that are not
  numbers, so it stays a box, and turning a page into a machine need not wait for this language.
- **Names mean nothing to the program and much to its reader.** The hash leaves them out. The text and the diagram keep them, to
  group what is shown.

**Changing a program while it runs.** State goes with a definition and not with a name. A delay whose definition did not
change, nor anything it depends on, has the same value in the new program as in the old one, so it is kept. A changed delay
starts at its first value, or is played again from the recorded input. A knob is an input, so turning it changes no program.

## 8. In this order

1. The syntax, its text with a parser, and the readings run, delay and work, with the laws of §6 as tests on random programs.
2. The compiler to WebAssembly: a block at a time, `sum` in lanes. It is measured against the bank of strings in Rust. **The
   hammer is the test of the language**: it flies, touches and falls back, and has a power in it. If it reads badly as equations, this
   design is wrong and we stop here.
3. The looper's page: a string is typed, heard and seen, with the signals on its wires.
4. A fulfillment and what it judges, in one arithmetic (§5). If that takes many new constructs, the language stays a
   tool for sound.

## 9. Not taken

- **A clock made by a condition**, `a when c`, as in Lustre. `if` and `delay` say a signal that holds, and a second clock in one
  sound would need rules for which signals may meet.
- **Functions as values, and recursion without a bound.** Without them the work of a tick is a number that is known before the
  program runs.
- **Connectors, pages and stores in this language.** They read text and talk to others. They stay Rust, and a program sees
  them as boxes or inputs.

To read: Caspi, Pilaud, Halbwachs and Plaice, *LUSTRE* (1987), names as streams and `pre`; Liu, Cheng and Hudak, *Causal
Commutative Arrows* (2011), one function and its delays as the normal form; Elliott, *Compiling to Categories* (2017), one
program with several readings.
