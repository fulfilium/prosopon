# A part runs on any thread

This note is for whoever writes a program that has a sound, a compiler or a store beside its page. It says what such a
program means, where it may be cut, and what crosses the cut. It is a design. No library code follows it yet.

The answer in three lines:

- `Sends` and `Queue` are right and stay. A program keeps them where every value counts.
- **One piece is missing: the newest value, for a reader in another memory.** It is called `Tells` here, it is about thirty
  lines, and it goes beside `Sends` in `clocked::port`. It takes the place of `sourcefield`'s `enum Worker`.
- One host script opens the threads. A program names its places in one value where it is mounted. "Here" is one of them.

And two sentences of the brief are not true as they stand. "Moving a part changes when, never what" holds for what is
*known at the end*, and not for the log of what crossed ([the law](#the-law-corrected)). And a part that was moved can be
*gone*, which a part in the same memory cannot. A place adds that one answer.

## Three programs, as they should read

### `sourcefield` and its worker

The field shows a text. The typesetter works out the page of a text, in up to two seconds, on a worker.

```rust
struct SourceField {
    /// The text, told to the typesetter.
    text: Tells<String>,
    …
}

// in the step
Event::Input { source, .. } => self.text.set(source),
Event::Compiled { at, spans, checked } => {
    self.text.read(at);
    if at == self.text.at() { /* show it, as today */ }
}
Event::Stopped { why } => if let Some(at) = self.text.gone() { /* say why, at version `at` */ },

// at the end of the step, whatever the event was
if let Some(Told { at, value }) = self.text.due() {
    out.ask(Ask::Compile { at, source: value });
}
```

```ts
// where the field is mounted
typesetter: away(() => new Worker(new URL("./worker.js", import.meta.url), { type: "module" }), { limit: 2000 })
// in a test, and on a page whose texts are short
typesetter: here(typesetter)
```

**No longer written by hand:** `enum Worker { Idle, Compiling, CompilingThenAgain }` and its two matches; the text sent back
in each `Compiled`, which is there only to say which text it is about; in `sourcework.ts`, the map of numbered promises, since
the answer names its own version.

**What a reader sees:** the text is *told* to somebody. Whether a compile must start is not a state. It is computed from
"newest version" and "version under way", so nobody can forget to set it or to clear it.

**Does it get clearer?** Yes, by one state and one kind of mistake. It is not a large gain for this one crate.

**What stays:** `Complete` and `Hover` are questions about one caret. They are asked at once, beside a compile, and an answer
about another text changes nothing. They carry the version in place of the text. They could be told as a second newest value;
that would hold a question back while an old one is answered, so it is not done here.

### The looper's page and worklet

```rust
struct Looper {
    log: Vec<Decision>,
    /// Every decision counts, so it is a queue.
    out: Sends<Decision, 32>,
    /// Nothing before the first block that popped.
    sound: Option<Told<Heard>>,
}

Event::Pressed { at } => match self.out.reserve() {
    Some(permission) => { /* decide, stamp, log, send: as in design-machines.md §14 */ }
    None => self.line = Line::NoAnswer,
},
Event::Sounded(told) => {
    self.out.popped(told.value.popped);
    self.sound = Some(told);
}
```

**No longer written by hand:** the script on each side that carries bytes, and the message kinds between them. The host has
one for every program.

**What a reader sees:** two lines in the model say what crosses: a queue out, a newest value back. The count that frees
the queue is a field of that value, as it is today.

**Does it get clearer?** The program: hardly. `docs/design-machines.md` §14 has the right shape already, and this note
takes it as the example. The gain is the script that goes, and a test that plays the worklet's turns in any order.

### One store, two pages

This is piece 5 of [kept-signed-judged.md](kept-signed-judged.md). A worker holds the store and has no view. Two pages in one
tab read it.

```rust
// each page: the parts as they are today; only who computes them changes
tasks: Shared::new(Computes::server("tasks")),

// where the pages are mounted
let holder = Holder::Other("store".into());   // the worker, in the place of a server
```

```rust
// the worker: one step for a letter, from either page
Letter { from, writes, readings } => {
    self.live.take(writes);                    // a union: a write heard twice is one write
    self.pages[from].wants = readings;         // the newest wish of that page
    for page in &mut self.pages {
        page.answers.set(self.live.read(&page.wants));   // worked out once for each (reading, heads)
    }
}
```

The library has nearly all of this. `Computes::server` holds a value that a holder computed, with the heads it was computed
at, and applies the person's own writes that those heads do not cover (`crates/viewtree/src/replica.rs`). It was written for a
server. A worker is a server that is very near. `Live` (`crates/viewtree/src/live.rs`) has no view, no clock and no effects, and
its letters already name the readings that the page wants.

**No longer written by hand:** in an application, the flag for "asked" and the one for "asked again meanwhile", and the message
that says only that something moved. The value crosses, with its heads.

**What a reader sees:** a page over a worker and a page over a server are one program.

**Does it get clearer?** Yes, and it is the case that gains most. Four things the store's session must know:

1. That note guesses "a page has no replica". It cannot be so together with its first law, that a tap takes effect in the page
   at once. Between the tap and the worker's answer somebody must hold the write, and it is the page. The page holds its own
   writes that no answer covers yet, and a value with its heads. It does not hold the store.
2. When the heads move and a reading does not, the page must hear the new heads, or its own write stays "not settled" for
   ever. `Said` is `(Heads, Option<V>)`, and `None` there means "this answer has no value", which makes the kept value `Behind` and
   so asked for again. "The same value, at these heads" cannot be said today. It is a third case and that work needs it.
3. A worker that goes takes with it what the device had not kept. The page has its writes still, since no answer covered them, and sends them
   again. That is safe: they join by union.
4. `Computes::read` calls `store.history(&answer.heads)`. The page's store must answer that for heads whose events it does not
   hold. A page over a server has the same need today.

## What it means

### 1. The program with its threads forgotten

A program is a set of machines joined by wires. Some wires are crossings: the reader finds what was written *some time ago*,
and the program does not say how long. Write `⟦P⟧` for the set of all runs of `P`, one for each choice of those delays.
Write `σ` for a placement: a map from parts to threads. Then:

```text
forget(P at σ) = P                 a placement adds nothing to the program
⟦P at σ⟧ ⊆ ⟦P⟧                     each run on threads is a run that the program allowed already
⟦P at here⟧ ⊆ ⟦P⟧                  one thread is a placement like the others
```

So a program with a crossing means many runs *before* anybody chooses a thread. A thread picks among them. This is why the
test on one thread is a real test, if it tries many delays, and why it is no test if it tries only "at once".

"A thread is a far-apart machine, only very near" passes the test for state: each state has one writer, and a message says
what its writer had seen. It fails in one place, and to our advantage: a port between two threads keeps the order and loses
nothing, until one end is gone. A network promises none of that. The crossings here must not promise the network's case.

### 2. Where a machine may be cut

Where two runners meet already, and nowhere else. The types refuse the rest today:

- The parts of one `Machine` step in one `step` with one `Tick<C>`. Only a runner makes a tick, and a tick is not `Crosses`. So
  a part cannot be stepped on another thread *inside* its parent's step.
- Two machines with two runners can be joined only by a buffer or a port. These are the places where time enters. In a browser it is always
  a port, because the memories are two: `clocked::latest` and `clocked::queue` join two runners *inside* one memory, as the worklet's port and its audio.

One hole: a tick names the type of its clock, and not its runner. In a native process somebody could send a tick to another thread. No host of ours does,
and in a browser nobody can.

**A crossing is not a `Delay` with an unknown count.** `Wiring::delay` counts ticks of one clock: "a change on this input is
not heard before so many ticks". Two threads have no tick in common, so there is no count to be unknown. A `Delay::Unknown`
would also have to add and take the least with the others, and nothing would ask it anything. `Wiring` stays as it is.

[Leiserson and Saxe](https://cseweb.ucsd.edu/classes/fa23/cse248-a/papers/retiming/Leiserson.pdf) let one *move* registers
through a circuit, and a cycle keeps its count (their corollary 2). That is a law for one clock, and `delay_slides` in `clocked::laws` has it. A crossing
*adds* a delay. No theorem about moving pays for that; only the program can, by standing it.

**"Stands any delay" is a law and not a type.** A program can wire a crossing correctly and still be wrong for some delay: it can
show an answer about an older text. The simulator checks it over orders of turns. A type that claimed it would be a promise
the compiler cannot keep.

### 3. The crossings are one thing, with three edges

Let each writer number its values from 1. A state is a set of numbered values, `{(writer, number) ↦ value}`. Two states join
by union. One writer never gives a number twice, so a union never holds two values at one number.

| crossing | the state | what is left of it | join |
| --- | --- | --- | --- |
| store | events of many writers, named by their content | all | union |
| queue | one writer, no number left out | how many, and each value | the longer beginning |
| newest | one writer | the greatest number and its value | the greater number |

The newest is the queue seen through "how many, and the last". This map keeps joins: the newest of the longer beginning is the
greater of the two newest. So the laws are the same three, and they hold **with the values**:

```text
join a a = a          heard twice, nothing changes
join a b = join b a   the order of arrival does not matter
join a (join b c) = join (join a b) c
```

The newest needs *one writer*. With two, the same number can carry two values, and then the join depends on the order.

It breaks at four edges. None is forced into the table:

1. **A queue without numbers.** `Sends` puts no number on a value: it relies on the port, which keeps order and loses none. A
   number heard twice changes nothing; an unnumbered value heard twice is two values. So `Sends` is right on a port and wrong on a
   network. Its count back has the same limit: `Sends::popped` takes the last count heard, not the greatest.
2. **A queue with a missing value** is safe and stuck. The reader has a shorter beginning until the missing one comes.
3. **A queue with room for `N`.** Popping is no break: how far the reader got is a number with one writer, the reader. But the writer
   must *know* it before it may write again. This is the one crossing that waits for an answer to go on, and that is why it
   can be full. A newest value never needs it.
4. **`Lerp` and `pop_if`** give an answer that depends on the reader's clock. They are not joins. They are functions
   of a joined state *and a time*, and a replay records the time as it records every tick.

[LVars](https://users.soe.ucsc.edu/~lkuper/papers/lvars-fhpc13.pdf) have the join, and histories under "is a beginning of" as one of
their lattices. We take both. We leave their read, which waits until a threshold is passed. [CALM](https://arxiv.org/abs/1901.01930)
says the same of edge 3: what only grows needs no coordination, and a bound is not something that only grows.

### 4. What stays visible

| fact | where | the type says | the reader or writer does |
| --- | --- | --- | --- |
| may be full | queue | `Sends::reserve` gives `None` | decides nothing, and says so in one line |
| nothing came yet | newest | `Option<Told<T>>` | draws "loading", or its own first value |
| has an age | newest | `Told::at`: the writer's version, or the heads | compares it with what it asked for |
| the other end is gone | both | the event `Stopped { why }` | keeps the last value, says why, and see below |
| an audio thread neither waits nor allocates | queue to it | `T: Crosses`, whose length is fixed | |
| away for days | store | `Holder`, `Telling` | what `viewtree::live` does today; no crossing of this note |

**A thread that is slow and one that is stopped look the same from outside.** The browser tells nobody that a worker hangs, and
nobody that a port's other end is gone: a message to it [is dropped without a word](https://html.spec.whatwg.org/multipage/web-messaging.html#message-port-post-message-steps).
[Waldo and others](https://dthain.github.io/distsys-fa21/papers/Waldo1997_Chapter_ANoteOnDistributedComputing.pdf) name this as the difference
that no interface may hide. So the limit in time is a decision, and it stands where the place is chosen.

**What "gone" means depends on what the reader did with the value.** The trial below corrected this note here. The first
draft sent the newest value again to each new worker. For a text that hangs the typesetter, that hangs every new typesetter, for
ever. So:

- *The other end is a function* (a typesetter). "It could not" is an answer. `Tells::gone` counts the version as read and gives
  its number, and only a newer text goes to the next worker.
- *The other end holds state* (a worklet with its settings). A new end knows nothing. The program tells it from the start, with a
  new `Tells::new(value)`.

### 5. What is forbidden, and by what

| forbidden | refused by |
| --- | --- |
| memory that two threads write | **the browser**: a page and its workers are each a module with its own memory, and [`SharedArrayBuffer` crosses only on a page that is cross-origin isolated](https://html.spec.whatwg.org/multipage/structured-data.html#structuredserializeinternal), by [two headers](https://html.spec.whatwg.org/multipage/browsers.html#coop-same-origin-plus-coep) that we do not send. Inside one memory, **the types**: `Write` and `Read` are each owned by one end |
| a lock | **the types**: `clocked` has none, and without shared memory a lock has nothing to hold |
| waiting for another thread | **the types**: every read gives what is there, `Option` or `Full`. In a page and in a worklet **the browser** too: [their agents may not block](https://html.spec.whatwg.org/multipage/webappapis.html#obtain-a-worklet-agent). In a worker it may, so there it is the first reason alone |
| a call that hides a crossing | **the shape**: `due` gives a letter and no result. The answer comes as an event. `Promise` goes from the host's script |
| a program that knows its place | **the shape**: the place is an argument where the program is mounted, and no event names it |

One is only a rule: whoever writes their own JavaScript beside the host can do all of this. We do not try to stop them.

### 6. Who decides the places

One value where the program is mounted, read once. `sourcework.client(spawn)` is that value today, for one program:

```ts
export type Thread = { readonly post: (letter: Uint8Array) => void; readonly end: () => void }
/** Opens a thread; `heard` gets each letter, and `stopped` the reason when it is gone. */
export type Place = (heard: (letter: Uint8Array) => void, stopped: (why: string) => void) => Thread

/** What runs there. Each letter gets one letter back, and `limit` is for that answer, once the thread has loaded. */
export type Part = (letter: Uint8Array) => Promise<Uint8Array>

export const here: (part: Part) => Place
export const away: (spawn: () => Worker, how: { limit: number }) => Place
export const worklet: (context: AudioContext, name: string) => Place
```

The pages of `sourcefield` have this argument already: `worker: (ask) => Promise<SourceAnswer>`. After `stopped`, the next letter opens a new
thread, as today. A worker that speaks unasked, as a store does when another page wrote, gets no `limit` from its place.

`here` answers after the step that asked has ended, not inside it. So a program cannot come to rely on an answer in the
same step, and "here" is a delay like the others.

## The one missing piece

```rust
/// A value and its version: the first is 1, and each change adds one.
pub struct Told<T> { pub at: u64, pub value: T }

/// The writer of a newest value in another memory. A plain value, as `Sends` is.
pub struct Tells<T> { now: Told<T>, way: Way }

/// The newest version that left, and whether the other end is known to have read it.
enum Way { Read(u64), Sent(u64) }

impl<T: Clone + PartialEq> Tells<T> {
    pub fn new(value: T) -> Self;
    /// An equal value is no new version.
    pub fn set(&mut self, value: T);
    /// The version of the value now.
    pub fn at(&self) -> u64;
    /// What to send: nothing while a version is on its way, or when the newest was read.
    pub fn due(&mut self) -> Option<Told<T>>;
    /// The other end says that it read version `at`.
    pub fn read(&mut self, at: u64);
    /// The other end is gone: the version it had not answered, which counts as read.
    pub fn gone(&mut self) -> Option<u64>;
}
```

`design-machines.md` §4 says a newest value across a port is `Sends` with `N = 1`. For the *permission* that is true. Three
things are missing in it: it holds no value, so somebody must remember that there is a newer one (`CompilingThenAgain`); it numbers
nothing, so the reader cannot say which value it read; and its values have a fixed length, which a text has not.
A press in the looper stays on `Sends`.

**The reader has no type.** It keeps `Option<Told<T>>`. On a port each letter is news, because the writer sends no version twice.
Over a network the reader would join by the greater version; no program of ours needs it, so it is not built.

**A life is a port.** When a *writer* dies, its versions start again at 1, and a reader that kept version 5 would hear nothing
more. So the reader forgets the version when it gets a new thread, and the host drops the old thread's port with the thread. No
number for lives is needed, as long as no letter of the dead one is heard. The browser promises that for a worker that is
[terminated](https://html.spec.whatwg.org/multipage/workers.html#terminate-a-worker): what waits in its port is emptied.

**It is the fourth "newest" in this repository.** `viewtree::replica` keeps the newer by heads, `viewtree::reads` the last answer for
each path, `prosopon-balancingpole` the letter with the greatest time. All three are *readers*, each with its own order, and
the shared part is one comparison, so no type is taken out of them. The *writer's* half is what was written again and again: `Worker`
here, two flags in an application, `Quiet`/`Rung` in `sources.ts` (`bell`). `Tells` is that half. `bell` stays: it guards
no value, it only says "look again" at the device's store.

## The law, corrected

The brief's law has two halves, and the first needs a condition.

1. **Replay.** With the same inputs and the same reads at each crossing, the logs and the readings are equal, on any number of threads.
   A replay needs nothing else. (`clocked` promises this for one thread already.)
2. **It ends in the same place.** For two placements and the same inputs from outside, the readings are equal once everything has
   arrived, *or a part was gone and the reading says so*. It needs a program whose reading is a function of the joined state.
3. **The logs of what crossed are equal only without a "newest".** A newest value skips. The same changes of the text are three compiles on one
   schedule and one on another. With queues alone they are equal: that is a
   [Kahn network](https://users.soe.ucsc.edu/~lkuper/papers/lvars-fhpc13.pdf), where each part reads one queue and never asks whether it
   is empty. The looper reads two inputs, and is still equal because each decision carries its sample.
4. **What a person decides rests on what they saw.** If a page shows a reading that came late, the person may press something
   else. No law can make those two logs equal. The write must say what it rested on, and the store's writes do (their `deps`).

And the others of the brief:

5. **A reader never waits, and never sees half a value.** A letter is whole or it has not come. Two newest values can still be from two
   moments. What must be read together is *one* value: the looper's count and its reading are one `Told`.
6. **What did not change costs nothing at the reader.** `set` with an equal value makes no version, so nothing is sent.
7. **At most one version is on its way**, so a page that is held for an hour finds one letter, not ten thousand.

## The trial

A scratch program of 400 lines, not in the repository, plays *every* order of up to 9 turns between a page and a typesetter in two
memories. After each it lets everything arrive, and compares with the text set in the page's own memory. The pull request has its source.

| what may happen besides typing and arriving | orders | end elsewhere |
| --- | --- | --- |
| nothing more | 349,525 | 0 |
| the worker dies, and hears the newest text again | 488,281 | 0 |
| a text is too slow | 488,281 | 0 (133,336 end with "it could not", for the text now shown) |
| letters come twice and out of order | 335,923 | 0 |
| a letter is lost | 97,656 | 54,442, all with an older value and none with a wrong one |
| lost, twice, out of order, and sent again | 960,800 | 0 |
| the *writer* dies, the reader keeps its version | 488,281 | 123,798 |
| the *writer* dies, the reader begins anew | 488,281 | 0 |
| the same, and late letters of the dead one are heard | 488,281 | 116,620 |

- On the plain port, at most one letter was on its way in all orders.
- Every replay from the recorded events gave the same log of asks and the same reading.
- The log of asks for three changes of the text had 2, 3 or 4 entries (the first text is one of them). This is what corrected the law.
- A lost letter is safe and stuck. So `Tells` is for a port. A network needs an alarm that sends again, and `viewtree::live` has one.

A second trial, in Chromium 159, held the page's thread for 400 ms while messages went to a worklet every 10 ms. Through a port that
joins a worker to the worklet directly, the longest silence was 20 ms. From the page it was 398 ms. In the same browser a worker that had posted two
letters, and was terminated before the page came to read them, was not heard at all.

## What each costs

**A key and the sound.** The looper's key must reach the worklet without waiting for a frame.

- A key comes to the page's thread and to no other: [`KeyboardEvent` is exposed to `Window` only](https://w3c.github.io/uievents/#idl-keyboardevent).
- The step for the key ends in a `postMessage`, before the page is painted. So it waits for no frame. It waits for the *task that is
  running*. No crossing removes that wait, and a worker between the key and the sound would only add to it.
- So the long task must leave the page, not the key: the compiler, the store, a large fold. This is what places are for.
- What is left is a late arrival, and `design-machines.md` §14 has the answer: the decision carries the sample that the person heard.
  A place changes when it is heard, and not where it sits in the loop.
- MIDI could go round the page. The specification lets a [`MIDIAccess`](https://webaudio.github.io/web-midi-api/#MIDIAccess) move to a worker, though
  only the page can ask for it. Chromium 159 had no `MIDIAccess` in a worker. A port can go from a worker straight to the worklet,
  as the trial did. Nothing here is built for it.

**The audio thread allocates nothing in Rust.** It reads a `Queue`, and what comes in is `Crosses`, of a fixed length, pushed into
the module's memory. The message itself is made by the browser and by JavaScript, today as after this: Web Audio
[warns that an event loop on this thread does such work](https://webaudio.github.io/web-audio-api/#processing-model-background). The host posts back only after a block that popped, so a
held note costs no message. `Tells` compares and clones, so it stays on the page's side. If a worklet ever tells a newest value, its value must be `Copy`.

**A text.** `set` compares two strings and `due` copies one, for each compile. Today the text is copied for the compile and
comes back with the answer. It comes back no more.

**A store.** The worker works a reading out once for each change of the store, however many pages want it. What crosses is
copied, and reading the copy is work on the page's thread. If a reading is large, that cost is real. It must be measured in piece 5 before anything is done about it.

## What a browser gives a thread

| | page | worker | worklet |
| --- | --- | --- | --- |
| keys and pointers | yes | [no](https://w3c.github.io/uievents/#idl-keyboardevent) | no |
| a canvas | yes | [`OffscreenCanvas`](https://html.spec.whatwg.org/multipage/canvas.html#the-offscreencanvas-interface) | no |
| `requestAnimationFrame` | yes | [yes, if a page owns it](https://html.spec.whatwg.org/multipage/imagebitmap-and-animations.html#animation-frames) | no |
| may block | no | [yes](https://html.spec.whatwg.org/multipage/webappapis.html#obtain-a-dedicated/shared-worker-agent) | [no](https://html.spec.whatwg.org/multipage/webappapis.html#obtain-a-worklet-agent) |
| shared memory with the page | | [with two headers](https://developer.mozilla.org/en-US/docs/Web/JavaScript/Reference/Global_Objects/SharedArrayBuffer#security_requirements) | the same |
| when the page is frozen | stops | [stops too](https://wicg.github.io/page-lifecycle/#worklets-workers) | see there |

- A port [keeps the order](https://html.spec.whatwg.org/multipage/web-messaging.html#port-message-queue) of its messages. It has no bound, and tells nobody that a message was read.
- The specification advises [an acknowledgement of one's own](https://html.spec.whatwg.org/multipage/web-messaging.html#broadcasting-to-many-ports) to know that the other end lives. `read` is that.
- A page that wakes after a hold may hear its alarm before the letter that waits: they come from two task sources, and the specification
  gives no order between them. Then a good worker is stopped as too slow. `sourcework.ts` can do this today. Step 3 answers it: an alarm that
  comes much too late says that the page was held, and starts again.

**Shared memory is left out.** It would save a copy and a message. It needs two headers from everybody who serves a page of ours, and they
change what else that page may embed. No measurement asks for it.

## The simulator

Step 3 of the work. `simulator` runs pages, devices, a server and a network from one list of moves. For threads it needs:

- **Two more ways for a parcel**: from a page to its thread, and back. On each, only the oldest arrives, as for a device's `Keep`.
  *A thread's turn is the arrival of its oldest letter*, so no move says "now thread X runs".
- **One more move: a thread is gone.** Its letters are lost both ways, and the next one starts empty.
- **Nothing for "held"**: a schedule in which its letters do not arrive is a thread that is held.
- **Nothing for the limit in time**: it is an alarm, and `Wait` passes time.
- **For a worklet, one move: a block is due.** Its clock does not follow from letters.

The laws are those that are there, `replays` and `converges`, with "or it says that a part is gone" added to the second.
As before, a move that names what is not there changes nothing, so every list of moves is a schedule.

`converges` over orders of *few* turns should be complete, as in the trial. All orders of eight turns take
seconds: the whole trial takes three, and each fault in its table shows first within three turns.

## What the person sees

For `sourcefield`, step 2 of the work. The looper and piece 5 write theirs with their own work.

- **Before.** The text, and the page of that text.
- **A letter typed, within 100 ms.** The letter stands in the text. The page is the one of the text before.
- **On its way.** The same. More letters can be typed, and none waits.
- **Done.** The page of the newest text. The page of a text that is gone is not shown.
- **Kept, with the box out of reach.** Does not arise: the typesetter is in the browser.
- **Refused, too slow.** The last page stays. "This text took too long to set, so the last page is kept."
- **Refused, the worker broke.** The last page stays. "the typesetter stopped"
- **Undone.** Undo gives a text as typing does. If a text comes back while its first compile is under way, its page shows after the
  second compile. Today it shows after the first, and is then compiled again all the same.

The last line is a small loss, seen for as long as one compile, when a person types a letter and takes it back at once.

## The questions before a new concept

`Tells`:

1. **Meaning.** The writer's half of "the greatest version and its value".
2. **Already there.** `Sends<T, 1>` has the permission only. `clocked::latest` is for two runners in *one* memory, and its value is `Copy`.
3. **Law.** Laws 2, 6 and 7 above, over every order of turns.
4. **By construction.** "Something newer waits" is not stored, so it cannot be wrong. Two versions on the way cannot be written.
5. **What goes.** `enum Worker`; the text in `Compiled`; the numbered promises of `sourcework.ts`; in applications, the two flags.
6. **Language.** No sum of commands hides here.

`Place`:

1. **Meaning.** None: it chooses among the runs that the program has.
2. **Already there.** `sourcework.client(spawn)`, for one program and one kind of thread.
3. **Law.** Law 2, for `here` and for `away`.
4. **By construction.** A program gets no word that says where its part is.
5. **What goes.** `client` and `serve` in `sourcework.ts`, and the looper's two scripts.
6. **Language.** No.

## What the abstraction is worth

- **Said once now:** at most one on its way, and the newest next.
- **Nobody can write any more:** a newer text that is known and marked nowhere; two texts under way; an answer taken for another text's. One mistake stays possible: a program that hears `Stopped` and does not call `gone` sends nothing more. The simulator's law finds it.
- **Possible now:** the same page tested with its worker in the test's own thread, over all orders; a second reader of a worker's value; one page over a worker or over a server.
- **What the next author must know:** two questions. *Does every value count?* Then `Sends`. *Only the newest?* Then `Tells`. And: say what the person reads when it is gone.
- **What a reader must hold in mind:** that a `Told` is from some time ago.

Refused, with the form that was tried:

- **One type for both crossings**, with a parameter for "all" or "the newest". Their writers differ in what they give when they cannot send:
  one refuses the *person*, the other keeps the value. A common type would have to hide that, and it is the fact that matters most.
- **A derive that makes the crossing from a machine's `In`, `Out` and `Reading`.** It is tempting: an input is a queue, an output is a queue, and a reading is a newest value.
  Three programs are too few to know that it is always so. `sourcefield`'s text is an input, and is a newest value.

## Two simplicities

**Behaviour.** For the person nothing gets more complicated. One thing gets slower: the page of a text that was left and came back at once.

**Code.** One state fewer in `sourcefield`, and one script for all threads in place of one for each program. More complicated: a `Compiled` names a
number, and a reader must look up which text had it. A test in `sourcefield` reads less plainly for that.

## What is taken, and what is left

- [Hydro](https://hydro.run/docs/hydro/reference/correctness/determinism): **taken**, that the law is equal *final* values, that the fault a channel can have is declared at the channel, and that
  [the simulator runs the same code](https://hydro.run/docs/hydro/reference/simulation/). **Left**, its types for the order and the place of a stream and its compile in stages. They pay for hundreds of
  streams over many machines. We have three crossings.
- **LVars**: the join is taken, the read that waits is left.
- **Retiming**: taken for what it does not say.
- **Kahn**: taken for law 3.
- **Actors**: left. A mailbox takes every message of every kind and has no bound. Here each crossing says what it carries.

## How they would go about it

- **Conal Elliott** writes the program's meaning first, and finds that the delays are in it before the threads are.
- **Leslie Lamport** strikes "the same log" and asks: which log? He numbers what each writer writes, and needs no common clock.
- **Edward Kmett** shows that the newest is the image of the queue, and that the map keeps joins. He also asks for one writer.
- **Joe Hellerstein** marks the bound of the queue as the only thing that waits for an answer.
- **Joe Armstrong** asks what the second worker does with the text that killed the first. The first draft had no good answer.
- **Aaron Turon** gives the writer's end to one owner and wants no type for the reader's, because it would own nothing.
- **Alexis King** replaces three counters by `Read(v)` and `Sent(v)`.
- **Justin Le** wants the crossing from the machine's three types, and agrees to wait for a fourth program.
- **Evan Czaplicki** reads the page and wants two questions, not three laws.
- **The Rust maintainers** put it beside `Sends`, with the same names where the meaning is the same.

## The order of the work

1. This note. Then stop until it is read.
2. `Tells` and `Told` in `clocked::port`, with laws 2, 6 and 7 over every order of few turns; `sourcefield` on them; `enum Worker` goes. The sentence in
   `design-machines.md` §4 about `N = 1` is then half true. That file belongs to another session, so that session corrects it.
3. `Place`, `here` and `away`, in the place of `sourcework.ts`; the simulator's parcels and its move; `sourcefield`'s pages run in both places.
4. The looper, in its repository, with `worklet`. Piece 5, in the store, after its pieces 4 and 2.

## What was chosen

1. **No threads in `Wiring`.** A crossing is not a count of ticks.
2. **The program holds the writer's end**, not the host. Then a test needs no host, and the model says what is on its way.
3. **`Tells` is for ports.** A network has `viewtree::live`.
4. **A version is a `u64`** and does not wrap, so "greater" is always right.
5. **"It could not" is an answer.** A value that broke a thread is not sent to the next one.
6. **`worklet` waits for step 4**, because the looper is its first user.
