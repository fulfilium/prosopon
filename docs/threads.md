# A part runs on any thread

This note is for whoever writes a program that has a sound, a compiler or a store beside its page. It says what such a
program means, where it may be cut, and what crosses the cut. The newest value is built
(`clocked::port::Tells`, and `sourcefield` uses it), and so is `away`, which runs a function on a worker. The rest is a design; [the order of the work](#the-order-of-the-work) says what is left.

The answer in three lines:

- `Sends` and `Queue` are right and stay. A program keeps them where every value counts.
- **One piece was missing: the newest value, for a reader in another memory.** It is `Tells`, beside `Sends` in
  `clocked::port`. It took the place of `sourcefield`'s `enum Worker`.
- The host needs no new kind of thing. A page is given a function from an ask to an answer, as `sourcefield`'s is today. That
  function runs here or on a worker, and the program cannot tell. `away` is the one script that makes it for a worker, for all programs.

One would expect that moving a part changes when, and never what. That holds for what is *known at the end*, and not for the
log of what crossed: a newest value skips, and how often it skips depends on the threads ([the law](#the-laws)). It also
needs a part that is still there, and a part that was moved can be *gone*. The program must have an answer for that before
anybody moves it: "it could not".

## Three programs

### `sourcefield` and its worker

The field shows a text. The typesetter works out the page of a text, in up to two seconds, on a worker. Before `Tells`:

```rust
enum Worker { Idle, Compiling, CompilingThenAgain }

fn compile(&mut self, out: &mut Out) {
    self.worker = match self.worker {
        Worker::Idle => { out.ask(Ask::Compile { source: self.source.clone() }); Worker::Compiling }
        Worker::Compiling | Worker::CompilingThenAgain => Worker::CompilingThenAgain,
    };
}
// and when the answer comes, a second match that sets `Idle` and may compile again
```

With it:

```rust
struct SourceField {
    /// The text, told to the typesetter. Both begin with the empty text, and nobody asks about it.
    text: Tells<String>,
    …
}

fn compile(&mut self, out: &mut Out) {
    if let Some(Versioned { at, value }) = self.text.due() {
        out.ask(Ask::Compile { at, source: value });
    }
}

// in the step
Event::Input { source, .. } => self.text.set(source),      // and asks for a frame
Event::Opened { .. } | Event::Framed => self.compile(&mut out),
Heard::Compiled { at, spans, checked } => {                 // "it could not" comes as this too
    if let Some(source) = self.text.read(at) && source == *self.text.value() {
        /* keep `Said { source, said }` and show the page */
    }
    self.compile(&mut out);                                 // in the same step, see "The newest value"
}
```

The letters of one frame are still one compile, because `due` is called at the frame and not at the letter.

**No longer written by hand:** `enum Worker` and its two matches, and the text sent back in each `Compiled`, which was there
only to say which text it is about. `Tells` kept the letter, so `read` says it.

**What a reader sees:** the text is *told* to somebody. "A newer text waits" is not a state. It is computed from the text
now and the last letter, so nobody can forget to set it or to clear it.

**Does it get clearer?** Yes, by one state and one kind of mistake. It is not a large gain for this one crate.

**What stays:** `Complete` and `Hover` are questions about one caret. They are asked at once, beside a compile, and an answer
about another text changes nothing. They send the text and hear it back.

### The looper's page and worklet

Today, from `docs/design-machines.md` §14, and afterwards:

```rust
struct Looper {
    log: Vec<Decision>,
    /// Every decision counts, so it is a queue.
    out: Sends<Decision, 32>,
    /// What the worklet said last: the newest reading, and how many decisions it has popped.
    sound: Option<Heard>,
}

Event::Pressed { at } => match self.out.reserve() {
    Some(permission) => { /* decide, stamp, log, send */ }
    None => self.line = Line::NoAnswer,
},
```

**No longer written by hand:** nothing, in the first steps of this work. The scripts on both sides are written by hand still. The
looper's own session can take them out when a second program has a worklet and shows what they share.

**Does it get clearer?** No. It has the right shape already, and this note takes it as the example. It gains a test that plays
the worklet's turns in any order.

**When the worklet is gone** the page starts a new one. It must start a new `Sends` with it, because the counts of the old one speak of a queue that
no longer exists. The new worklet is told the loops from the log. A press that was sent and not popped is in the log, with its sample in the past; it
is part of the loop and is not sounded late.

### One store, two pages

This is piece 5 of [kept-signed-judged.md](kept-signed-judged.md). A worker holds the store and has no view. Two pages in one
tab read it. Today an application writes something like this, once for each reading:

```ts
worker.onmessage = () => { if (asked) again = true; else { asked = true; ask() } }     // "something moved"
const answered = () => { asked = false; if (again) { again = false; asked = true; ask() } }
```

Afterwards, a page's parts are as they are over a server, and the worker has one line for each page:

```rust
// the page
tasks: Shared::new(Computes::server("tasks")),

// the worker
struct Reader { wants: Vec<Reading>, seen: Tells<(Heads, Vec<Reading>)> }

Letter { from, writes, wants, read } => {
    self.store.join(writes);                     // a union: a write heard twice is one write
    let page = self.pages.entry(from).or_default();
    page.wants = wants;                          // the whole list of what the page shows, each time
    page.seen.read(read);
}
Closed { page } => self.pages.remove(&page),     // the host ended the page

// at the end of each step
for (page, reader) in &mut self.pages {
    reader.seen.set((self.store.heads(), reader.wants.clone()));   // another wish is news too, when the store is still
    if let Some(Versioned { at, value: (heads, wants) }) = reader.seen.due() {
        out.letter(page, at, answers(&self.store, &heads, &wants));
    }
}
```

This is a sketch: `join`, `answers` and the list of wants are new work of that piece. What exists is the page's half.
`Computes::server` holds a value that a holder computed, with the heads it was computed at, and applies the person's own writes that
those heads do not cover (`crates/viewtree/src/replica.rs`). In the page's script the worker is one more `Holds` beside `store` in
`web/src/prosopon/sources.ts`, which posts to a worker in the place of a `fetch`.

**No longer written by hand:** the flag for "asked" and the one for "asked again meanwhile", and the message that says only
that something moved. The value crosses, with its heads.

**The answer worked out fifty times.** Fifty changes arrive while one letter is on its way. The worker only sets the heads fifty times. The
readings are worked out when `due` gives a letter: once for the first change, and once for the newest when the page has answered. The page
works out nothing. Two pages that want the same reading cost two, unless the worker keeps the last answer by its reading and heads.

**What a reader sees:** a page over a worker and a page over a server are one program.

**Does it get clearer?** Yes, and it is the case that gains most. Six things the store's session must know:

1. That note guesses "a page has no replica". It cannot be so together with its first law, that a tap takes effect in the page
   at once. Between the tap and the worker's answer somebody must hold the write, and it is the page. The page holds its own
   writes that no answer covers yet, and a value with its heads. It does not hold the store.
2. When the heads move and a reading does not, the page must hear the new heads. If it does not, its own write is applied on top of
   the value again and again, also after somebody else undid it. `Said` is `(Heads, Option<V>)`, and `None` there means "this answer has no
   value", so the kept value becomes `Behind` and is asked for again. "The same value, at these heads" is a third case and cannot be said today.
3. `Computes::asks` names a reading only while its value is missing or behind. A worker that speaks unasked needs the standing list of what the page
   shows. That list is new.
4. A worker that goes takes with it what the device had not kept. The page has its writes still, since no answer covered them, and sends them
   again. That is safe: they join by union.
5. `Computes::read` calls `store.history(&answer.heads)`. The page's store must answer that for heads whose events it does not
   hold. A page over a server has the same need today.
6. A page inside a tab is closed by the host, which says so. A tab that closes takes its worker with it. A worker shared by *tabs* would need another way
   to know that a reader is gone, because the browser does not say it.

## What it means

### 1. The program with its threads forgotten

A program is a set of machines joined by wires. Some wires are crossings: the reader finds what was written *some time ago*,
and the program does not say how long. Write `⟦P⟧` for the set of all runs of `P`, one for each choice of those delays.
Write `σ` for a placement: a map from parts to threads. Then:

```text
forget(P at σ) = P                 a placement changes no line of the program
⟦P at σ⟧ ⊆ ⟦P⟧                     each run on threads is a run that the program allowed already
⟦P at here⟧ ⊆ ⟦P⟧                  one thread is a placement like the others
```

The runs of `P` include those in which a part stops and the program hears "it could not". `here` never picks one of those, so a test of them
needs a schedule that does.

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

Let each writer number its values from 1; 0 is the value that both ends begin with. A state is a set of numbered values, `{(writer, number) ↦ value}`. Two states join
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

Several writers are therefore one buffer for each writer. The state is a map from the writer to what it wrote, and two maps
join entry by entry. No writer touches another's entry, so no lock and no order between writers is needed, and the three laws
hold because they hold for each entry. What the reader makes of the entries (the greatest, the sum, the entry of the writer
that goes first) is a function of the joined state. It belongs to the program and is no part of the buffer. `flooper-linux`,
of the flooper repository, is the example: the window, the microphone and the MIDI keyboards each have their own buffer into
the sound (`crates/flooper-linux/src/wire.rs`).

A join that changes nothing should wake nobody. Today:

- **It holds in `Tells`.** `due` gives no letter when the value equals the one the last answer was about.
- **It holds only in part in `clocked::Latest`.** The `FRESH` bit lets `read` leave the slots as they are when nothing was
  put. `put` compares nothing, so an equal value is marked fresh. `read` does not tell its caller whether something was
  put; `take` does.
- **It does not hold in `Facts::join`.** It gives the joined value and does not say whether that differs from the one before,
  so a caller cannot stop there without a comparison of its own.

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
| nothing came yet | newest | `Option<Versioned<T>>` | draws "loading", or its own first value |
| has an age | newest | `Versioned::at`: the number of the letter, or the heads | the writer looks up what it was about: `read` gives it |
| the other end is gone, a function | newest | the answer `Unanswered { ask, why }`, as today | keeps the last value and says why |
| the other end is gone, with its state | both | a new `Tells`, a new `Sends` | tells the new end everything, from the start |
| the other end is held (frozen) | both | nothing: it looks like a slow one | keeps drawing the last value; at most one letter waits for it |
| an audio thread neither waits nor allocates | queue to it | `T: Crosses`, whose length is fixed | plays what is there, and silence or the held note when nothing is |
| away for days | store | `Holder`, `Telling` | what `viewtree::live` does today; no crossing of this note |

**A thread that is slow and one that is stopped look the same from outside.** The browser tells nobody that a worker hangs, and
nobody that a port's other end is gone: a message to it [is dropped without a word](https://html.spec.whatwg.org/multipage/web-messaging.html#message-port-post-message-steps).
[Waldo and others](https://dthain.github.io/distsys-fa21/papers/Waldo1997_Chapter_ANoteOnDistributedComputing.pdf) name this as the difference
that no interface may hide. So the limit in time is a decision, and it stands where the place is chosen.

**What "gone" means depends on what the reader did with the value.** The trial corrected this note here, and then a second
reader made it shorter. The first draft sent the newest value again to each new worker. For a text that hangs the typesetter, that hangs every
new typesetter, for ever. So:

- *The other end is a function* (a typesetter). "It could not" is an answer, and `sourcefield` has it already: `Answer::Unanswered`, one for each
  ask that failed. For `Tells` it is an answer to that letter, so only another text goes to the next worker.
- *The other end holds state* (a worklet with its loops). A new end knows nothing. The program begins a new crossing and tells it from the start.

A question that hangs the worker fails alone. `away` gives the worker one ask at a time, so a compile that waits behind a slow `Hover` stays
in the page and goes to the next worker. It fails only if that worker does not load.

### 5. What is forbidden, and by what

| forbidden | refused by |
| --- | --- |
| memory that two threads write | **the browser**: a page and its workers are each a module with its own memory, and [`SharedArrayBuffer` crosses only on a page that is cross-origin isolated](https://html.spec.whatwg.org/multipage/structured-data.html#structuredserializeinternal), by [two headers](https://html.spec.whatwg.org/multipage/browsers.html#coop-same-origin-plus-coep) that we do not send. Inside one memory, **the types**: `Write` and `Read` are each owned by one end |
| a lock | **the types**: `clocked` has none, and without shared memory a lock has nothing to hold |
| waiting for another thread | **the types**: every read gives what is there, `Option` or `Full`. In a page and in a worklet **the browser** too: [their agents may not block](https://html.spec.whatwg.org/multipage/webappapis.html#obtain-a-worklet-agent). In a worker it may, so there it is the first reason alone |
| a call that hides a crossing | **the shape**: `due` gives a letter and no result, and a program's step cannot wait. The answer comes as an event. The host's script holds a `Promise`; no program sees it |
| a program that knows its place | **the shape**: the place is an argument where the program is mounted, and no event names it |

One is only a rule: whoever writes their own JavaScript beside the host can do all of this. We do not try to stop them.

### 6. Who decides the places

One value where the program is mounted, read once: the page of `sourcefield` takes `worker: (ask: SourceAsk) =>
Promise<SourceAnswer>`. A function in the page's own memory has that type already, so "here" needs nothing from the host. "Away" is one
function for every program (`web/src/prosopon/away.ts`), and `serve` is the whole script of its worker:

```ts
export const away: <Ask, Answer>(how: {
  readonly spawn: () => Worker
  readonly loading: number
  readonly limit: number
  readonly unanswered: (ask: Ask, why: "Unloaded" | "Slow" | "Broke") => Answer
}) => (ask: Ask) => Promise<Answer>
export const serve: <Ask, Answer>(loading: Promise<(ask: Ask) => Promise<Answer>>) => void
```

```ts
serve(sourcework.load(assets))                                                              // the worker's script

worker: await sourcework.load(assets)                                                       // here
worker: away({ spawn: () => new Worker(url, { type: "module" }), ...sourcework.waits })     // on a worker
```

- A promise is kept after the step that asked has ended, and never inside it. So a program cannot come to rely on an answer in the
  same step, and "here" is a delay like the others.
- The program says the words for each `why`, because the person reads them.
- An ask that throws broke the worker, so it is stopped and the next ask starts a new one. This note said first that the function answers such an ask itself and goes on.
  The browser showed why it may not: after a text that crashed the compiler, every later text failed too, until the page was loaded
  again. "Here" has no thread to start anew, so a function that can crash belongs away.
- Loading has a limit of its own, `loading`. The worker gets one ask at a time and the others wait in the page, so the limit of an ask
  starts when the worker begins it, and a slow ask fails alone.
- A worker that could not load is stopped, so the next ask starts a new one.
- Neither limit counts time in which the page was held (see [below](#what-a-browser-gives-a-thread)). In a hidden page the browser
  makes every timer late, so there a slow worker is stopped only once the page is seen again.

A worklet and a store do not fit this type, because they speak unasked. The looper has its two scripts, and a store has `Holds`. One type for
all three would be a channel with two ends and no law, which is what the browser gives already.

## The newest value

```rust
/// A value and the number of the letter that carries it.
pub struct Versioned<T> { pub at: u64, pub value: T }

/// The writer of a newest value in another memory. A plain value, as `Sends` is. One for each reader.
pub struct Tells<T> { value: T, way: Way<T> }

/// The last letter, and whether it was answered.
enum Way<T> { Read(Versioned<T>), Sent(Versioned<T>) }

impl<T: Clone + PartialEq> Tells<T> {
    /// What both ends begin with. It counts as letter 0, answered, and is not sent.
    pub fn new(value: T) -> Self;
    pub fn set(&mut self, value: T);
    /// The value now.
    pub fn value(&self) -> &T;
    /// The next letter: none while one is on its way, or when the last answer was about this value.
    pub fn due(&mut self) -> Option<Versioned<T>>;
    /// The other end answered letter `at`: the value it was about. None, and no change, for any letter but the one on its way.
    pub fn read(&mut self, at: u64) -> Option<T>;
}
```

**The writer keeps the letter, value and all.** The first form of this note kept only its number. But an answer is about a text, and the
typesetter is a function, so the answer is right again whenever the text is the same again. A number loses that: a text that was left and
came back was compiled twice. The letter costs one more copy of the value, for as long as it is the last one.

**An answer that is not kept needs `due` in the same step.** `due` gives nothing for the value that was answered last. So a program that
drops an answer, because the text has moved on, and calls `due` only at the next frame, can wait for ever: type `a`, frame, type `b`, the answer
for `a` is dropped, type `a` again, and nothing is due. `sourcefield` calls `compile` in the step of the answer, and then `b` is
on its way at once. A program that cannot do so keeps each answer with the value it was about. No type holds this rule. The trial finds the fault
in six turns. The test of `Tells` plays every order of six, and the test of `sourcefield` every order of seven, with the frame as one of them.

`Sends` with `N = 1` gives the *permission* that a newest value needs: at most one on its way. Three
things are missing in it: it holds no value, so somebody must remember that there is a newer one (`CompilingThenAgain`, in the old `enum Worker`); it numbers
nothing, so the reader cannot say which value it read; and its values have a fixed length, which a text has not.
A press in the looper stays on `Sends`.

**The reader has no type.** It keeps `Option<Versioned<T>>`. On a port each letter is news, because the writer sends no letter twice.
Over a network the reader would join by the greater number; no program of ours needs it, so it is not built.

**A life is a port.** When a *writer* dies, its numbers start again, and a reader that kept letter 5 would hear nothing
more. So the reader forgets the letter when it gets a new thread, and the host drops the old thread's port with the thread. No
number for lives is needed, as long as no letter of the dead one is heard. The browser promises that for a worker that is
[terminated](https://html.spec.whatwg.org/multipage/workers.html#terminate-a-worker): what waits in its port is emptied.

**It is the fifth "newest" in this repository.** `viewtree::replica` keeps the newer by heads, `viewtree::reads` the last answer for
each path, `prosopon-balancingpole` the letter with the greatest time. These three are *readers*, each with its own order, and
the shared part is one comparison, so no type is taken out of them. `viewtree::live` is a writer, and nearly the same one:
its value is the heads, and it has an alarm that sends again, because a network loses letters. It cannot serve a text, which has no heads. What was left is the *writer's* half for a plain value:
the old `enum Worker` in `sourcefield`, two flags in an application. `Tells` is that. `bell` in `sources.ts` stays: it guards no value, it only says "look again".

## The laws

One would expect one law with two halves: on any threads the logs are equal, and so are the readings. The logs are not (3), and the
readings are equal only at the end, and only while no part is gone (2).

[design-machines.md](design-machines.md) §15 asks the same question for clocks: when does the schedule not matter? It names three ways: the
reader waits, the value says its time, or the values are joined. It says that a `latest` is none of the three. Both notes are right, about two moments. What a reader
finds *on the way* depends on the schedule, so a replay holds what was read (1). What it has *at the end* does not, because the letters of a newest value join by the
greater number (2).

1. **Replay.** With the same inputs and the same reads at each crossing, the logs and the readings are equal, on any number of threads.
   A replay needs nothing else. (`clocked` promises this for one thread already.)
2. **It ends in the same place.** For two placements and the same inputs from outside, the readings are equal once everything has
   arrived, *or a part was gone and the reading says so*. It needs a program whose reading is a function of the joined state.
3. **The logs of what crossed are equal only without a "newest", and while no queue is full.** A newest value skips. A text that is typed, changed and changed back is three
   compiles on one schedule and one on another. With queues alone they are equal: that is a
   [Kahn network](https://en.wikipedia.org/wiki/Kahn_process_networks), where each part reads one queue and never asks whether it
   is empty. The looper reads two inputs, and is still equal because each decision carries its sample.
   A queue with room for `N` is no such network when its writer asks "is it full?": one schedule takes the press and another refuses it. The refusal is said to the
   person, and what was refused is not in the log.
4. **What a person decides rests on what they saw.** If a page shows a reading that came late, the person may press something
   else. No law can make those two logs equal. The write must say what it rested on, and the store's writes do (their `deps`).

5. **No order of threads breaks a law of the application**, if the law was true for every run in `⟦P⟧`. That is not a gift of the threads. It is
   what the application must show, and the simulator is how: it tries the runs. A law that says "after this press, that reading"
   is false for some run as soon as a crossing lies between them. It must say "once all has arrived", and allow the two exceptions: a press that was
   refused, and a part that could not.

And three laws about what crosses:

6. **A reader never waits, and never sees half a value.** A letter is whole or it has not come. Two newest values can still be from two
   moments. What must be read together is *one* value: the looper's count and its reading are one letter.
7. **What did not change costs nothing at the reader.** The value that the reader answered last is not sent again, also when
   other values came and went between.
8. **At most one letter is on its way**, so a page that is held for an hour finds one letter, not ten thousand.

## The trial

A scratch program, not in the repository, plays *every* order of turns, up to the number shown, between a page and a typesetter in two
memories. After each it lets everything arrive, and compares with the text set in the page's own memory. The pull request has its source.

| what may happen besides typing and arriving | turns | orders | end elsewhere |
| --- | --- | --- | --- |
| nothing more | 9 | 349,525 | 0 |
| the worker stops, or a text is too slow | 8 | 488,281 | 0 (161,688 end with "it could not", for the text now shown) |
| the same, and late letters of the dead worker are heard | 8 | 488,281 | 0 (161,786) |
| letters come twice and out of order | 7 | 335,923 | 0 |
| a letter is lost | 7 | 97,656 | 41,408, all with an older value and none with a wrong one |
| lost, twice, out of order, and sent again | 7 | 960,800 | 0 |
| the *writer* dies, the reader keeps its letter | 8 | 488,281 | 40,172 |
| the *writer* dies, the reader begins anew | 8 | 488,281 | 0 |
| the same, and late letters of the dead one are heard | 8 | 488,281 | 54,390 |

- On the plain port, at most one letter was on its way in all orders. No letter was sent twice.
- Every replay from the recorded events gave the same log of asks and the same reading.
- The log of asks for three changes of the text had 1 or 3 entries. This is why law 3 has its condition.
- A lost letter is safe and stuck. So `Tells` is for a port. A network needs an alarm that sends again, and `viewtree::live` has one.

The two forms of `Tells` were then played side by side, on the same orders. All compiles that finished, and all turns after which the person has neither a page
nor a word for the text that is there:

| | turns | compiles, number kept | letter kept | turns without a page, number kept | letter kept |
| --- | --- | --- | --- | --- | --- |
| a plain port | 9 | 692,820 | 590,800 | 306,982 | 270,686 |
| the worker stops | 8 | 601,622 | 543,312 | 294,132 | 248,490 |
| the text can be emptied too | 8 | 961,072 | 847,732 | 460,398 | 439,742 |
| letters gathered to a frame | 8 | 623,702 | 590,164 | 456,058 | 453,316 |

In no order does the letter form compile more, or lack a page where the other has one. It is worse in two ways:

- **A text that came back is not tried twice.** Type `a`, type `b`, type `a` again, and the worker stops. The number form sends `a` to the next worker, and the letter
  form says "it could not": 13,654 of the 488,281 orders. This is the rule above, that a value which broke a thread is not sent to the next one. The number form
  broke that rule here.
- **An answer dropped without `due` in the same step** can leave the person without a page for ever: 1,320 of 488,281 orders, and none with the number form. With each
  answer kept beside its text it is none again.

Another trial, in Chromium 159, held the page's thread for 400 ms while messages went to a worklet every 10 ms. Through a port that
joins a worker to the worklet directly, the longest silence was 20 ms. From the page it was 398 ms. In the same browser a worker that had posted two
letters, and was terminated before the page came to read them, was not heard at all.

The last one pressed a real key in Chromium 159, eight times each. With a frame that took 200 ms to draw after the key, the worklet had the key at the same
reading of the audio clock at which the page sent it, and the frame was done 200 ms later. With a task of 200 ms already running, the key waited about 160 ms for that task.

## What each costs

**A key and the sound.** The looper's key must reach the worklet without waiting for a frame.

- A key comes to the page's thread and to no other: [`KeyboardEvent` is exposed to `Window` only](https://w3c.github.io/uievents/#idl-keyboardevent).
- The step for the key ends in a `postMessage`, before the page is painted. So it waits for no frame. It waits for the *task that is
  running*. No crossing removes that wait, and a worker between the key and the sound would only add to it.
- So the long task must leave the page, not the key: the compiler, the store, a large fold. This is what threads are for.
- What is left is a late arrival, and `design-machines.md` §14 has the answer: the decision carries the sample that the person heard.
  A thread changes when it is heard, and not where it sits in the loop.
- MIDI could go round the page. The specification lets a [`MIDIAccess`](https://webaudio.github.io/web-midi-api/#MIDIAccess) move to a worker, though
  only the page can ask for it. Chromium 159 had no `MIDIAccess` in a worker. A port can go from a worker straight to the worklet,
  as the trial did. Nothing here is built for it.

**The audio thread allocates nothing in Rust.** It reads a `Queue`, and what comes in is `Crosses`, of a fixed length, pushed into
the module's memory. The message itself is made by the browser and by JavaScript, today as after this: Web Audio
[warns that an event loop on this thread does such work](https://webaudio.github.io/web-audio-api/#processing-model-background). The host posts back only after a block that popped, so a
held note costs no message. `Tells` compares and clones, so it stays on the page's side. If a worklet ever tells a newest value, its value must be `Copy`.

**A text.** `due` compares two strings, and copies the text twice for each compile: one for the letter, one to keep. `read` copies it once more, for
`Said`. Before `Tells` it was copied for the compile and came back with the answer. For `Complete` and `Hover` it still does.

**A store.** The worker works a reading out when a letter may leave, for each page that wants it. What crosses is
copied, and reading the copy is work on the page's thread. If a reading is large, that cost is real. It must be measured in piece 5 before anything is done about it.

## What a browser gives a thread

| | page | worker | worklet |
| --- | --- | --- | --- |
| keys and pointers | yes | [no](https://w3c.github.io/uievents/#idl-keyboardevent) | no |
| a canvas | yes | [`OffscreenCanvas`](https://html.spec.whatwg.org/multipage/canvas.html#the-offscreencanvas-interface) | no |
| `requestAnimationFrame` | yes | [yes, if a page owns it](https://html.spec.whatwg.org/multipage/imagebitmap-and-animations.html#animation-frames) | no |
| may block | no | [yes](https://html.spec.whatwg.org/multipage/webappapis.html#obtain-a-dedicated/shared-worker-agent) | [no](https://html.spec.whatwg.org/multipage/webappapis.html#obtain-a-worklet-agent) |
| shared memory with the page | | [with two headers](https://developer.mozilla.org/en-US/docs/Web/JavaScript/Reference/Global_Objects/SharedArrayBuffer#security_requirements) | the same |
| when the page is frozen | stops | [stops too](https://wicg.github.io/page-lifecycle/#worklets-workers) | not measured |

- A port [keeps the order](https://html.spec.whatwg.org/multipage/web-messaging.html#port-message-queue) of its messages. It has no bound, and tells nobody that a message was read.
- The specification advises [an acknowledgement of one's own](https://html.spec.whatwg.org/multipage/web-messaging.html#broadcasting-to-many-ports) to know that the other end lives. `read` is that.
- A page that wakes after a hold may hear its alarm before the letter that waits: they come from two task sources, and the specification
  gives no order between them. Then a good worker would be stopped as too slow. So the alarm of `away` runs in
  short pieces, and a piece that ended late does not count, because the page was held in it. So the worker is stopped only after a piece in which the page
  ran, and the page has heard what waited by then.

**Shared memory is left out.** It would save a copy and a message. It needs two headers from everybody who serves a page of ours, and they
change what else that page may embed. No measurement asks for it.

## The simulator

`sourcefield` does not need it. It is one `Machine` with a wire of its own, and `simulator` runs whole programs of `prosopon` in a `World`. Its law
runs in its own tests, over every order of few turns (`clocked::laws::every_order`), as the trial does.

Piece 5 needs it, because its pages are such programs and its store is one. For threads the simulator then needs:

- **Two more ways for a parcel**: from a page to its thread, and back. On each, only the oldest arrives, as for a device's `Keep`.
  *A thread's turn is the arrival of its oldest letter*, so no move says "now thread X runs".
- **One more move: a thread is gone.** Its letters are lost both ways, and the next one starts empty.
- **Nothing for "held"**: a schedule in which its letters do not arrive is a thread that is held.
- **Nothing for the limit in time**: it is an alarm, and `Wait` passes time.

The looper would need one move more, "a block is due", because the worklet's clock does not follow from letters. Its own session decides that.

The laws are those that are there, `replays` and `converges`, with "or it says that a part is gone" added to the second.
As before, a move that names what is not there changes nothing, so every list of moves is a schedule.

`converges` over orders of *few* turns should be complete, as in the trial. All orders of eight turns take
seconds: the whole trial takes under three. Each fault in its first table shows within four turns, and the answer that is dropped needs six.

## What the person sees

For `sourcefield`, steps 2 and 3 of the work. The looper and piece 5 write theirs with their own work.

- **Before.** The text, and the page of that text.
- **A letter typed, within 100 ms.** The letter stands in the text. The page is the one of the text before.
- **On its way.** The same. More letters can be typed, and none waits.
- **Done.** The page of the newest text. The page of a text that is gone is not shown.
- **Kept, with the box out of reach.** Does not arise: the typesetter is in the browser.
- **Refused, too slow.** The last page stays. "This text took too long to set."
- **Loading.** The text without colours, and an empty page. More letters can be typed. After a minute it counts as not loaded.
- **Refused, the worker broke.** The last page stays. "The typesetter stopped. It is started again when the text changes."
- **Refused, the typesetter did not load.** "The typesetter did not load. It is tried again when the text changes."
  The next text starts a new worker.
- **The page was held and wakes.** The page of the newest text, after at most one compile more. A good worker is not stopped for the time of the hold.
- **Undone.** Undo gives a text as typing does. If the page of that text still stands, it is right again at once, as today. If the text comes back while its own
  compile is under way, its page shows when that compile ends, as today, and it is not compiled again. If that compile fails, the line says so, and the text is tried again once another text was answered between.

## The questions before a new concept

`Tells`:

1. **Meaning.** The writer's half of "the greatest number and its value".
2. **Already there.** `Sends<T, 1>` has the permission only. `clocked::latest` is for two runners in *one* memory, and its value is `Copy`.
3. **Law.** Laws 2, 7 and 8 above, over every order of turns.
4. **By construction.** "Something newer waits" is not stored, so it cannot be wrong. Two letters on the way cannot be written, and neither can a number without its value.
5. **What goes.** `enum Worker` and the text in `Compiled`, which are gone; in applications, the two flags.
6. **Language.** No sum of commands hides here.

`away` is no new concept. It is what `sourcework.client` was, with the facts about the typesetter as arguments, and `client` is gone.

## What the abstraction is worth

- **Said once now:** at most one on its way, and the newest next.
- **Nobody can write any more:** a newer text that is known and marked nowhere; two texts under way; an answer taken for another text's. Two mistakes stay possible. A program that hears an answer and does not call `read` sends nothing more: the first test with two texts finds it. A program that drops an answer and does not call `due` in that step can wait for ever: a test of six turns finds it.
- **Possible then:** a second program with a worker, without a second script; a worker that pushes the newest value to several pages.
- **What the next author must know:** two questions. *Does every value count?* Then `Sends`. *Only the newest?* Then `Tells`. And: say what the person reads when it is gone.
- **What a reader must hold in mind:** that a `Versioned` is from some time ago.

Refused, with the form that was tried:

- **One type for both crossings**, with a parameter for "all" or "the newest". Their writers differ in what they give when they cannot send:
  one refuses the *person*, the other keeps the value. A common type would have to hide that, and it is the fact that matters most.
- **A derive that makes the crossing from a machine's `In`, `Out` and `Reading`.** It is tempting: an input is a queue, an output is a queue, and a reading is a newest value.
  Three programs are too few to know that it is always so. `sourcefield`'s text is an input, and is a newest value.
- **A type `Place` for every kind of thread**, with an event `Stopped` for the program. The first draft had it. It said less than `Unanswered`, which names the ask, and
  it fitted neither the store nor the looper.

## Two simplicities

**Behaviour.** For the person nothing gets more complicated, and nothing gets slower. A text that came back while its compile was under way, and whose compile fails, is tried once and not twice.

**Code.** One state fewer in `sourcefield`, and one script for all workers that answer asks. `Said { source, said }` stays, and a `Compiled` names a number and not its text. More complicated: the rule about `due` in the step of an answer, which an author must know.

## What is taken, and what is left

- [Hydro](https://hydro.run/docs/hydro/reference/correctness/determinism): **taken**, that the law is equal *final* values, that the fault a channel can have is declared at the channel, and that
  [the simulator runs the same code](https://hydro.run/docs/hydro/reference/simulation/). **Left**, its types for the order and the place of a stream and its compile in stages. They pay for hundreds of
  streams over many machines. We have three crossings.
- **LVars**: the join is taken, the read that waits is left.
- **Retiming**: taken for what it does not say.
- **Kahn**: taken for law 3, with its limit at a full queue.
- **Actors**: left. A mailbox takes every message of every kind and has no bound. Here each crossing says what it carries.

## How they would go about it

- **Conal Elliott** writes the program's meaning first, and finds that the delays are in it before the threads are.
- **Leslie Lamport** strikes "the same log" and asks: which log? They number what each writer writes, and need no common clock.
- **Edward Kmett** shows that the newest is the image of the queue, and that the map keeps joins. They also ask for one writer.
- **Joe Hellerstein** marks the bound of the queue as the only thing that waits for an answer.
- **Joe Armstrong** asks what the second worker does with the text that killed the first. The first draft had no good answer.
- **Aaron Turon** gives the writer's end to one owner and wants no type for the reader's, because it would own nothing.
- **Alexis King** replaces three counters by `Read(letter)` and `Sent(letter)`.
- **Justin Le** wants the crossing from the machine's three types, and agrees to wait for a fourth program.
- **Evan Czaplicki** reads the page and wants two questions, not three laws.
- **The Rust maintainers** put it beside `Sends`, with the same names where the meaning is the same.

## The order of the work

1. Done: this note.
2. Done: `Tells` and `Versioned` in `clocked::port`, with laws 2, 7 and 8 over every order of few turns; `sourcefield` on them; `enum Worker` is gone. The host still
   sends `Unanswered`, so nothing in it changed but the number in place of a text.
3. Done: `away` in the place of `sourcework.client`, with the limit for loading, the end of a worker that could not load or broke, and the hold.
4. The looper, in its repository. Piece 5, in the store, after its pieces 4 and 2, with the simulator's two ways and its move, which nothing uses before it.

## What was chosen

1. **No threads in `Wiring`.** A crossing is not a count of ticks.
2. **The program holds the writer's end**, not the host. Then a test needs no host, and the model says what is on its way.
3. **`Tells` is for ports.** A network has `viewtree::live`.
4. **A letter's number is a `u64`** and does not wrap, so "greater" is always right.
5. **"It could not" is an answer.** A value that broke a thread is not sent to the next one. The answer that exists, `Unanswered`, serves.
6. **No common script for worklets.** The looper is the only program that has one.
7. **The names.** `Told`, `Place` and `Part` are public in our crates already and mean other things, so the pair is `Tells` and `Versioned`.
