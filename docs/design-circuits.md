# Circuits: state that lives over time

The abstractions Prosopon uses for state that lives over time, so that an application's state layout,
clocks and capacities are fixed when it is compiled. The clocked core of §13 is built: `crates/clocked`,
with its law kit. So is the scene crate, `crates/scene`. The first program on
them, a looper, is in [fulfilium/flooper](https://github.com/fulfilium/flooper). The numbers that chose
their forms come from `docs/design-circuits/measure`, a crate outside the workspace.

Two rules decide most of what follows. **Every state has exactly one writer**, the circuit that steps
it; every other part sees it only as a value given as input (Rust's rule: one unique borrow or many
shared ones). And **theory chooses the boundaries and states the laws; plain Rust writes the insides**:
structs, split borrows, boxed slices and bounded queues, never arrows, lenses or transformer stacks
(§3 measured those and rejected them).

## 1. Four domains

| Domain | Meaning | Structure | Role |
|---|---|---|---|
| Behaviour `B a` | `T → a`, the continuous time of one clock, no state | applicative; sampling at that clock's ticks is an applicative homomorphism | play heads, fades, animation |
| Causal log | a finite causal partial order of content-addressed changes | join-semilattice, monotone folds, rollback; non-monotone effects explicit as owed, claimed, outcome | decisions from several devices, offline, asynchronous |
| Circuit on clock `C` | a causal transducer `(ℕ → I) → (ℕ → O)` on C's ticks, plus a reading of its state | a category with products and feedback on one clock (§15): pipe, product, feedback through a one-tick delay | local real-time state, replayed bit for bit |
| Buffer `A ⇒ B` | a resampling of a stream on A into one on B | latest, queue | the only place nondeterminism enters, so what a replay records |

Each domain is one module boundary. A clock is a set of ticks t₀ < t₁ < …, named by a type; a
*periodic* clock has tₙ = n / RATE, and two clocks at one rate are two clocks (two sound cards drift). A
circuit's meaning is its discrete stream: a sound *is* its samples. `sample_C b = λn. b(tₙ)` joins
domains 1 and 3; a behaviour gives the same values at any rate, a circuit with state does not (an Euler
step differs at 60 and 120 Hz), so it runs on a **fixed step**, and replay is a law: the same build,
start state and recorded crossings give the same states, bit for bit.

**Two layers, never conflated.** *Layer 1*, durable shared decisions, is domain 2: the event-store
library's causal graph, its monotone readings and its laws. This framework does not re-implement it.
*Layer 2*, local clocked running state and drawing, is domains 1, 3 and 4. A `Store<M>`, `state = foldl
step s₀ log`, is the degenerate case of domain 2 whose order is total: one writer on one clock, such as
the looper's presses replayed into the audio circuit. It stays for that alone (replay of audio or
control). Decisions from two writers, an offline device or an asynchronous worker have no total order of
ticks, and folding them in arrival order corrupts state; they live in layer 1. **The bridge is a clock
crossing.** Layer 1 to 2: a versioned reading of the store, keyed by its heads, enters a clock through
`Latest` (the last version the store gave wins, §4) or `Queue` (each version in order). Layer 2 to 1: a circuit outputs a
decision, the event runner writes it to the local replica, and no circuit on a frame, audio or event
clock awaits its completion; the outcome comes back as a later reading.

## 2. Each piece of theory to one Rust mechanism

| Theory | Rust |
|---|---|
| the category's internal language | struct fields and split unique borrows; holds because ticks cannot be forged, a delay reads before it writes by type, and a pure product cannot forget a field (§3) |
| Mealy step, Moore reading | `Circuit::step(&mut self, Tick, In) -> Out`; `Readout::reading(&self)` |
| lens | the borrow of a field: two focused steps commute exactly when their parts are disjoint; fields get this free, dynamic columns need §6's rule |
| fold | a circuit whose output is `()` plus a reading; folds are applicative, so a product of folds is one pass over the input |
| lifecycle | `Reset::reset(&mut self)`, in place, allocating nothing |
| effects | data the runner interprets: bounded buffer operations on audio and frame clocks; host verbs and one decision on the event clock |

Wiring a reading into an input is always guarded: a reading taken during tick n reflects steps up to
n − 1, so it closes no same-tick loop. A reading takes no input, so caching it by state version or content
hash is sound by construction. A fold whose state is a monoid or a semilattice and whose step is a
homomorphism is incremental and cacheable by version. The framework needs no fold type of its own: a
fold over local inputs is a circuit with a reading, and a fold over decisions is the library's monotone
reading. Interface models use one or the other instead of mutable caches.

## 3. The circuit

```rust
pub trait Clock: 'static {}                          // a domain of ticks; a value is its driver
pub trait Periodic: Clock { const RATE: u32; }       // tick n at n / RATE s
pub struct Tick<C> { n: u64, .. }                    // Copy; no public constructor, no `next`
pub struct Ticks<C> { first: u64, len: usize, .. }   // one block's ticks; only a Runner makes one
impl<C> Ticks<C> {
    pub fn each<'a, I, O>(self, &'a [I], &'a mut [O]) -> impl Iterator<Item = (Tick<C>, &'a I, &'a mut O)>;
    pub fn split_at(self, mid: usize) -> (Ticks<C>, Ticks<C>);
}

pub trait Circuit {
    type Clock: Clock;
    type In<'t>;
    type Out;
    fn step(&mut self, tick: Tick<Self::Clock>, input: Self::In<'_>) -> Self::Out;
    fn run<'t>(&mut self, ticks: Ticks<Self::Clock>, input: &[Self::In<'t>], out: &mut [Self::Out]) where Self::In<'t>: Copy;
}
pub trait Readout: Circuit { type Reading; fn reading(&self) -> Self::Reading; }
pub trait Reset { fn reset(&mut self); }
pub struct Prev<T> { rest: T, last: T }   // fn feed<O>(&mut self, f: impl FnOnce(T) -> (O, T)) -> O
pub struct DelayLine<T> { rest: T, values: Box<[T]>, at: usize }   // feed likewise, over len ticks
```

`Ticks::each` panics unless both slices are as long as the block, as `copy_from_slice` does: a block
holds one input and one output a tick, and slices cannot say they are as long as each other. A delay keeps
its rest value, so `Prev` and `DelayLine` reset like every other part.

**Three holes closed.** *Ticks.* `Tick::next` was public, so a circuit holding one tick could make later
ones. Only a runner makes ticks now; an overriding `run` gets them from `Ticks::each`, capped at the
block's length and counted from the input's place, which keeps the loop tight. A `Tick` is still `Copy`,
since both parts of a product need it, so a parent can step one child twice at one tick; no type stops
that. *Delays.* `Prev` had `get` and `set`:
a caller could set first (a same-tick delay) or never. Its one access is now `feed`, which is the
feedback primitive itself, `(oₙ, zₙ) = f(zₙ₋₁)`. The brief asked for `exchange(next) -> T`; that is
`feed(|p| (p, next))`, and the looper's smoother needs `zₙ₋₁` before it can say `zₙ`, which `exchange`
cannot express, so we did not add it. Several siblings read one delay by stepping inside `f`: the closure
borrows their fields apart from the delay's, so no two-phase type is needed. *Products.* A plain struct
lets an author forget to step a field; a struct that derives `Part` on every tick (below) cannot.

**Composition and its laws.** *Pipe* `a ▷ b` has state `S_a × S_b`, and `⟦a ▷ b⟧ = ⟦b⟧ ∘ ⟦a⟧`. *Product*
`a ⊗ b` steps both on their own inputs. Pipe is associative with the stateless identity as unit; product
is associative, up to reshaping records, and a record of one field is that field; they interchange: `(a ▷ b) ⊗ (c ▷
d) = (a ⊗ c) ▷ (b ⊗ d)`. *Feedback* needs a new state, the delay, so it is the third primitive, and the
delay slides across a stateless map on its wire. `Pipe<A, B>` and `[M; N]` implement `Circuit`,
`Reset` and `Readout`, read as a `PipeReading { first, second }` and as the array of the parts' readings; a product of parts that differ is
a struct, whose fields are named (below), and there is no pair of circuits, since a part known only by its place
loses what it means. An array stays where the parts are interchangeable and the index means nothing else, as the
voices of a looper do; a list keyed by identity is a `Keyed`. An author mostly writes calls (`let y = self.a.step(t, x); self.b.step(t, y)`).

**The same product in columns.** Thousands of small equal parts, as the partials of a string
instrument, are the product `i ↦ Mᵢ` again, and stepping each whole is only one way to hold it. A
program writes its circuit over a `Scalar` `X`, which can be added, subtracted and multiplied and
nothing else. At `X = f32` it is one circuit. At `X = Lanes` it is eight, whose equal fields lie side
by side. `Lanes` is a function from eight places to `f32`, and its arithmetic is `f32`'s at each place,
`(a + b)[i] = a[i] + b[i]`; the code cannot compare values or reach another place, so place `i` of the
circuit at `Lanes` is the circuit at `f32`. `Together(&mut circuits)` gives one input to all and adds
their outputs: `(x ↦ (x, x, …)) ▷ product ▷ sum`. Addition of `f32` does not associate, so the order of
the sum is part of the meaning: down each lane from the first group to the last, then across the eight
lanes from the first. A circuit that branches on its values cannot be written over a `Scalar`; its
product is the array or the pool. Where the count is no multiple of eight, the program fills the last
group with parts that put out 0.

**Plain wins, with one helper.** The measurement crate (at 2281abb; its looper has since moved to the
core's example) wrote the looper (record, stop, overdub, play, a slewed gain, a meter) and its painter three ways: **wired** by combinators handed their state;
**held**, `fn step(&self, state: &mut Self::State, input)`; and **plain** structs. They are one looper
at every tick and cost the same; wired reads worst and ran five times slower in debug; held splits each
circuit in two types (§6 reconsiders it). For a record that is a **pure product**
(every field stepped once a tick: channel strips, a bank of loops), `#[derive(Part)]` with `every_tick` is the form, "a
structure of circuits to a circuit of structures":

```rust
#[derive(Part)]
#[part(clock = Audio, every_tick)]
pub struct Loops { kick: Take, bass: Take, voice: Take }
let LoopsFields { kick, bass, voice } = self.loops.step(t, LoopsFields { kick: (mic, k), bass: (mic, b), voice: (mic, v) });
```

It writes one record generic in a type for each field, `LoopsFields<Kick, Bass, Voice>`, named at the fields' inputs
(`LoopsIn<'t>`), outputs (`LoopsOut`) and readings (`LoopsReading`), with the step, the reading and the reset; a
missing field is ``missing field `bass` in initializer of `LoopsFields` ``. It takes no lent store, and writes no
`Part`, since a `Part` takes one event. Routing on the event clock is derived (below). The form generic over a shape through a GAT went: it wrote the same step by hand.

**Parts that hear each other.** The record above and `Pipe` are two cases of one struct: each field says what it hears,
the inputs of the struct and fields above it, or a function of them, and the struct says its output.

```rust
#[derive(Part)]
#[part(clock = Audio, every_tick, input(dry: f32), out = |dry, echo| -> f32 { dry + echo })]
pub struct Echo {
    #[part(from(dry))]
    line: Held,
    #[part(from(line))]
    echo: Quieter,
}
```

The step is one `let` a field, in the fields' order, so it is the one a person would write. A field that hears itself or
one below is refused, as is an input that nobody hears, or a part that nobody hears and that gives anything but `()`: feedback is still a `Prev` inside one part. A function
takes the wires it names and captures nothing. Such a struct writes `Circuit` alone: no `Readout`, `Reset` or `derive(..)`.

**A description of a circuit.** `Circuit::wiring` gives a `Wiring`: a circuit's name and clock, and either a box with how
late its answer is from each input, or its parts by name, who hears whom, and what the answer is made of. It is the
equations of the step with what the parts do forgotten. A delay is `After(n)` ticks or `Never`; along a path delays add,
and of two paths the shorter counts. A circuit written by hand says nothing and is a box that answers at once. One that
holds a `Prev` or a `DelayLine` says its delay in `wiring`, or the description is too short, which
`laws::delay_is_as_described` finds. The derive writes step and description from one declaration, `Pipe`, arrays,
`Together`, `Pool` and `Keyed` write theirs beside their step, and the law holds step and description together for
those. `Layers` and `Stack` describe what they hold as a router that answers at once, which no test puts to the law.
With an array or a record on one wire, or a function that ignores a name, the described delay can be shorter than the
measured one, never longer. A queue's reading end is a circuit, and `Arrivals` puts a queue before a circuit: at each
tick the circuit hears, as a slice, the oldest values that are due, at most the queue's length of them.

**The Moore reading apart from the Mealy output.** The looper used to output `Played { out, reading }`
at each of 48,000 ticks a second, though the frame clock samples the reading 60 times. Now it outputs
one `f32`, and `Readout::reading` gives `Reading { mode, level }`; the audio runner runs a block and puts
`reading()` once into a `Latest`. A companion trait, not a method with a unit default, because stable
Rust has no associated type defaults and most parts (a gain, a smoother) show nothing.

**One notion on every clock.** The event clock is `clocked::Events`: its ticks are the events that came, and
`Runner<Events>` makes them. A page's circuit is an instance as a sound's is, and its tests run `reading_is_pure` and
`replay_is_exact` of §9:

| circuit | input | output | reading |
|---|---|---|---|
| `components::stack::Stack` | an event of the page, `Heard<L>` | what the browser does next, `Next<L>` | the layers from the head down |
| `sourcefield::SourceField` | what the textarea and the worker say, `Event` | what to draw and to ask, `Step` | what is drawn |
| `components::Settle` | a new share, or a frame, `Event` | the state after it, `Settle` | the state, and `shown(at)` is its share at each time |

`viewtree::export_circuit!(Class = Circuit)` makes the browser's class, which holds the circuit and the runner of its
events, and speaks JSON. The reading of `Settle` is a function of time, so `export_circuit!(Settling = components::Settle,
shown(at: u64))` gives the class the method `shown` as well.

**`viewtree::Program` has the same meaning and keeps its own trait.** As a circuit its state is the `Model`, its input a
`Msg`, its output the effects, and its readings are functions of the state:

| Of `Program` and `Runtime` | As a circuit |
|---|---|
| `update` | `step`, with `In<'t> = Msg` and `Out = Vec<Effect>` |
| `view`, `subscriptions`, `sealed` | three readings; apart, because a hidden page needs its subscriptions and builds no view |
| `holds` | no reading: a function of the message alone, which names the source it came from |
| `init` | the first state, with effects that no event caused; `Circuit` has no such output, so it stays |
| `Runtime` | `Runner<Events>` with the model now and, while the page is behind, an older model: a message that both take is one event, so both step at one tick |
| `type Model`, `update` and the name `Paged` | deleted: the program is its own state, so a page's `Model` is what `Paged` names today |

This was tried on `viewtree`'s library and on `prosopon-counter`, and `cargo check` passes on both. Tests, examples
and applications were not moved. It is longer, so it is not built:

| | lines added | lines deleted |
|---|---|---|
| `program.rs`, `host.rs`, `presses.rs` | 57 | 41 |
| `page.rs`, `reads.rs` | 77 | 45 |
| `prosopon-counter`, with its `Cargo.toml` | 21 | 13 |
| together | 155 | 99 |

More than half of the 56 lines come from `reads.rs`. The model of a page that only reads is a pair today; as
its own state the page becomes a struct with a constructor and a `Clone` written by hand, since a derive
would ask `Clone` of what the page draws. The rest is the second `impl` that each program needs, with a
clock, an input and an output, and the clock that `Runtime` must hold. Eighteen other programs, those of the
tests among them, would each gain such an `impl`. Eleven of them have a model whose type another crate
declares, ten of these the standard library, and each needs a type of its own before `Circuit` can be
written for it. The author of a page would import `clocked` and write `Events` and `Tick`, which say nothing
about a page. The gain would be that the laws of §9 run on a program. What decides what a reader sees is
`Runtime`, whose laws are in `viewtree`'s tests and would stay.

**A tree of circuits.** Each clock's program is a tree: the runner is the root, circuits own children as
fields, values flow down as inputs and messages up as outputs; a backward edge between siblings goes
through a `Prev` in their parent. Two clocks cut the tree, joined only by buffers.
`Runner<Audio>::run::<Looper>` monomorphises to one function with every step inlined.

**Parts, and the routed product.** On the event clock an event belongs to one child, so a struct of
children is not the every-tick record. A **part** is a circuit whose input is the store its owner lent it
and one event, `Part: for<'t> Circuit<In<'t> = (Self::Lent<'t>, Self::Ev)>`, with a reading and a reset.
The parallel composition of parts with disjoint events multiplies their states and adds their inputs:
`#[derive(Part)]` (`crates/clocked-derive`) on a struct an author wrote makes it one part whose event is a
sum tagged by field, whose output is a sum, and whose reading is the record of the fields' readings. A
getter on each field, `#[part(lent = |l: &Lent| ..)]`, lends it its own part of the store: the read half
of a lens, as a plain function. The derive writes one enum shape and one struct shape, generic in a type
for each field, and names them at the events, outputs and readings, so `derive(..)` asks its traits of
the field types alone. On an enum it makes the sum: the variant it is in steps, and another variant's
event answers `Gone`. `#[derive(Views)]` places each child's `viewtree::View` in the owner's events,
mapped once by its tag. `Keyed<K, M, S, N>` is the product over a key set the store decides, on a `Pool`
with a table from key to id and no `get` or `get_mut`: `reconcile` gives a new key a part at rest and
resets and frees a part whose key has gone, and a `lend` function given at construction lends each part
its own entry. One law, locality, states all three: stepped alone on the events a route picks out, a child
answers and reads as its owner shows it, and another child's event leaves it as it was.

## 4. Buffers between clocks

```rust
pub type Ends<A, B, K> = (Write<A, K>, Read<B, K>);
pub fn latest<A, B, T: Copy + Send>(first: T) -> Ends<A, B, Latest<T>>;
pub fn queue<A, B, T: Send, const N: usize>() -> Ends<A, B, Queue<T, N>>;
// put(Tick<A>, T); push(Tick<A>, T) -> Result<(), Full<T>>; read(Tick<B>) -> T; take(Tick<B>) -> Option<T>;
// pop(Tick<B>) -> Option<T>;
// a queue's pop_if(Tick<B>, due) -> Option<T> and popped(Tick<A>) -> u32.
```

*Latest* reads the last value written at or before tₘ, the last in the order of its one
writer; *Queue* gives each value once, in order, and a full queue hands back `Full(value)`. A latest's
payload is `Copy`, since its reader may read one slot twice; a queue's
moves through it, so it may own storage, as a typeset layer does (§7), and the values never read are
dropped with the ring. A writer whose value is costly to make asks for room first (`reserve(Tick<A>) ->
Option<Room>`, then `room.put(value)`); `push` is the two together. Each end is `Send` and moves to its clock's thread; neither locks or
allocates after it is made. Latest is a **triple buffer**, not the seqlock this note first named: a
seqlock's reader copies a value while the writer may be writing it, a data race in Rust's memory model
whatever the retry, while three slots handed over by one atomic swap never share a slot. Queue is a
single-producer ring. The reader takes values one at a time with `pop`, not `drain`, so a circuit hears
at most one press a tick and each press lands on a tick a replay can name. A crossing is
deterministic only when one runner steps both clocks, so
a replay records what each crossing *read*. Readings return in a `Latest<Reading>`. On audio and
frame clocks every effect is one of these operations, and `push` answers `Full` rather than wait.

**What the two have in common.** Between two reads the writer may write many times. A buffer says what becomes of
those values, and there is one meaning for both. Choose a type and a way to add two of its values, `<>`, where
`(a <> b) <> c = a <> (b <> c)`. Then

```text
take at t  =  the <> of the writes since the last take, or nothing when there was none
held at t  =  first <> the <> of all writes up to t  =  held at the last take <> take at t
```

| What the reader wants | `a <> b` | In `clocked` |
|---|---|---|
| the last | `b` | `latest`: its `read` is `held`, its `take` is `take`; a `read` takes too |
| the first | `a` | no program here wants it |
| everything, in order | `a`, then `b` | `queue`: its pops, until it is empty, are `take` |
| how many, how much | `a + b` | a total in a `latest`, as below |

- *All takes, followed by what still waits, are all the writes in order*: none is lost and none comes twice.
- *Everything in order is the general case.* Let `h` turn a list into a value so that
  `h(xs, then ys) = h(xs) <> h(ys)`. Then a queue read through `h` gives what a buffer of the `h` values gives. `h` is
  "the last", "the sum" or "the count".
- *A struct is one buffer.* Its `<>` adds field by field, so one field can be the last and another a sum, and all its
  fields are of one moment. Two buffers read one after the other can be of two moments
  ([threads.md, law 6](threads.md#the-laws)).
- *A `queue` is more than this.* It refuses a value when it is full, and it leaves a value until it is due. No `<>`
  does either, so presses stay in a `queue`. The laws above are about the values it accepted.

**Which last?** A text that says "the last" says which one. In a `latest` it is the last in the order of its one
writer, and in `Tells` the last by the writer's own number. Where it matters what a writer had seen, it is every value
that no other value was written over, and there can be several, as in the Prodrome's registers. No time of day
decides: a clock that runs fast would win, and a write that nobody had seen would be dropped without a word. A time is
a fair order only when one clock gave all the times, as the samples of one sound card. Several writers have one buffer
each, and the program chooses among the entries
([threads.md, "The crossings are one thing"](threads.md#3-the-crossings-are-one-thing-with-three-edges)).

**What the way between must keep.** Over a way that gives each write once and in order, any `<>` will do. If writes
may change places, `a <> b = b <> a` must hold too. If a write may come again right after itself, `x <> x = x` must
hold too. If it may come again after another, `x <> x = x` alone is not enough: "the last" has it, and yet `a`, `b`,
`a` gives `a`. With `a <> b = b <> a` as well, `<>` is a join and any repeat is harmless. If a write may be lost, a
later one must contain it, as a total since the start does. No type here asks for these laws, because the two ways of `clocked`, a
thread and a port, keep the order and repeat nothing. A program that crosses a worse way chooses a join:
`prosopon-balancingpole` keeps the letter with the greatest time, and one clock gave those times.

**The programs, one by one.** None gets clearer with a buffer that adds, so `clocked` has none.

- *A count of what went wrong or was clicked*, in the looper's reading, stays a total since the start. What came since
  the last look is the difference of two totals. A sum since the last `take` would save the page that comparison. But
  a total still tells a page that never got one of the readings, as over a port that skips, and two readers can each
  compare with what they saw. Totals are whole numbers, because a sum of floats depends on its grouping.
- *The looper's meter* stays. Its level is a function of the sound and the time: the greatest of `|x| · DECAY^age`
  over all samples so far. A frame samples it, and the page lets it fall on from there. A peak is not kept for its own
  sake: a later sample that is louder than what is left of it hides it. A light that says "it was too loud" wants a
  count of the samples over the limit, which is a total again.
- *The looper's reading* is one struct in one `latest`, and so of one moment.
- *`Tells`* stays the last. A page that sends edits wants all of them, in order; a list of edits that waits has no
  bound, so it uses `Sends`, which refuses.

**A value between the last two**, if a program ever needs one, is a function of the last two values, held as a pair in a
`latest`, and of the part of a tick that `Fixed` keeps (§5) and would then give.

**When a buffer that adds is due.** When a program needs, from a thread that may not wait, a value since the last look
that no total gives: the greatest of a great many possible levels, say. It has the three slots of `latest`, a value of fixed size that is
`Copy`, and a `<>` of bounded cost. To put a value `v`:

1. Look at the middle slot. If it is stale, go to 3.
2. Write the middle's value `<> v` in the writer's own slot, and exchange the two slots if the middle has not changed
   (`compare_exchange`, not the weak one, which may fail for no reason). If that succeeds, the put is done.
3. The reader has everything before `v`. Write `v` alone in the writer's own slot, and swap it in as fresh.

That is at most two writes. Only the reader makes a slot stale and only the writer makes it fresh, so a middle that
has not changed is one that the reader did not take. The reader takes as it does from a `latest`.

| Step | Ordering | Why |
|---|---|---|
| both looks at the middle | `Relaxed` | they only choose the next step |
| the exchange | `Release` | it publishes the sum; the slot it gets back was not read since the writer filled it |
| the writer's swap | `AcqRel` | it publishes `v`; the slot it gets is one the reader has read |
| the reader's swap | `AcqRel` | it gets what the writer wrote, and gives back a slot it has read |

`loom` found no order of four puts and two reads that loses a value or puts both ends in one slot, and found one for
each of the last three orderings made weaker. When `a <> b` is `b`, steps 2 and 3 write the same value, and this is
the `put` of `latest`. The value is `Copy` because both ends may look at the middle at once. A put that first swaps
the middle out would allow other values, but while it runs the reader finds nothing, though finished writes wait
there.

**`read` and `take`.** On the reading end of a `latest`, `read` gives the last value written, or `first` before any,
and `take` gives the last value written since the last `read` or `take`, or nothing. A reader that must know
whether something came asks `take`, as the `Ear` of `prosopon-balancingpole` does for a beat, and keeps no copy to
compare with.

**A value with its time is a pair**, `(sample, press)` or a struct of the application's, and there is no
`At` type. What the reader needs is to leave a value in the queue until it holds: `pop_if(t, |next|
next.at <= now)` takes the next value when it is due and otherwise leaves it, and those behind it, where
they are. The queue compares nothing, so the time may be a tick, a bar or a sample of a clock that has no
runner here. What to do with a value that is due *in the past* is the application's (§14).

**A queue whose ends are in two memories.** A page and the audio thread of a browser are two instances of
a module, and share no `Arc`. Between them is a message port: it keeps the order and loses nothing, but
it has no capacity and tells nobody when it is full. A queue is two counts, the values sent and the values
popped, and its writer refuses while they are N apart. So the reader's memory holds the whole `Queue<T,
N>`, filled by whoever hears the port, and the writer's memory holds `Sends<T, N>`: the count it sent, and
the count popped as the port last told it (`Write::popped` counts it). That count is late and never too
high. Then every value sent has a place, and the reader pops what was sent, in order. `reserve` gives a
`Permission` or nothing, and the bytes of a message come only out of a permission. The count is
cumulative, so hearing one twice, or missing one before a later one, changes nothing. A *latest* across a
port has the same permission with N = 1: one message at most is on its way. It is a type of its own, `Tells`,
because `Sends` holds no value: the writer must also know that there is a newer value than the one it sent,
and which value an answer is about. [threads.md, "The newest value"](threads.md#the-newest-value), has the rest.

`Sends` is not a `Write` of one more kind. `Write<C, _>` takes a `Tick<C>`, which only a runner makes, and
a page's program has none; and a page's model is cloned, where a `Write` is the one writer of its ring.
So the trait of a buffer's kind stays private. `Crosses` says a value as a fixed number of bytes. JSON and
the Prodrome's literals have no fixed length and allocate to be read, which an audio thread may not do.
No clock is named by a time here, because `pop_if` compares two times that the application gives.

## 5. The runner and the fixed step

`Runner<C> { driver: C, began, next }` mints C's ticks; `Runner::new` takes the clock's driver by value (a
sound card, or a test's unit struct standing in for one), and there is no `Default`. The clock's type
names the domain; its value is the driver, so a device whose handle cannot be made twice has one runner.
The sound card's runner calls `run` per block, or `run_timed` where the input is rare (below); an event runner (the page's `Runtime`) steps once per
input. A driver that another program steps takes one tick with `tick`: a browser hands over a message
between two blocks, and the message is pushed at that tick. The far ends of the sound's buffers have a clock and
a runner of their own for it, because a tick taken from the sound's runner is one that its circuit never steps. `Fixed<C: Periodic> { runner, phase: u32, most }` advances by elapsed nanoseconds and answers
`Due { ticks, dropped }`: the block of ticks to step now, and the whole ticks dropped.
It keeps its remainder as an integer, `phase += elapsed_ns · RATE`, a step per 10⁹. An advance
owing more than `most` ticks steps `most` and counts the rest as dropped, keeping the fraction, so stepped plus
dropped is ⌊E·RATE/10⁹⌋ however E is split. Dropped time is counted in whole ticks, the unit replay counts.

**Input that is rare.** A circuit that takes what happens at a tick as a slice, `In<'t> = &'t [Ev]`, gets an
empty slice at most ticks: a block of 128 samples with two notes has 126. `Timed<Ev>`, collected from pairs
`(tick, event)`, is that stream of inputs with its empty places left out: at tick `n` it is the slice of the
events given with `n`, in the order given. `Runner::run_timed(&mut circuit, &events, out)` is `run` on those
inputs, one tick for each place of `out`. It is no other way to step: it calls the circuit's own `run`. The
ticks are the runner's, counted from its tick 0 and not from the start of a block, so every block is given the
same whole list, no caller keeps a place in it, and a block may be cut anywhere, for a circuit that keeps
`blocks_join` (§9). An event is never outside a block: at a later tick it is an input of a later block. Only a
list that is first given to a runner in the middle can hold events that are never heard, those whose ticks are
over; to play a list again, reset the circuit and take a new runner, on a device one that starts at its present count (below). The list is for what is known before it is
played, a score or a recording. What arrives while the circuit runs comes through a queue (§4).

**Blocks that the device left out.** A busy browser asks for no sound for some blocks while its clock goes on.
A tick that the device left out passes like every other and only its output is heard by nobody: a `Timed` list
and a queue hold there what they hold at that tick, so an event of a left-out tick that is there by then acts at its
own tick, never late and never lost, and an input that only the driver can fill, like a microphone, holds the rest value that
the driver names. For this the runner knows the device's count at its own tick 0
(`Runner::starting(driver, at)`; `new` is the same with 0), and before each block the driver tells it the
device's count: `Runner::catch_up(at, &mut circuit, input)` steps the ticks before `at`, with `input` a function from the
tick to the circuit's input, `|tick| events.at(tick)` for a `Timed` list. All of them are stepped, however
many: `Fixed` may drop ticks, because nothing else counts them, and here the device does. The call comes before the
block's microphone goes into a queue, so that no left-out tick takes the samples of a later one; a value that names its
own tick goes in as soon as it is there. What reaches a queue after
its tick was over is late, as it always is (§14).

## 6. Memory, reset, configuration, and a lent store

The circuit tree is one value built once at start; all that grows is a pool of constant capacity,
`Pool<M, N>` (each slot a generation, `Free` or `Busy`, and a circuit; `Id { index, generation }`), the
product whose N changes at run time. Its N circuits are made at start and recycled: `spawn` takes no
circuit but the first free slot, at rest, and answers `Full(())` when none is free, so the caller
refuses, frees one or says so; `free` resets the circuit in place; a stale `Id` answers `Gone`. Taking a
circuit by value, as this note first had it, would allocate a take's tape at every spawn. As a circuit
its input is one per slot, `[M::In; N]`, and its output `[Option<M::Out>; N]`, `None` where a slot is
free; busy slots step in index order. Spawn scans for a free slot instead of keeping a free list: N is
small and fixed, and a scan has no link to keep right. **Nothing allocates after start** in the sound
card's blocks, pool spawn and free, the fixed step, the buffers, a reset, or a frame after the first;
`laws::Counting`, a counting `#[global_allocator]`, checks it.

**Large storage in a boxed slice.** The echo held `[f32; 4800]` inline beside the smoother's value and
its index, in one `&mut self`. A store at a run-time index could land on either field, so LLVM reloaded
both every sample: 1.7 ns of 4.5. In a `DelayLine` whose samples are a `Box<[f32]>` taken at start, the
store goes through a pointer loaded from the circuit, which `&mut`'s `noalias` keeps apart from the
circuit's fields. The chain's `run`, each sample, before and after (`rdi` is the circuit):

```
before (inline ring)                          after (DelayLine)
movss xmm4, [rdi + 19208]   ; load smoother    movaps xmm4, xmm0           ; smoother lives in xmm0
...                                            ...
movss [rdi + 19208], xmm3   ; store smoother   (stored once, after the loop)
movss [rdi + 4*rax], xmm3   ; store sample     movss [r9 + 4*rax], xmm4    ; store through the box
mov   r11, [rdi + 19200]    ; reload index     mov r11, rax                ; index lives in rax
mov   [rdi + 19200], rax    ; store index      mov [rdi + 16], rax         ; stored, never reloaded
```

The index's store stays because the bounds check's panic must see it.

By hand over fields now costs what the loop over locals costs (2.69 against 2.71 ns), so a
`DelayLine::run` that holds its index in a local buys nothing and was not added. This settles placing a
state larger than the stack: large buffers are boxed slices taken once, the circuit tree stays small
(the chain's state is 40 bytes, 32 before the delays kept their rest values) and moves freely; the
circuit tree's own box needs no `zeroed_box`. The core adds no type for it: a `Box<[T]>` already cannot
grow, so the take holds one and `DelayLine` is the ring over one.

**Reset, not a split.** "Clear the take", "new song", "replay from a checkpoint", recycling a pool slot
and leaving a page each return running state to rest and keep configuration (sample rate, routing,
capacity). `Reset::reset` does it in place: a take empties without clearing its tape (nothing reads a
sample before it is recorded again), a delay line silences its samples, a derived struct resets every field.
Configuration is fixed at construction: constants, constructor arguments, and immutable tables held as
`&'static [f32]` built once at start, so cloning a circuit for a checkpoint copies a pointer, not a
table. A checkpoint is then a clone of running state taken off the audio thread. Splitting each circuit
into configuration and a state type (the held candidate) would make the same guarantee with two types
per circuit; one trait and a convention cost less.

**A lent store.** A widget's local store is owned by a parent, in columns. Lending `Local<'o, S>`, a
unique borrow into those columns, as a step input breaks interchange when two siblings get overlapping
columns: the order of stepping changes the result, silently. And it never compiled as written: `type
In` has no lifetime, so `impl<'o> Circuit for Widget` leaves `'o` unconstrained. **The chosen form:** the
owner lends each part the version its tick began with (`&S`), each part answers typed changes, and the
owner folds them once, in the product's order. A part's input is then a reading of the store and its
output a decision: the Moore/Mealy split again, one level up. The core trait needs `type In<'t>` (a
generic associated type) to take `&'t S`, and the core has it: the measurement crate's test lends
`&'t Counts` to its parts and keeps interchange.

## 7. The scene, and typesetting as a memoised derivation

Built as `crates/scene`:

```rust
pub struct Scene<N, C> { pub items: Vec<Item<C>>, pub regions: Vec<(Rect, N)> }
pub enum Item<C> { Fill { to: Affine, rect: Rect, round: f32, rgba: u32 }, Layer { at: Point, place: Place, content: C } }
impl<N: Copy, C> Scene<N, C> { pub fn hit(&self, at: Point) -> Option<N>; }
impl<N, C> Scene<N, C> { pub fn paint(&self, memo: &Memo<..>, canvas: &mut impl Canvas<T::Layer>); }
pub trait Canvas<L> { fn fill(&mut self, look: Look, rect: Rect, round: f32, rgba: u32); fn layer(&mut self, look: Look, at: Point, layer: &L); }
```

**Law:** `hit` gives the message of the last drawn region holding the point, or nothing (regions searched
in reverse order). A rectangle holds its left and top edges and not its right and bottom ones, so two
that touch share no point. Plain code and Typst both produce scenes: a Typst page marks a region with
`#region("mute-2")[mute]`, a box that records its name and rectangle as `metadata` labelled `<region>`,
and the producer parses each name once, at that edge, into `N`. A painter clears and refills one scene
each frame, so its vectors keep their storage.

**A fill has a place of its own.** `Fill { to, .. }` is drawn as a group in the frame `to` draws the plain fill
(`a_placed_fill_is_a_group_of_a_plain_one`), and costs no box and no scene. So a picture of some hundred bars that
stand round a circle, a hand that turns or a knob is made of fills in each frame, and allocates nothing. It is an
`Affine` and not a `Frame`, which keeps its inverse for the hit test: a fill holds no point. `round` is the radius of
its corners, so a hand has a round end and a circle is a square whose corners are half its side.

**On a canvas of the browser.** A scene with no layers, `Scene<N, Infallible>`, is a list of fills, and `Scene::fills`
gives them as numbers, twelve for each fill, in the order `each_drawn` names them
(`the_words_are_the_fills_that_are_drawn`). `web/src/prosopon/canvas.ts` draws them. A program places the picture with
`foreign("dial", key, props)`, and its page names the function that answers with the numbers:
`plain.mount({ parts: canvas.parts({ dial: ({ props, wide, high, ink }) => … }) })`. So a picture is a function
of what it reads: its props, its size, the screen's pixels, the stylesheet's colours, the page's cells and the time. It
holds nothing between frames.

**A picture that does not move costs nothing.** It is drawn again when something it read is no longer what it was. The
time never is, so a picture that reads `now` is drawn at each frame while it is seen, and one that does not stands until what it is made
from changes, and asks for no frame meanwhile. A value that lives outside the props, such as the sound that plays, is a
`canvas.cell(value)`, which the picture reads with `read(cell)` and the page moves with `cell.set(value)`. What a picture
takes from anywhere else is not seen to change. A picture that is far from the screen is not asked at all. A theme has no
event, so each colour a picture read is a shadow of its canvas, which shows nothing, and whose 1 ms transition says that
the colour changed.

A picture is decoration, or it is a reading, which the page says by writing it as `{ reading: picture }`. It is a reading
when holding it still would say something false. The hand that shows where a recording plays is a reading; dots that drift
behind a title are decoration. For a person who asked for less motion a reading moves as for everybody, and for
decoration the time and the cells stand still: it is drawn again only when its props, its size, the screen's pixels or a
colour it uses has changed. So a page whose decoration reads something else has its view change the props when that is to
be seen.

The compiler does not check a part's name: a name the page does not have throws when it is drawn. The scene is drawn in the
page's own units, and the canvas has as many pixels as the screen gives them. `?page=dial` of the example has one of each.

**A film, and a part with a past.** A picture made again from its props is the same picture. A film made again is not: it
has a time, and what it has loaded, and the view says neither. So `film(source, label, shape)` is one element for as long
as a person can come back to the place it stands at. When its place is left the element goes out of the page, where the
browser stops it, and when the person comes back it is put in again and goes on. One that was still loading stops loading,
and loads again from the same time. The place is the entry of the browser's history that the film stood at when the person
left it, so going back holds a film and so does going forward again. A new link after going back cuts the later entries
off, and then their films are let go. `web/src/prosopon/held.ts` does this for any `host.Parts`. At most 16 films are held
at once, and those of the place just left always are; a film that was let go starts from its beginning, as on a first visit.
Two films of one source at one place may come back each with the other's time. In a frame with an origin of its own
(`sandbox` without `allow-same-origin`) the browser names no place, and there every film starts from its beginning.
What a person does to a film is part of its past: where it stands, whether it goes, and how fast. Its meaning is a function
from time to picture, and the place a value: the browser's `video` is the clock that moves it, stopping holds it and a
finger on the line sets it. So `web/src/prosopon/film.ts` has no clock of its own: the knob stands at the `video`'s
time, or at the place a finger asked for while the browser looks for its picture. A program hears none of this. One that must, such as a page that opens a film at a moment, would
need the place in its state, and no page does yet.

The library draws `film` in every mount, so a page names nothing for it, and the door's `owns` says which films are the
application's. `?page=films` of the example has two.

The pictures of `canvas.parts` are not held, because they have no past. A page's own part that has one, such as a map with
its place and zoom, is written `held(parts, most)`, with a `gone` that lets go of what the element holds.

**Typesetting is a pure function from content to a layer**, memoised outside the frame step:

```rust
pub trait Typeset { type Content: Copy + Hash + Send; type Layer: Send; fn typeset(&mut self, c: Self::Content) -> Self::Layer; }
pub fn typesetting<A, B, T, const N: usize, const S: usize, const P: usize>(t: T) -> (Typesetter<A, T, N>, Memo<B, T, N, S, P>);
impl Circuit for Typesetter<A, T, N> { type Clock = A; type In<'t> = (); type Out = (); }
impl Memo<B, T, N, S, P> { pub fn frame(&mut self, Tick<B>, &Scene<R, T::Content>); pub fn shown(&self, Place) -> Option<&T::Layer>; }
```

For Typst the layer of a window is a page as pixels, which `Typesetter::draw` of `crates/typeset` gives (feature `pixels`).

The painter names the content it shows; the memo keys it by the content's hash. Each frame the memo takes
the layers typeset since the last, and each place draws the layer of its content when it is ready and
the last layer it drew when not. Content with no layer is asked for through a `Queue` to the typesetter,
which on each tick of its own clock takes the oldest content asked for and sends the layer back through
another `Queue`, when that queue has room. No dirty flags: a changed content is a new key, an unchanged
one a hit. Typesetting thus leaves the frame's critical path: §10's recompile (0.5–0.7 ms) and first
compile (5–6 ms) run beside the frame. A frame allocates nothing; an evicted layer is dropped.

**Eviction is by the hashes the frame draws.** The memo has `S` slots, fixed at start. A slot whose
layer the frame being drawn shows, as its content or as a place's last layer, is kept, and so is one
whose layer is on its way; any other may be taken, the one drawn longest ago first. Eviction by count
alone could drop the last layer a place shows while its next is typeset, and the place would flash empty;
keeping what the frame draws never does, and the rest stays as a cache, so the looper's mode line,
which cycles through five words, is typeset five times in a session and then always hits. The cost is a
rule on `S`: at least twice the layers a frame draws (each place's last and its next), or content waits
to be asked for. The policy is the one `filter_map` in `Memo::ask`.

**Where the code differs from the sketch.** *Content, not a hash, in the item.* The sketch's `Layer { at,
key: Hash }` named content by hash alone, but a typesetter cannot typeset a hash; the item holds the
content (`Copy`: a `&'static str`, a store's version) and the memo hashes it, so the key is still all the
memo knows a layer by, and `Hash` stays std's trait. *Layers come back through a queue, not a `Latest`
of the hashes ready.* A layer is the typesetter's output and has one owner once it crosses; a `Latest` of
ready hashes would need a memo both clocks share, a second kind of buffer. *Places.* "The last ready
layer for that place" needs places to be named, so an item names its `Place`, an index below `P`. *No
`Text` or `Image` item, and a `Point`, not an `Affine`.* Text is a typeset layer, and no example draws an
image or turns a layer, so neither is in the sum until one does. *Behaviours.* `Behaviour<F>` holds a
function `F: Fn(Time<C>) -> A` of the time that one clock `C` shows; `map`, `map2` (the applicative's `liftA2`: the caller's function names what the two make) and `pure` make the rest
from `time()`, and `sample(Tick<C>)` takes a periodic clock's tick to its time, `n / RATE`, rounded once.
A frame has no rate, so the host gives its time with it (`Time::<Window>::from_nanos`, for a clock `Window` of the program's). Times of two clocks do
not compare, and the way from one to the other is a pair of readings of both at one moment:
`t.across((a, b))` is `b + (t - a)`, and `Behaviour::across` moves a behaviour the same way. For two clocks
that began together the pair is zero and zero, and then tick 1 at 60 Hz is tick 2 at 120 Hz. A reading
crosses to a panel with the time it was read on its own clock, and a meter is a behaviour of it, moved to the
frame's clock and sampled at the frame's time.

## 8. The page today, and the host's effects

`viewtree::Program` means a circuit on the event clock (§3), and **all of it stays**: a part on another
clock becomes a buffer end; `Frames` and `At` become behaviours the painter samples; a widget's state
becomes a private field. The host's effect vocabulary, `Effect<A, P, X>` in
`crates/prosopon/src/effect.rs`, should become local host verbs plus one seam. **Local verbs:** `Timer`,
`Focus`, `Scroll`, `Copy`, `Toast`, `Go`, `Leave`, `Replace`, `Back`, `Mark`, and
`Other(X)` for an application's own local verbs. **The seam:** one `Decide(D)`, a decision written to the
local replica of the store, never awaited. **Request-era leftovers** to leave the framework's sum: `Get`
and `Post` (a round trip a page awaits; reads become store readings through §1's bridge, writes become
`Decide`), `Again` (fetch a path again; a reading updates itself) and `Rendered` (HTML pairs the box
rendered; becomes a content-keyed layer, §7). This note proposes the change; the code is unchanged.

## 9. The law kit

Rust cannot state an equation in a trait bound, so a circuit, buffer, behaviour, painter or store
adapter proves membership by passing reusable functions (`clocked::laws`, and `scene::laws` for
behaviours and painters, since `clocked` depends on nothing), as the event-store library does. A law no
example can violate today is stated, not built.

| Law | State |
|---|---|
| pipe associative; product associative, with unit; interchange; a delay slides across a stateless map | built: `pipe_associates`, `delay_slides`, on a level meter in `clocked`'s tests and on the chain; product associativity, one field as its unit and interchange with pipe, on derived every-tick records with `agree` |
| the delay that a circuit describes from an input is the delay that is measured by changing that input | built: `delay_is_as_described`, on the derive's four forms, `Pipe`, arrays, `Pool`, `Together` and `Keyed`, over parts of 0 to 8 ticks of delay and parts that give nothing; not on `Layers` or `Stack` |
| after any steps, `reset` answers and reads as a new circuit, and allocates nothing | built: `reset_is_fresh`, on the level meter and the chain; a forgotten field fails it |
| Moore purity: `reading` k times between steps changes no reading or later output | built: `reading_is_pure`, on a `Keyed` list, on derived products and sums, on `Stack`, on `SourceField` and on `Settle`; a `Cell` in a reading can break it |
| replay of (start state, recorded crossings) equals the live run | built: `replay_is_exact`, on the level meter, `Stack`, `SourceField` and `Settle`, from tapes a runner recorded; equal by `PartialEq`, so a sample's sign of zero is not checked |
| a block may be cut anywhere: running the parts one after another is running the whole | built: `blocks_join`, on the level meter, which overrides `run`, and on `Settle`; an override that restarts at each block fails it |
| a run over a timed list is `run` on the input that has at each tick the events of that tick, however it is cut into blocks | built: in `clocked`'s tests, on a circuit that keeps `blocks_join` and whose number tells every event, tick and order, for blocks from 0 to 149 ticks |
| the blocks that a device asks for are places of `run` on the whole input: what it leaves out changes no output that it asks for | built: in `clocked`'s tests, on a circuit that keeps `blocks_join`, with events of the left-out ticks in a timed list and in a queue, for a device that began to count before the runner, and one that gives the place of an earlier block again |
| the fixed step steps and drops ⌊E·RATE/10⁹⌋ ticks however E is split | built: `fixed_step_ignores_the_split`; a float accumulator fails it |
| nothing allocates after start | built: `allocations` under `Counting`, on the pool, circuits in columns, a timed list, left-out blocks, a `Keyed` list's reset, a painter's frames and the chain |
| a queue across a port reads as one queue, later: a prefix of what was sent, every value sent has a place, and a send is refused exactly while N are not known to be popped | built: `a_queue_across_a_port_is_a_queue`, in `clocked`'s `port.rs`, for any order of sends, deliveries, pops and counts, with one place and with three |
| a lent store keeps interchange, and the order of stepping does not reach it | built in the measurement crate's test, for §6's form, with `In<'t> = &'t S` |
| circuits in columns equal the array of the same circuits: every state, and the sum of what they put out in its stated order, bit for bit, except which NaN a NaN is, which Rust leaves open | built: with `agree`, on forty parts that are turned and scaled, with finite inputs; a sum in another order fails it |
| each composite equals its loop by hand, bit for bit | built in the measurement crate's test |
| locality: an event steps its child alone, as the child alone; another child's event leaves it | built: `locality`, over a route, on derived products and sums (generic ones too) and on `Keyed` per key |
| events for different children commute | built: `events_commute`, on derived products and on `Keyed` |
| a routed derived product agrees with the every-tick derived record of its fields lifted to optional inputs; nested derives agree with the flat one; one field is that field | built: with `agree`, two circuits one up to reshaping, readings included |
| `reconcile` is idempotent, ignores the keys' order, commutes with a step on a surviving key, and gives a new key a fresh part | built: `reconcile_is_idempotent`, `reconcile_ignores_order`, `reconcile_commutes_with_step`, `new_key_is_fresh`, on `Keyed` |
| `Node::map` is a functor, and a derived view is each child's view mapped once by its tag | built: viewtree's law 6, and the derive's view tests over runs made of the events the views offer |
| sampling commutes with `map` and `<*>` for any increasing ticks | built: `scene::laws::sampling_commutes`, on a level and a sweep in `scene`'s tests, at every tick, 60 Hz and uneven gaps; a behaviour that keeps a `Cell` fails it |
| a time or a behaviour moved to another clock and back is itself, and a sample after the move is the sample before it | built: in `scene`'s tests, exactly on multiples of 1/512 s within a day, and for any nanosecond of a day a time comes back within one nanosecond |
| an incremental paint equals a fresh paint; a layer depends only on its hash | built: `scene::laws::painting_is_fresh`, on a panel of a bar and two texts, with a typesetter that keeps up and one that falls behind with fewer slots than texts; a place that never takes its new layer fails it |
| joins commutative, associative, idempotent; rollback; warm restore equals cold load | the event-store library proves these; this framework relies on them |

## 10. Measurements

Intel Xeon at 2.10 GHz (the last note's numbers came from a 2.30 GHz machine), Rust 1.97, release, thin
LTO. Stepping: medians of nine runs, each a median of 15 rounds of 100 s of sound, the runs of the tree
before this change (afaf41a) and after it interleaved. `cargo run --release --bin step` still prints the
chain's rows; the looper's, the band's and the painter's code was there at 2281abb and has since moved
to the core's example (the looper and the band), which has since gone, and its panel, drawn on the scene crate (the painter).

| One step, ns a sample | before | after |
|---|---|---|
| gain → smoother (by feedback) → echo, plain structs | 4.46 | 2.72 |
| the same, combinators | 2.67 | 2.61 |
| the same code by hand: state in fields / scalars in locals | 4.45 / 2.70 | 2.69 / 2.71 |
| the looper's core, plain: `Played` each tick / a sample, a reading a block of 256 | 6.90 | 6.37 |
| the looper's core: wired / held (still `Played` each tick) | 6.98 / 6.89 | 6.85 / 7.00 |
| band of three loops: `product!` / plain / array | 8.40 / 8.38 / 8.47 | 8.63 / 8.29 / 8.60 |
| one painter frame (scene rebuilt, one hit test), ns a frame | 17 | 15 |
| one panel frame on the scene crate (also its five labels through the memo, and painted), ns a frame | | 144–145 |

The boxed delay line closes the gap: every form of the chain now costs what the loop over locals costs,
within 0.1 ns. Splitting the reading saves 8% of the looper, less than the 32-byte `Played` a tick
suggested, since the take's match dominates. The band's forms differ by less than run-to-run noise.

**On the core.** The looper's example, since removed, timed its step the same way, with the measurement crate's profile
(`CARGO_PROFILE_RELEASE_LTO=thin CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1`). The machine differs from the
one above, so both ran on it: the measurement once, the example three times.

| One step, ns a sample, on one machine | measurement crate at 2281abb | `clocked`'s example |
|---|---|---|
| the looper's core, a reading a block of 256 | 5.22 | 5.20–5.34 |
| band of three loops, `product!` | 7.23 | 4.08–5.24 |

The looper costs what it did: the core's generic `In<'t>`, the gain's `Prev` and the reading put through
a buffer add nothing measurable. The band runs in blocks of 256 with a reading after each, where the
measurement ran one block of a second; its time moves by a nanosecond with what else `main` times, so
read it as no slower, not as faster.

| Typst 0.15.1 as a library, in this process, three runs | ms |
|---|---|
| embedded fonts and the standard library loaded | 2.9–6.4 |
| first compile of the control page (two buttons, four loops) | 5.4–6.3 |
| recompile: unchanged / a value changed / a row added | 0.02 / 0.49–0.73 / 0.48–0.65 |
| draw the page to a 640 × 343 pixel buffer at 2 px/pt | 0.28–0.30 |

Each changed value was new, so Typst's memo could not answer; all ten regions come back by name.

The panel frame on the scene crate ran three times on the 2.30 GHz machine of the core's table. It costs
ten times the measurement's painter, which drew text in place and kept no layers: hashing each label's
content twice a frame and scanning sixteen slots for it dominate. That is a tenth of a microsecond in a
frame of 16 ms, so the hash is not cached.

## 11. Reading: what we take, what we leave

**Elliott**: behaviours sampled, not integrated (*FRAN*, 1997); decisions pushed, closed forms pulled
(*Push-Pull FRP*, 2009); each operation's meaning a homomorphism, its laws in §9's kit (*Type Class
Morphisms*, 2009). **Yampa** and **Rhine**: causal signal functions, clocks in types, buffers named by
their resampling; we leave a variable `dt`, combinator wiring and a schedule as a part of the program (§15). **Kmett**: a fold
is applicative, its `<*>` our product; a Moore machine always has a reading, a Mealy machine an output a
tick; we leave `Plan`. **SuperCollider**: decisions as timestamped messages apart from running state.
**Faust**: one loop per block over one object's state, which plain circuits reach once large buffers sit
behind a box. **Fiedler's fixed timestep**: all but its float accumulator.

## 12. Not settled

Eviction is settled (§7).

`type In<'t>` is settled: the core has it. Its costs are three. `Pipe` needs `B: for<'t> Circuit<In<'t>
= A::Out>`, so an output cannot borrow, which a decision never does. A `run` override repeats the trait's
`where Self::In<'t>: Copy`. The law kit fixes one lifetime per call (`input: &[M::In<'a>]`), since a
closure cannot answer `In<'t>` for every `'t`. Piping an `f32` into a part that reads `&[u32]` reports
the unmet bound `<Reads as Circuit>::In<'t> = u32`, which names the mismatch.

## 13. Crates, in order of building

1. **A clocked core**, built as `crates/clocked`: `Clock`, `Periodic`, `Tick` and `Ticks` (unforgeable),
   `Runner` taking its driver, `Timed`, `Fixed`, the buffers (`Latest`, `Queue`), `Pool`, `Prev`,
   `DelayLine`, `Log`, `Lanes`, `Scalar` and `Together`, `Reset`, `Circuit` with `type In<'t>` and `Readout`,
   `Part`, `Keyed`, and the law kit. It depends on nothing. `#[derive(Part, Views)]` is a proc-macro
   crate beside it, `crates/clocked-derive`, so the core still depends on nothing.
2. **A scene crate**, built as `crates/scene`: `Scene`, `hit` and `paint` onto a `Canvas`, behaviours
   as a rate-free applicative with the sampling law, and content-keyed layers with their memo, the
   typesetter on its own clock, Typst behind `Typeset`, and the painting law. It depends on `clocked`,
   and its own tests need no Typst.
3. **The browser host.** Built: a page's program and a circuit on the audio thread of the browser, with
   `Sends` and a `Queue` between them (§4, §14); the [looper](https://github.com/fulfilium/flooper) runs so.
   `Program` keeps its own trait (§3). Not built: the effect vocabulary of §8 with its one `Decide` seam to
   the store.

## 14. How a page and a sound meet

This section is for anyone who writes a page with sound, a game or a drawing that moves. The example is the
[looper](https://github.com/fulfilium/flooper): one audio circuit in an `AudioWorklet`, and a page.

```text
event clock                                              audio clock
the page's Program: decides, stamps, logs                the circuit: a fold of (decisions, input)
     │ an effect: a decision, with its sample ─ queue ─▶ taken when due, as of its sample
     ◀──────────── how many it has taken, and a reading ─┘
frame clock
the canvas: a function of time, sampled at each frame, from the last reading
```

**The page decides and the audio thread follows.** Every state has one writer. The page's program takes a
press, gives it a sample, writes it in the log and sends it. The audio thread decides nothing: its state is
the fold of the decisions that have reached it. So there is no question which of two states is true, and the
same log gives the same sound on another driver.

**A press gets the sample that the person was hearing.** A person presses to what comes out of the
speaker, and the audio thread is ahead of that: by 31 to 42 ms in the looper's trial, changing from press
to press. A press stamped when its message arrives puts that change into the music. Ask the browser
instead: `AudioContext.getOutputTimestamp()` says which sample left the speaker at which moment of the
page's clock, which is the pair that `scene::Time::across` takes (`contextTime` is in seconds, `performanceTime`
in milliseconds), and an event carries its own moment, `event.timeStamp`, on that clock. Three details:

- Take the moment of the event that acts. A control that is played acts on `pointerdown` or `keydown`. A `click` comes
  when the finger leaves, and until then the finger may slide off.
- Without `getOutputTimestamp`, the time heard is `currentTime` less `outputLatency` (or `baseLatency`),
  read at the moment of the press.
- Use one function from the page's moments to samples, for the stamp and for what the canvas draws. Then a
  hand that turns points at the stamp of a press when the press is made. The browser may move its map, for
  example when headphones connect. Keep yours from going back, or a "Stop" can stand before its "Record";
  and keep it from passing the last sample made.

**Tick 0 of the circuit is not the browser's sample 0.** The context's clock runs for some time before the
worklet's first block, about 40 ms in the looper. Let the worklet make its runner with `currentFrame`
(`Runner::starting`), and post the same number to the page, as `began`; then the circuit's sample at a context
time is `time * sampleRate - began`. That stays so only if the worklet also gives `currentFrame` to
`Runner::catch_up` before each block, since a busy browser leaves blocks out (§5). Without this every press
is late by the same amount. No law of the circuit sees it, because the loop still comes round exactly. The
rate is the context's too: 44,100 on one device and 48,000 on another.

**When a message arrives does not matter.** The circuit takes each decision with `pop_if` as of its sample.
One that comes early waits in the queue. One that comes late, which is the usual case, is applied as if it
had come in time. How far back that reaches is the application's own choice. Where a position is a function of
time, it costs nothing: a loop that began at `from` is at `(n - from) mod len`, also when `from` is in the
past. Where the circuit wrote something since, it needs what it replaced: the looper keeps the last second.
Beyond that, something is lost, and the page should say so. Where every later value depends on the late one, it
folds again from what is settled: `clocked::log` does this in at most `n` steps a tick, [late-values.md](late-values.md) says what
it answers while it is behind, and [balancingpole.md](balancingpole.md) compares the ways.

**The program does not hear of each frame.** It hears of decisions, a few in a minute. What moves is a
function of time (`scene`'s behaviours), and a picture that reads the time (`now`) is sampled at each frame from the last
reading.

**A held clock makes no samples while the page's clock goes on.** A phone stops the sound for a call or a
locked screen. Decisions sent meanwhile would pile up on the port, which never says it is full. So the
program sends only on a permission of `Sends`. A permission is back when the circuit has *popped* the
value, not when the value has arrived, so the circuit's queue is the only place where values wait. Without a
permission the press is not decided: nothing on the page changes, and one line says that the sound does not
answer. This is also why the map above never passes the last sample made: after a hold, it would put the
next press in the future.

**What the fold of a log takes from the time is written down before the clock ends**: a recording that filled
its tape stopped by the time alone, so the program adds that stop to the log while the clock still says when.

**How it is wired.** The model of the page's program holds `Sends<Decision, N>`; `update` reserves,
sends into bytes and answers with an effect that carries them. The script posts the bytes, in the order of
the effects, and does not read them. The worklet's module holds the circuit and its `Queue<Decision, N>`. Its script
writes each message into the module's memory, and the module pushes it as it comes, at a tick of a runner that is not the circuit's (§5). After a block that
popped something, the script posts `Write::popped` with a reading, and the program gives the count to its `Sends`.
Nothing in the module allocates in a block. The browser makes an object for each message, and N bounds those on their way.

## 15. The circuits as a string diagram

Draw a derived record of parts as its fields say it: a box for each part, a wire for each name. That is a string
diagram in the exact sense: such diagrams are the arrows of a known kind of category, and the laws of §9 are the moves
that leave the meaning of a diagram as it is. This section names the category, says what it gives, and says where else the
same thing is known.

**The category.** On one clock the objects are types and an arrow `A → B` is a circuit that hears `A` and puts out `B`
each tick. Two circuits are the same arrow when they put out the same on every input, which is what `laws::agree`
compares.

| In the diagram | Here | Law |
|---|---|---|
| boxes one after another | `Pipe`, or a field that hears a field above it | pipe is associative |
| boxes beside each other | a derived record, an array | product is associative; interchange: which box is drawn higher says nothing |
| a wire that splits, and one that ends | a name heard twice, and one ignored | a circuit has one answer to an input, so a copy of its output is the output of a copy of it |
| a wire that goes back | `Prev::feed`, `DelayLine::feed` | the delay slides across a stateless map |

A wire that goes back always passes a delay, so this is a category **with feedback** and not a *traced* one, as this note
said before. The difference is one law. In a traced category a crossing of two wires with one bent back is the plain
wire (*yanking*). Here it is `prev.feed(|z| (z, x))`, which gives the `x` of the tick before: it is the delay itself. A
trace would be a loop within one tick, which needs a fixed point; `derive(Part)` refuses it, since no field hears itself
or one below it.

**The plain struct is the normal form.** Every diagram of stateless functions, delays and loops equals one stateless
function `S × A → S × B` with one delay on `S`. Put the delays side by side and pull them all to one place. That is
`Circuit`: `S` is the struct and the function is `step`. So the plain struct of §3 can say each diagram that combinators
can, and a program needs no language of combinators to be a diagram. It is also why feedback and state are one
notion: adding feedback freely to the stateless functions gives the circuits. (The free construction tells two circuits
apart by their states too, and we compare only what they put out.)

**One diagram, several readings.** `derive(Part)` reads one declaration twice: as the step, and as a `Wiring`, which is
the diagram with what the boxes do forgotten. `Wiring::delay` is a third reading. It sends a diagram to a table of
delays, from each input to the output, with `min` for a choice of paths and `+` along a path. Pipe goes to the product of
two tables, a product to two tables side by side, and a loop never shortens a delay, since it holds one. A new reading, such as a
drawing or a count of the memory, has to say what it does with a box, with one after another, with one beside another
and with a delay. Its law is that it may be computed on the parts. A `Wiring` has one wire for an array or a record,
so its delay can be shorter than the circuit's (§3) and the table is a lower bound.

**Several clocks.** A wire then has a type and a clock. Every box keeps the clock, and only a buffer has its ends on two.
Rhine has the same picture in types:

| Rhine | Here |
|---|---|
| `ClSF m cl a b`, a signal function on the clock `cl` | a `Circuit` with `Clock = C` |
| `TimeInfo cl`, which each step may read | `Tick<C>`, a count; a time is a value like others (§4) |
| `ResamplingBuffer m cla clb a b` | the two ends of a `latest` or a `queue` |
| `Schedule`, one clock that ticks when either of two ticks | nothing in a program: the devices decide. In a test of pages and their server it is the `simulator`'s list of moves |
| a signal network with the clock of the whole | no type: a runner for each clock |

Rhine's schedule makes the whole one signal function. We leave it out because no program chooses when a sound card and a
display tick, and so a whole program has one meaning *for each schedule*. What should hold for all of them is a law, and
the simulator looks for a schedule that breaks it.

A stateless function may stand on either side of a `latest` or a `queue`: `f` and then the buffer reads as the buffer,
begun at `f(first)`, and then `f`. So costly work without state belongs on the side that has time for it. A circuit with
a state does not pass a buffer: it would step at other ticks.

**When does the schedule not matter?** There are three known ways, and each part of the framework uses one.

1. *The reader waits.* In Kahn's networks a read of an empty queue waits, and every schedule gives the same streams. A
   sound cannot wait, so `pop` answers `None`, and a circuit can see that a value was not there yet.
2. *The value says its time.* A value that is applied as of its own time gives the same result whenever it comes, as far back as the
   reader can still go (§14).
3. *The values are joined.* The event store's reading is a function of the set of what came, so no order can show.

A `latest` is none of the three: what it reads depends on the schedule, so a replay must hold what was read (§4).

**Where else it is known.** Hardware circuits: a delay is a register, sliding it is *retiming*, and Clash has the clock in the type
as we do. Lustre: `pre` and `->` are a `Prev` and its first value. Faust: `~` is feedback with one sample of delay. Elliott's
*Compiling to Categories* (2017): a program with names is read in any category that has products, which is what the derive
does with the names of fields.

**Not taken.** A type for the whole network, as in Rhine. Lengths of queues computed from the rates of their clocks, as in
*n*-synchronous Kahn networks (Cohen and others, 2006): ours are chosen by hand, and `push` says `Full`.

To read: Katis, Sabadini and Walters, *Feedback, trace and fixed-point semantics* (2002), the category and the free
construction; Sprunger and Katsumata, *Differentiable Causal Computations via Delayed Trace* (2019), causal functions and
the law that is missing; Di Lavore, de Felice and Román, *Monoidal Streams for Dataflow Programming* (2022), the same
without copying; Liu, Cheng and Hudak, *Causal Commutative Arrows* (2011), the normal form; Bärenz and Perez, *Rhine: FRP
with Type-Level Clocks* (2018); Kahn, *The semantics of a simple language for parallel programming* (1974).
