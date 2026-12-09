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
makes, so stepping a machine of another clock does not compile. Composition is plain Rust, and each form
means the composite of the meanings:

| Form | Plain Rust | Meaning |
|---|---|---|
| in sequence | `let y = self.a.step(t, x); self.b.step(t, y)` | `⟦a ; b⟧ = ⟦b⟧ ∘ ⟦a⟧` |
| side by side | `(self.a.step(t, x), self.b.step(t, y))` | `⟦a ‖ b⟧ = zip ∘ (⟦a⟧ × ⟦b⟧) ∘ unzip` |
| feedback | `let (o, z) = self.a.step(t, (x, self.z.get())); self.z.set(z);` | `(oₙ, zₙ) = a(xₙ, zₙ₋₁)` |
| state | the struct's fields | `S = S_a × S_b` |

**What the monad does not give, and where it comes from.** Machines with *different* states compose as
struct fields (the product), and borrowing a field is the lens that focuses a step on its part. Side by
side is a split borrow of two fields, which the borrow checker proves disjoint. Feedback, the arrows'
`loop`, reads only a field of type `Prev<Z>`, the value from the tick before: that delay makes the
recursion guarded, and it is visible in the type. A monadic step may do anything depending on its state,
but Rust's types fix the layout whatever `step` does: only control flow and which pool slots are full
vary at run time. Against arrows we lose a graph we could inspect or draw, as Faust can.

**Hidden or exposed.** A machine's author sees its state as `Self` (the state monad's view); its parent
sees a type with a `step` and private fields (the Mealy view). Both name the type, so
`Runner<Audio>::run::<Looper>` monomorphises to one function with every step inlined, no vtable and no
box, and `const _: () = assert!(size_of::<Looper>() <= 1 << 20);` holds a budget.

### The one-page test

`measure/src/pages.rs` writes the looper's core (record, stop, overdub, play, a gain that slews, a level
meter) and the painter of its control page once in each candidate: **wired**, a combinator library
(`lift`, `mealy`, `then`, `beside`, `feedback`) whose machines are handed their state; **held**, a trait
`fn step(&self, state: &mut Self::State, input)` whose runner holds a separate state type; and
**plain**, structs whose fields are the parts. A test checks that the three give equal outputs at every
tick of a scripted second. In release they cost the same (5.2–5.9 ns a sample); in debug, wired costs 82
ns against 17. Wired reads worst: its middle is tuple plumbing (`lift(|((x, mode), to)| ((x, to),
mode))`). Held reads as well as plain but splits each machine in two types and buys nothing `&mut self`
lacks (a snapshot is a `Clone`, a replay a fresh value given the log). **Plain wins**; the framework
gives only what plain Rust does not: clocks, buffers, runners, recorded inputs, pools and the scene.

```rust
pub struct Looper { take: Take, gain: Ramp, meter: Meter }

impl Machine for Looper {
    type Clock = Audio;
    type In = Heard;      // { mic: f32, press: Option<Press>, gain: Option<f32> }
    type Out = Played;    // { out: f32, reading: Reading { mode: Mode, level: f32 } }
    fn step(&mut self, _: Tick<Audio>, heard: Heard) -> Played {
        let out = self.gain.apply(self.take.hear(heard.mic, heard.press), heard.gain);
        Played { out, reading: Reading { mode: self.take.mode, level: self.meter.level(out) } }
    }
}

#[derive(Default)]
pub struct Painter { shown: Shown, scene: Scene<Press> }   // owns the meter's shown height, and its scene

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

A caller writes `audio.run(&mut *looper, &heard, &mut played)`, where `looper: Box<Looper>` is built once
and `audio: Runner<Audio>`. `Mode::decide` is a total match over a sum whose cases carry their data.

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

*Latest* reads the last value written at or before tₘ. *Queue* gives every value once, in order, and a
push into a full queue hands back `Full(value)` for the writer to decide on. *Lerp* interpolates the
writer's samples around tₘ − 1/RATE_A, one period late so both exist. Across threads, Latest is a
seqlock and Queue a single-producer ring, with no lock or allocation. A crossing is deterministic when
one runner steps both clocks, not when hardware drives them, so a store records what it *read*.
Flooper's presses cross in a `Queue<(At<Audio>, Press), 64>` drained at the first tick of each block,
where `At` names the tick the press takes effect, so quantising to the bar is sample-exact. Readings
return in a `Latest<Reading>`.

## 4. The runner

```rust
pub struct Runner<C> { next: u64 }       // the one owner of clock C; mints its ticks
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

The sound card's runner calls `run` for each block; an event runner (the page's `Runtime`) steps once
per input. `Fixed` carries its remainder as an integer: `phase += elapsed_ns · RATE`, it steps once for
each 10⁹ in `phase`, and `alpha = phase / 10⁹`. **Law:** after a total elapsed time E it has stepped
⌊E·RATE / 10⁹⌋ times, however E was split (a float accumulator drifts). Before a batch's last tick
`previous` takes `current`, and the frame draws `lerp(previous, current, alpha)`: *readings*, the small
output, not state, so a 768 KB take is never copied. When a frame owes more than `MAX` ticks (the spiral
of death), the runner drops the excess wall time and answers `Behind`. Replay counts ticks, not wall
time, so it stays exact.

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

Loops, voices and rows are a pool whose capacity is in its type. **Full is an answer**: `spawn` hands
the machine back, the pool unchanged, and the caller refuses, steals the oldest (free, then spawn), or
says so on screen. A stale `Id` answers `Gone`, its slot's generation having moved on. Slots step in
index order, so a pool is deterministic.

## 6. Memory

The machine tree is one value, built once at start in one `Box`; all that grows is a pool of constant
capacity, its parts named by small integers (`Id`). A store's folded state lives in columns (an array
per field, indexed by `Id`), because queries scan a field; a pool of voices keeps each voice whole. A
widget's local store borrows from its owner (`Local<'o, S>` holds an `&'o mut` into the owner's
columns), so it cannot outlive the owner and needs no `Rc`.

**Nothing may allocate after start** in the sound card callback (runner, tree, buffer ends), pool spawn
and free, or the fixed step, nor in a frame after the first (the scene's vectors keep their capacity).
Typesetting and appending to the log may; they run on the UI thread when a decision changes. **The
test** is a counting `#[global_allocator]` with a thread-local count, so tests running side by side do
not mix. It checks that it sees one allocation, then steps and asserts the count did not move
(`measure/tests/laws.rs`).

**Stable Rust 1.97:** `GlobalAlloc`, `#[global_allocator]`, `Box::new_uninit` and `Box::new_zeroed` (the
last two finish with `unsafe`) are stable; the `Allocator` trait and `Vec::new_in` are not
(`allocator_api`; `allocator-api2` and `bumpalo` carry them). We need none: the block is taken once from
the global allocator. With no safe placement, a state larger than the stack goes through
`vec![..].into_boxed_slice()`, as the take's tape does.

## 7. The scene; painting is a machine

```rust
pub struct Scene<N> { pub items: Vec<Item>, pub regions: Vec<(Rect, N)> }
pub enum Item { Fill { rect: Rect, rgba: u32 }, Text { at: Point, run: TextRun },
                Image { rect: Rect, id: Id }, Layer { at: Affine, id: Id } }
impl<N: Copy> Scene<N> { pub fn hit(&self, x: f32, y: f32) -> Option<N>; }
```

**Law:** `hit` gives the message of the last drawn region holding the point (the one on top), or
nothing; a region carries the application's message type `N`. Painting is a machine on the frame clock:
its inputs are the states it shows, read only; its output is a press's message; it owns a cache of
typeset pieces keyed by content, and animation phases. Plain drawing code and Typst are both producers.
A Typst page marks a region with `#region("mute-2")[mute]`, a box that records its name and rectangle as
`metadata` labelled `<region>`. The producer queries these and parses each name once, at that edge, into
`N` (a name that does not parse is a typesetting error). The page is **typeset when a decision
changes**, into a `Layer`, and **composed every frame** with items drawn by code (the playhead, the
meters) placed by behaviours sampled at the frame; fast animation can be a GPU shader given the same
behaviour's parameters.

## 8. The page today

`viewtree::Program` is one machine on the event clock: `Model` is its state, `update` its step (`In =
Msg`, `Out = Vec<Effect>`), `view` and `subscriptions` are readings, and `Runtime` is its runner;
`viewtree::Stepper` is the plain form. **All of it stays.** A page whose part is its own machine already
holds the part's state as a field and maps its messages by hand, which is the plain form. What changes:
a part on another clock becomes a buffer end held as a field; the `Frames` and `At` sources that drive
animation become behaviours the painter samples; and a widget's own state becomes a private field, its
changes seen by nobody else, and the page receives only its messages.

## 9. Measurements

Intel Xeon at 2.30 GHz, Rust 1.97, release, thin LTO; ranges over five runs, each a median of 15 rounds
of 100 s of sound or of 21 Typst runs. `cargo run --release --bin step` (or `--bin typeset`) in
`docs/design-machines/measure` prints them.

| Typst 0.15.1 as a library, in this process | ms |
|---|---|
| embedded fonts and the standard library loaded | 2.4–2.5 |
| first compile of the control page (title, two buttons, four loops of two regions each) | 3.8–4.8 |
| recompile: nothing changed / one decided value changed / a loop's row added | 0.01 / 0.28–0.30 / 0.31–0.38 |
| draw the page to a 640 × 343 pixel buffer at 2 px/pt | 0.20–0.22 |

Each changed value was new, so Typst's memo could not answer from an earlier compile; all ten regions
come back by name. Typesetting on a decision fits in a 16.7 ms frame many times over.

| One step | ns a sample |
|---|---|
| gain → smoother (by feedback) → echo, plain structs | 3.54–3.76 |
| the same, combinators | 2.18–2.22 |
| the same code by hand: state in a struct's fields / scalars in locals | 3.57–3.79 / 2.14–2.43 |
| the looper's core: wired / held / plain | 5.23–5.61 / 5.19–5.85 / 5.19–5.67 |
| one painter frame (scene rebuilt, one hit test), ns a frame | 12–20 |

Composition costs nothing: the plain chain costs what the same code by hand over a struct costs, with
equal output bit for bit. Both lose 1.4 ns to a loop holding its scalars in locals. The assembly shows
why: the echo's store `samples[at] = y` lands at a run-time index in the block that holds the smoother's
value and `at`, so LLVM reloads both every sample (the combinator form escaped by a quirk of alias
analysis). A machine may override `run` to keep its scalars in locals (2.2 ns). **Allocations:** 10,000
steps of the chain, 10,000 of the looper and a painted frame with a press allocate **0** times.

## 10. Reading: what we take, what we leave

**Elliott and Hudak, *Functional Reactive Animation* (1997).** We take behaviours of continuous time and
timed events, so animation is sampled, not stepped. We leave integration as a primitive: it hides the
step determinism needs, and its streams leak space.

**Elliott, *Push-Pull FRP* (2009).** We take its split: decisions pushed, closed forms pulled at the
frame. We leave its runtime (`unamb`, racing threads), which allocates and is not deterministic.

**Elliott, *Denotational Design with Type Class Morphisms* (2009).** We take the method (the meaning is
a homomorphism for each operation), which gives our composition table and the sampling law. We leave
nothing, but Rust has no classes to carry the laws, so they live here and in tests.

**Yampa (Nilsson, Courtney, Peterson 2002).** We take signal functions as primary and causal, with
signals that are never values. We leave continuous time over a variable `dt`, dynamic collections
(`pSwitch`; we have fixed pools), and combinator wiring, which read worse and ran five times slower in
debug.

**Monadic stream functions and Rhine (Perez, Bärenz, Nilsson 2016; Bärenz, Perez 2018).** We take the
MSF as a Mealy machine in a monad (here `&mut self`), clocks in types, and buffers named by their
resampling. We leave schedules as values (hardware and threads drive our clocks) and transformer stacks.

**Kmett's `folds` and `machines`.** `Fold a b = ∃x. (x → a → x, x, x → b)` is applicative, its `<*>` a
product of states (our struct of fields); a Moore machine is a comonad that always has a reading (our
`Out`, read by the painter). A fold whose step is a monoid homomorphism is incremental, which we take
for store columns: rebuilt in chunks, merged, or kept up as the log grows. We leave the coroutine `Plan`
style, which needs boxed continuations.

**Faust (Orlarey, Fober, Letz 2009).** Its algebra (sequence, parallel, split, merge, recursion with a
one-sample delay) compiles a graph to one loop over struct fields; rustc's inliner does the same for
plain machines. We leave a separate language, and a graph we could draw.

**Fixed timestep (Fiedler, *Fix Your Timestep!*, 2004).** We take the accumulator, the cap on the spiral
of death, and drawing at `alpha`; we make the accumulator an integer and interpolate readings, not
states.

**SuperCollider (McCartney 2002).** A server steps unit generators in blocks at an audio and a control
rate, driven by a client's timestamped messages; synths meet on buses. It confirms that decisions travel
as timestamped messages apart from running state, which lives where it is computed, and that two rates
in one runner are cheap and deterministic (control rate is a `Periodic` clock at RATE/64, stepped by the
audio runner). We leave the graph built at run time (`/s_new`, node numbers), buses named by bare
integers, and the network between client and server.

## 11. Not settled

- Whether a delay line gets a type that keeps its scalars out of the reloaded block, or `run` is left to
  the author to override (1.4 ns a sample per echo is at stake).
- Whether flooper's log holds presses only, takes kept as snapshots, or also each press's tick.
- Safe placement of a state larger than the stack: bytemuck's `zeroed_box` needs `Zeroable`, which rules
  out most enums.
- How flooper draws natively (`tiny-skia`, as Typst does, or the GPU); the scene does not depend on it.
