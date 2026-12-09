# Machines: state that lives over time

The abstractions Prosopon uses for state that lives over time, so that an application's state layout,
clocks and capacities are fixed when it is compiled. No framework code yet: types as Rust signatures,
and numbers from `docs/design-machines/measure`, a crate outside the workspace. Its first program will
be flooper, a looper at 48 kHz run as a Linux program with no browser.

One rule decides most of what follows. **Every state has exactly one writer**, the machine that steps
it; every other part sees it only as a value given as input. This is Rust's rule (one unique borrow or
many shared ones), and it keeps concerns apart: a part cannot reach what it was not given.

## 1. Meanings

Time `T` is a real number of seconds. A **clock** is a set of ticks t₀ < t₁ < …, named by a type. A
*periodic* clock has tₙ = n / RATE. Two clocks at one rate are still two clocks, since two sound cards
at 48 kHz drift apart.

| Abstraction | Meaning |
|---|---|
| Behaviour `B a` | `T → a`: a value with a closed form between events; no state |
| Event `E a` | `[(T, a)]` in time order: a decision |
| Machine on `C`, `I → O` | a causal `(ℕ → I) → (ℕ → O)` on the ticks of `C`: output n depends on inputs 0..=n only |
| Buffer `A ⇒ B` | a named resampling of a stream on `A` into a stream on `B` |
| Scene `S n` | placed shapes, text and images, and regions `Rect × n` |

A Mealy machine `(s₀, S × I → S × O)` writes a causal function down (every causal function is one, with
the history as its state). A step `I → (S → (O, S))` is a Kleisli arrow of the state monad, and in Rust
`fn step(&mut self, input: I) -> O` *is* that arrow: the unique borrow is the threaded state.

**What is primary.** A machine's meaning is the discrete stream on its clock, not a sampling of a
continuous one. Elliott makes continuous time primary; for behaviours we agree, but a sound at 48 kHz
*is* its samples, a filter *is* its difference equation, and replay needs the step, not its limit.
Sampling, `sample_C b = λn. b(tₙ)`, joins the two.

**Law (rate-free).** `sample_C` is an applicative morphism, for every clock C: `sample_C (f <$> b) = f
<$> sample_C b` and `sample_C (b₁ <*> b₂) = sample_C b₁ <*> sample_C b₂`. So a behaviour, and a
stateless machine (`arr f`), give the same values at any rate. A machine with state does not (an Euler
step or a one-pole filter differs at 60 and 120 Hz), so it runs on a **fixed step**. Determinism is then
a law, and replay rests on it: the same build, start state and inputs give the same states, bit for bit.

**Three kinds of state.** *Decisions* are events, recorded and durable (a press, a view chosen). *Closed
forms* are behaviours of the last decision, with no state (a playhead `p₀ + (t − t₀)·rate`, a fade).
*Running state* is owned and stepped by the part that computes it (a take, a meter's peak). A **store**
is a machine whose inputs are recorded, so `state = foldl step s₀ log` and the state can be rebuilt. A
**local** machine's inputs are not recorded. To **export** is to record them: the field's type changes
from `M` to `Store<M>`, and `M` does not change. Running state whose inputs nobody records (a take) is
kept as a snapshot instead.

## 2. Types and composition

```rust
pub trait Clock: 'static {}                          // a domain of ticks
pub trait Periodic: Clock { const RATE: u32; }       // tick n at n / RATE s
pub struct Tick<C> { n: u64, .. }                    // Copy; made only by a Runner<C>
pub struct Prev<T>(T);                               // a value carried to the next tick

pub trait Machine {
    type Clock: Clock;
    type In;
    type Out;
    fn step(&mut self, tick: Tick<Self::Clock>, input: Self::In) -> Self::Out;
    /// One tick for each input, from `first`. The default calls `step`; a machine may override it.
    fn run(&mut self, first: Tick<Self::Clock>, input: &[Self::In], out: &mut [Self::Out]) where Self::In: Copy;
}
```

A machine never steps itself and starts no thread: `step` needs a `Tick<C>`, which only C's runner
makes, so stepping a machine of another clock does not compile.

**Two compositions and a third primitive.** *Pipe* `a ▷ b` has state `S_a × S_b`, and `a`'s output at a
tick is `b`'s input at that tick: `⟦a ▷ b⟧ = ⟦b⟧ ∘ ⟦a⟧`. *Product* `a ⊗ b` has the same state, and steps
both on their own inputs: `⟦a ⊗ b⟧ = zip ∘ (⟦a⟧ × ⟦b⟧) ∘ unzip`. **Laws:** pipe is associative, with the
stateless identity as its unit. Product is associative, with the machine on `()` as its unit, up to the
reshaping of pairs (`(x, (y, z)) ≅ ((x, y), z)` on input, output and state). And the two interchange:
`(a ▷ b) ⊗ (c ▷ d) = (a ⊗ c) ▷ (b ⊗ d)` (a test checks associativity and interchange bit for bit).
Fan-out is product after duplication, `arr dup ▷ (a ⊗ b)`. *Feedback* cannot be built from these. Pipe
and product only pair existing states and wire a graph without cycles, while feedback needs an output of
tick n to reach the input of tick n + 1, which takes a new state, the delay. So it is the third
primitive: `(oₙ, zₙ) = a(xₙ, zₙ₋₁)` with `z₋₁` given. With the delay it is defined for every `a`, and it
slides through a pipe before or after it. In Rust, `Pipe<A, B>` and `(A, B)` implement `Machine`, but an
author mostly writes the same thing as calls (`let y = self.a.step(t, x); self.b.step(t, y)`), and
writes feedback as a field `z: Prev<Z>`, read before the step and set after it. Borrowing a field is the
lens that focuses a step on its part; two calls side by side are a split borrow, which the borrow
checker proves disjoint.

**What the monad does not give.** It does not compose different states (the product: struct fields), it
has no product or feedback (the arrows' `***` and `loop`), and it has no static structure: a monadic
step may do anything depending on its state. Rust's types fix the layout whatever `step` does. Against
arrows we lose a graph we could draw, as Faust can. **Hidden or exposed:** the author sees the state as
`Self` (the state monad's view); the parent sees a type with a `step` and private fields (the Mealy
view). Both name the type, so `Runner<Audio>::run::<Looper>` monomorphises to one function with every
step inlined, no vtable and no box, and `const _: () = assert!(size_of::<Looper>() <= 1 << 20);` holds a
budget.

### The one-page test

`measure/src/pages.rs` writes the looper's core (record, stop, overdub, play, a gain that slews, a level
meter) and the painter of its control page once in each candidate: **wired**, a combinator library
(`lift`, `mealy`, `then`, `beside`, `feedback`) whose machines are handed their state; **held**, a trait
`fn step(&self, state: &mut Self::State, input)` whose runner holds a separate state type; and
**plain**, structs whose fields are the parts. A test checks that the three give equal outputs at every
tick of a scripted second. In release they cost the same (5.2–5.9 ns a sample); in debug, wired costs 82
ns against 17. Wired reads worst: its middle is tuple plumbing (`lift(|((x, mode), to)| ((x, to),
mode))`). Held splits each machine in two types and buys nothing `&mut self` lacks. **Plain wins**,
accepting the chain's 3.5 ns against the combinators' 2.2 until §11 settles the cause §9 finds; the
framework gives only what plain Rust does not: clocks, buffers, runners, recorded inputs, pools and the
scene.

```rust
pub struct Looper { take: Take, gain: Ramp, meter: Meter }

impl Machine for Looper {
    type Clock = Audio;
    type In = Heard;      // { mic: f32, press: Option<Press>, gain: Option<f32> }
    type Out = Played;    // { out: f32, reading: Reading { mode, level } }
    fn step(&mut self, _: Tick<Audio>, heard: Heard) -> Played {
        let out = self.gain.apply(self.take.hear(heard.mic, heard.press), heard.gain);
        Played { out, reading: Reading { mode: self.take.mode, level: self.meter.level(out) } }
    }
}

pub struct Painter { shown: Shown, scene: Scene<Press> }   // owns the meter's shown height and its scene

impl Machine for Painter {
    type Clock = Frame;
    type In = Look;            // { reading: Reading, pointer: Option<(f32, f32)> }
    type Out = Option<Press>;  // a press goes up, to whoever owns the take
    fn step(&mut self, _: Tick<Frame>, look: Look) -> Option<Press> {
        paint(&mut self.shown, look.reading, &mut self.scene);
        look.pointer.and_then(|(x, y)| self.scene.hit(x, y))
    }
}
```

A caller writes `audio.run(&mut *looper, &heard, &mut played)`, where `looper: Box<Looper>` is built
once and `audio: Runner<Audio>`. `Mode::decide` is a total match over a sum whose cases carry their
data.

### A machine of structures

A record whose every field is a machine is one machine whose input, output and state are records of the
same shape: the product, sequenced through a structure (higher-kinded data). `measure/src/records.rs`
writes three named loops driving a band (mixed, a gain, a meter) in each form; a test checks they are
one band, and each costs 6.8–6.9 ns a sample.

```rust
// A derive (here a macro_rules! stand-in) writes LoopsIn, LoopsOut and the product's step:
machines! { pub struct Loops, LoopsIn, LoopsOut on Audio { kick: Take, bass: Take, voice: Take } }
let LoopsOut { kick, bass, voice } = self.loops.step(t, LoopsIn { kick: (mic, k), bass: (mic, b), voice: (mic, v) });
// One struct over a shape (a GAT): Loops<Machines>, Loops<Ins>, Loops<Outs>; the step is still by hand.
pub struct Loops<F: Shape> { kick: F::Of<Take>, bass: F::Of<Take>, voice: F::Of<Take> }
// Plain, by name, or through the instance `[M; N]: Machine` (likewise `(A, B)`):
let (kick, bass) = (self.kick.step(t, (mic, k)), self.bass.step(t, (mic, b)));
let [kick, bass, voice] = self.loops.step(t, [(mic, k), (mic, b), (mic, v)]);
```

For a wrong field, the derive says ``missing field `bass` in initializer of `LoopsIn` `` or ``the trait
bound `f32: Machine` is not satisfied``, and for a field on another clock ``expected `Tick<Frame>`,
found `Tick<Audio>` ``, pointing at the macro rather than the field. The GAT form gives the trait error
at the field. Plain gives each error at the call (``expected `f32`, found `(f32, Option<_>)` ``,
``expected an array with a size of 3, found one with a size of 2``), but a part never stepped compiles.
All three compile to the same field-by-field calls. **We choose plain structs, with `(A, B)` and `[M;
N]` implementing `Machine` as instances of the product, and `Pool<M, N>` as its case whose N changes at
run time.** The derive adds no meaning and, on the looper, no brevity, since a pipe is still routed by
hand, yet it costs a proc-macro crate and errors at the macro. It earns its place when an application
has a named record that is a pure product, such as a mixer's named channels.

**A tree of machines.** With one writer per state, each clock's program is a tree: the runner is the
root, machines own their children as fields, values flow down as inputs and messages up as outputs.
Navigation is not special: "which view is shown" has an owner (a `View` machine), to which the painter's
parent routes a press. A tree is not enough in two places. Two siblings that need each other's output
are ordered by their parent, and the backward edge goes through a `Prev` in the parent, one tick late.
Two clocks cut the tree: each clock has its own tree and runner, joined only by buffers.

## 3. Buffers between clocks

```rust
pub fn latest<A: Clock, B: Clock, T: Copy>(first: T) -> (Write<A, Latest<T>>, Read<B, Latest<T>>);
pub fn queue<A: Clock, B: Clock, T, const N: usize>() -> (Write<A, Queue<T, N>>, Read<B, Queue<T, N>>);
pub fn lerp<A: Periodic, B: Clock, T: Lerp>(first: T) -> (Write<A, Lerped<T>>, Read<B, Lerped<T>>);
// Each end takes a tick of its own clock: put(Tick<A>, T); push(Tick<A>, T) -> Result<(), Full<T>>;
// read(Tick<B>) -> T; drain(Tick<B>, impl FnMut(T)).
```

*Latest* reads the last value written at or before tₘ. *Queue* gives each value once, in order; a full
queue hands back `Full(value)`. *Lerp* interpolates the writer's samples around tₘ − 1/RATE_A. Across
threads Latest is a seqlock and Queue a single-producer ring, with no lock or allocation. A crossing is
deterministic only when one runner steps both clocks, so a store records what it *read*. Flooper's
presses cross in a `Queue<(At<Audio>, Press), 64>`, where `At` is the tick a press takes effect (so
quantising to the bar is sample-exact); readings return in a `Latest<Reading>`.

## 4. The runner

```rust
pub struct Runner<C> { next: u64 }       // mints the ticks of clock C
impl<C: Clock> Runner<C> {
    pub fn step<M: Machine<Clock = C>>(&mut self, m: &mut M, input: M::In) -> M::Out;
    pub fn run<M: Machine<Clock = C>>(&mut self, m: &mut M, input: &[M::In], out: &mut [M::Out]);
}
pub struct Fixed<C: Periodic> { runner: Runner<C>, phase: u64 }   // ns × RATE, below 10⁹
pub struct Kept<O> { previous: O, current: O }
pub enum Advanced { Drawn { alpha: f32 }, Behind { dropped_ns: u64 } }
impl<C: Periodic> Fixed<C> {
    pub fn advance<M: Machine<Clock = C>>(&mut self, m: &mut M, elapsed_ns: u64,
        input: impl FnMut(Tick<C>) -> M::In, kept: &mut Kept<M::Out>) -> Advanced;
}
```

The types prove only that a tick steps a machine on its own clock; one runner per clock will come from
`Runner::new` taking the clock's driver by value, with no `Default` (the measurement crate still has
one). The sound card's runner calls `run` per block; an event runner (the page's `Runtime`) steps once
per input. `Fixed` keeps its remainder as an integer: `phase += elapsed_ns · RATE`, a step per 10⁹ in
`phase`, `alpha = phase / 10⁹`. **Law:** after a total elapsed E it has stepped ⌊E·RATE / 10⁹⌋ times,
however E was split (a float accumulator drifts). Before a batch's last tick `previous` takes `current`,
and the frame draws `lerp(previous, current, alpha)` of *readings*, not state, so a 768 KB take is never
copied. A frame owing more than `MAX` ticks drops the excess wall time and answers `Behind`; replay
counts ticks, so it stays exact.

## 5. Parts whose number changes

```rust
pub struct Id { index: u16, generation: u16 }
pub struct Pool<M, const N: usize> { slots: [Slot<M>; N], free: u16 }
enum Slot<M> { Free { next: u16, generation: u16 }, Busy { generation: u16, machine: M } }
impl<M: Machine, const N: usize> Pool<M, N> {
    pub fn spawn(&mut self, machine: M) -> Result<Id, Full<M>>;
    pub fn free(&mut self, id: Id) -> Result<M, Gone>;
    pub fn get_mut(&mut self, id: Id) -> Result<&mut M, Gone>;
    pub fn step_each(&mut self, t: Tick<M::Clock>, input: M::In, each: impl FnMut(Id, M::Out)) where M::In: Copy;
}
```

Loops, voices and rows are a pool whose capacity is in its type: the product whose N changes at run
time. **Full is an answer**: `spawn` hands the machine back, the pool unchanged, and the caller refuses,
steals the oldest, or says so. A stale `Id` answers `Gone`. Slots step in index order.

## 6. Memory

The machine tree is one value, built once at start in one `Box`; all that grows is a pool of constant
capacity, its parts named by small integers (`Id`). A store's folded state lives in columns (an array
per field, indexed by `Id`), because queries scan a field; a pool of voices keeps each voice whole. A
widget's local store is lent, not stored: for one step the owner passes down a `Local<'o, S>` (an `&'o
mut` into its columns) as an input, so the widget stores only its own fields (keeping the borrow would
make the block borrow from itself). The lifetime proves the widget cannot keep it past the step, and
that meanwhile nothing else touches those columns.

**Nothing may allocate after start** in the sound card callback (runner, tree, buffer ends), pool spawn
and free, the fixed step, or a frame after the first (the scene's vectors keep their capacity); the
typesetter and the log may, on the UI thread. **The test** is a counting `#[global_allocator]` with a
thread-local count; it checks it sees one allocation, then steps and asserts the count did not move.

**Stable Rust 1.97:** `GlobalAlloc`, `#[global_allocator]` and `Box::new_zeroed` are stable; `Allocator`
and `Vec::new_in` are not. We need neither; a state larger than the stack goes through
`vec![..].into_boxed_slice()`.

## 7. The scene; painting is a machine

```rust
pub struct Scene<N> { pub items: Vec<Item>, pub regions: Vec<(Rect, N)> }
pub enum Item { Fill { rect: Rect, rgba: u32 }, Text { at: Point, run: TextRun },
                Image { rect: Rect, id: Id }, Layer { at: Affine, id: Id } }
impl<N: Copy> Scene<N> { pub fn hit(&self, x: f32, y: f32) -> Option<N>; }
```

**Law:** `hit` gives the message of the last drawn region holding the point, or nothing. Painting is a
machine on the frame clock: its inputs are the states it shows, read only; its output is a press's
message; it owns typeset pieces keyed by content, and animation phases. Plain code and Typst both
produce scenes: a Typst page marks a region with `#region("mute-2")[mute]`, a box that records its name
and rectangle as `metadata` labelled `<region>`, and the producer parses each name once, at that edge,
into `N`. The page is **typeset when a decision changes**, into a `Layer`, and **composed every frame**
with items drawn by code (the playhead, meters) placed by behaviours sampled at the frame, or by a GPU
shader.

## 8. The page today

`viewtree::Program` is one machine on the event clock: `Model` is its state, `update` its step (`In =
Msg`, `Out = Vec<Effect>`), `view` and `subscriptions` are readings, `Runtime` its runner. **All of it
stays.** A page whose part is its own machine already holds it as a field. What changes: a part on
another clock becomes a buffer end; `Frames` and `At` become behaviours the painter samples; a widget's
state becomes a private field, and the page receives only its messages.

## 9. Measurements

Intel Xeon at 2.30 GHz, Rust 1.97, release, thin LTO; ranges over five runs, each a median of 15 rounds
of 100 s of sound or of 21 Typst runs; `cargo run --release --bin step` (or `typeset`) in `measure`
prints them.

| Typst 0.15.1 as a library, in this process | ms |
|---|---|
| embedded fonts and the standard library loaded | 2.4–2.5 |
| first compile of the control page (two buttons, four loops) | 3.8–4.8 |
| recompile: unchanged / a value changed / a row added | 0.01 / 0.28–0.30 / 0.31–0.38 |
| draw the page to a 640 × 343 pixel buffer at 2 px/pt | 0.20–0.22 |

Each changed value was new, so Typst's memo could not answer; all ten regions come back by name.

| One step | ns a sample |
|---|---|
| gain → smoother (by feedback) → echo, plain structs | 3.54–3.76 |
| the same, combinators | 2.18–2.22 |
| the same code by hand: state in a struct's fields / scalars in locals | 3.57–3.79 / 2.14–2.43 |
| the looper's core: wired / held / plain | 5.23–5.61 / 5.19–5.85 / 5.19–5.67 |
| one painter frame (scene rebuilt, one hit test), ns a frame | 12–20 |

Composition costs nothing over the same code by hand over a struct (equal output, bit for bit). Both
lose 1.4 ns to a loop holding scalars in locals: the echo's store `samples[at] = y` lands at a run-time
index in the block holding the smoother's value and `at`, so LLVM reloads both every sample (the
combinators escaped by a quirk of alias analysis). **Allocations:** 10,000 steps of the chain and of the
looper, and a painted frame with a press, allocate **0** times.

## 10. Reading: what we take, what we leave

**Elliott and Hudak, *Functional Reactive Animation* (1997)**: we take behaviours of time and timed
events, so animation is sampled; we leave integration as a primitive, which hides the step. **Elliott,
*Push-Pull FRP* (2009)**: we take decisions pushed and closed forms pulled at the frame; we leave its
runtime (`unamb`, racing threads). **Elliott, *Denotational Design with Type Class Morphisms* (2009)**:
we take a meaning that is a homomorphism for each operation (our composition and sampling laws); Rust
has no classes to carry laws, so they live here and in tests.

**Yampa (Nilsson, Courtney, Peterson 2002)**: we take signal functions, primary and causal; we leave a
variable `dt`, dynamic collections (`pSwitch`; we have pools), and combinator wiring, which read worse
and ran five times slower in debug. **Monadic stream functions and Rhine (Perez, Bärenz, Nilsson 2016;
Bärenz, Perez 2018)**: we take the MSF as a Mealy machine in a monad (here `&mut self`), clocks in
types, and buffers named by their resampling; we leave schedules as values (hardware drives our clocks)
and transformer stacks.

**Kmett's `folds` and `machines`**: `Fold a b = ∃x. (x → a → x, x, x → b)` is applicative, its `<*>` our
product of states; a Moore machine is a comonad that always has a reading (our `Out`); a fold whose step
is a monoid homomorphism is incremental, which we take for store columns (rebuilt in chunks, merged,
kept up as the log grows); we leave the coroutine `Plan` style, which needs boxed continuations.
**SuperCollider (McCartney 2002)**: a server steps unit generators in blocks at an audio and a control
rate, driven by a client's timestamped messages. It confirms that decisions travel as timestamped
messages apart from running state, and that two rates in one runner are cheap (control rate is a
`Periodic` clock at RATE/64). We leave the graph built at run time.

**Faust (Orlarey, Fober, Letz 2009)**: its algebra (sequence, parallel, split, merge, recursion with a
one-sample delay: our pipe, product, fan-out and feedback) compiles a whole graph to one loop per block
over one object's state. We take that loop (our inlined `run`) and the state as one value. Compiling the
graph whole decides once which state stays in registers across the block, the decision behind §9's 1.4
ns gap, which plain machines leave to `run` until §11 settles it. We leave a separate language. **Game
engines' fixed timestep (Fiedler 2004)**: a constant `dt` fed from an accumulator of wall time, the
remainder carried, a cap on the spiral of death, and drawing at `alpha` between the last two states. We
take all of it (§4) but the float accumulator, which drifts, and interpolating whole states rather than
readings.

## 11. Not settled

- Whether a delay-line type keeps scalars in registers, or each `run` does (1.4 ns a sample per echo);
  what flooper's log holds; safe placement of a state larger than the stack (bytemuck's `zeroed_box`
  rules out most enums); and whether flooper draws with `tiny-skia` or the GPU.
