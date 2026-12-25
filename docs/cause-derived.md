# Readings that answer the person's act, known by construction

Status: the Prosopon part is built. The plan covers one Prosopon PR and then one application PR that
takes its pin. It was written against Prosopon `master` at #53 and the application's #475 at
`e7f93365`. The stages at the end are kept as they were planned. What they call a turn was later
dropped: a write is named by the object it seals, and nothing numbers the person's steps.

## The question

Today a page says which later readings answer the person's own act. It does this through
`Program::Cause`, `Program::owes(&Effect) -> Vec<Cause>` and `Program::settles(&Msg) -> Vec<Cause>`
(`crates/viewtree/src/program.rs`). The runtime keeps `owed: BTreeSet<Cause>`. A message that
settles one of them is the person's (`Whose::Person`) and goes through at once. A reading that
settles none is held behind the Still gate until the person looks or the window would not move.

The application in #475 writes the lists for six pages. It uses a closed sum of fifteen causes,
`runtime::Due`, plus `Owed` in settings. One of those lists is wrong in a way that no test catches:
`held::fold_settles` returns `Landing` for every fold. So another device's fold, which carries none
of this tab's acts, is taken as this person's answer, and it goes through the gate unheld.

The question is whether the runtime can know, from what it already sees, which reading answers
which act, so that pages write nothing. The answer here is yes, for every act in #475, and two
general pieces do it:

- (a) **the asks of an answer are the person's**: an answer to one of the person's asks is the
  person's, and the asks its frame makes are the person's too, transitively, but for a timer's, which
  nobody waits for. `Again` counts as such an ask.
- (c) **a write and a frontier**: a write of the person's is known by the object it seals, and is
  pending on every page the tab shows, whichever of them made it. A reading carries the frontier of
  the store state it was read at. A reading is the person's when its state includes a pending
  write. A write stops pending when the state includes the box's last word on it.

(b), the optimistic page, is not needed for correctness. It stays a choice a page may make. The
algebra section shows why an optimistic page then passes the gate without any of this, and why it
still cannot stand alone.

With (a) and (c), `Program::Cause`, `owes`, `settles` and the runtime's `owed` go away. So do the
application's `Due`, `Owed`, `held::settles`, `fold_settles`, `refusal_owed`,
`waiting::stages_in_cards` as a cause source, and every page's `owes` and `settles` impls. The
Still gate stays as it is: `still()`, and the last model the page was allowed to show.

## Meaning (what a page is)

A store is a join-semilattice of states. A state is a set of sealed events closed under
ancestry, named by its frontier (its heads). Two replicas' states join by union. A reading of a
source is a function of one state: `read_src : State -> R`. It is monotone in the only sense that
matters here: the reading at a larger state is the newer one.

A page is a function of what it has heard and what the person has done:

```
page : (Readings, Steps) -> View      where Readings = Source -> (State, R)
```

The person's step `a` does two things. It changes the view at once: `act(a) : View -> View`, the
page's own update. It may also seal a write `w(a)` into the tab's replica, which the box later reads,
folds and answers.

A reading **answers the person** when the state it was read at contains `w(a)` for some step `a`
the person has made and not yet seen to its end. That is the whole definition. It is a fact about
the state, the frontier, and not about the page. So the runtime can decide it if each reading
carries its frontier and each write is named. No page has to restate it as a list of causes.

The **end** of a write is the box's last word on it: the box has read it, and nothing the box says
is still waiting on it. That covers a refusal, a price, a landing and a closed round of a question.
The end is also a monotone predicate on the state. Once a state includes the end, every larger
state does too.

## Algebra (the homomorphism, and what `still` is)

Write `s` for a state, `a` for a person's step, and `s + a` for the state with `w(a)` added. The
page is **optimistic for `a`** when

```
view(fold(s + a)) = act(a)(view(fold(s)))
```

That is, drawing the act at once and later reading the state that includes it give the same view.
This is a homomorphism from the free monoid of acts on states to the monoid of view endomaps.

`still(shown, newest, window)` returns `Taken` exactly when, through the window's run of
rows (the items of lists), the newest view equals the shown one, where equality is "same keys in the same order, each
`alike` as the painter patches". Write `π_w` for that projection. Then

```
still(shown, newest, w) = Taken   iff   π_w(view(newest)) = π_w(view(shown))
```

So `still` is exactly "what was heard since acts as the identity seen through the window". Nothing
more is hidden in it. It ignores what is outside the window by design.

Now put the two together. Say the page drew `act(a)` at the tap, so `shown = act(a)(view(fold s))`,
and the reading of `s + a` arrives. If the homomorphism holds, then `view(fold(s + a)) = shown`, so
`π_w` sees the identity and the gate takes the reading with no cause at all. That is candidate (b).
It fails in exactly the places where the box adds something the tab could not draw:

- a **refusal**: the act does not hold;
- a **price** or **standing** the box computes;
- a **re-sort** by a key the box assigns;
- a **return**: a todo comes back open because a lifecycle or revise moved it;
- the **answer** to a question.

In each of these places the reading moves the window, and only a pending write can say it is the person's.
Also, (b) cannot tell two devices apart. Another device's fold that happens to leave the window
alone is taken too. That is harmless to see, but by the law below it is not the person's. So (b)
is a property a page may have, which makes its own readings cheap. (c) is what makes "the
person's" a fact.

## Every hand-written `owes` in #475, and what covers it

The key is (a) for the asks of an answer, (b) for an optimistic page, and (c) for the write and
frontier. "End" means the box has read the write and is not waiting on it.

| Page | Act (effect) | Cause it owes today | Settled today by | Covered by | Why |
|---|---|---|---|---|---|
| todo, todos (`runtime::owes`) | any `AppEffect::Act` | `Landing` | any fold (`fold_settles`, unconditionally) | (c) | The box's fold carries `read`, the heads of every chain it read. The act's object is under those heads. Another device's fold does not include it, which fixes the bug. |
| todo, todos | any `AppEffect::Act` | `Refusal` | `Unsents.refused` non-empty (`refusal_owed`) | (c) | A refusal record names the refused object, so it names the write. Today any refusal, even of another act, settles it. |
| todo, todos | any `AppEffect::Act` | `Priced` | a `Prices` reading | (c), after the wire change | Prices are computed at the fold's heads. `PricesPayload` gains `read` (see the frontier section). |
| todo, todos | `Act::Lifecycle`, `Act::Revise` | `Return(todo)` | a fold with that todo `Open` | (c) | The return is in the box's fold that includes the write. Including the write is enough. No per-todo key is needed. |
| todos | `Core{ask: Ask::Reading{at}}` | `Read(at)` | the `Ask::Reading` answer | (a) | It is the answer to an ask made by the frame of a person's reading. |
| todos | `Ask::Tree{n}` | `Drawn(n)` | the `Ask::Tree` answer | (a) | The same, one step further: the reading answer's frame asks for the tree. |
| todos | `Act::Add` (its `ask: Ask::Added`) | `Added` | the `Ask::Added` answer | (a) | It is the answer to the person's own Post. |
| secretary | any `AppEffect::Act` | `Landing`, `Refusal` | a `Hold::Stream` reading; `Refusal` if `stream.refused` non-empty | (c) | Same as the todo rows. The stream reading carries the lines store's heads. |
| secretary | `Core::Line` (a question) | `Answer` | a stream with nothing waiting and an answered last round | (c), with the end | The write stays pending until the end: the box has read the line and does not list it as waiting. That is the same "nothing waiting" test, keyed by the line's object instead of "the last round". |
| mail | `CancelWatch` | `Read("watches")` | a `Hold::Watches` reading, or a `Done`/`Found` ask standing | (c), then (a) | The `Hold::Asks` reading that includes the cancel is the person's by (c). Its frame issues `Effect::Again{Watches}` (mail.rs ~389), whose reading is then the person's by (a). |
| mail | any act on an ask | `Landing`, `Refusal` | ask standings `Waiting`, `Done`, `Found`, `Declined`, `Conflict` | (c) | The standings live in the asks store. The reading carries its heads. A refusal or conflict names the object. |
| inbox | `Undoable` (`LetGo`) | `Undo` | `Answered LetGo` | (a) | It is the answer to the person's own ask. |
| inbox | any owing act | `Standing` | a `Card(_)` reading | (c) | The card is read from the store and carries its heads. |
| inbox | any owing act | `Verdict`, `Posting`, `Taken`, `Refusal`, `Landing` | `Rows(Cards)` via `waiting::stages_in_cards` | (c) | Each of these is a stage of the same write in the box's lines. Including the write makes the reading the person's. The end (not waiting) ends the write. The page no longer maps stages to causes. |
| inbox | any owing act | `Waits` | `Rows(Waiting)` | (c), after the wire change | `WaitingPayload` gains `read`. |
| inbox | any owing act | `Proposed` | `Rows(Proposals)` | (c), after the wire change | The proposals reading (`DrawnPayload`) gains `read`. |
| settings | `Post`, `Core`, `NewKey`, `Act`, `Put`, `Endorse` | `Overview`, `Device`, `Rows`, `Card`, `Answer` | any `Held` of those, and any `Answered` | (a) for `Answer`, `Overview`, `Device`; (c) for `Rows`, `Card` | The answer is the person's by (a). Its frame issues `again()` (settings.rs ~561) for the overview, which is then theirs by (a). `Rows` and `Card` are store readings, as in the inbox. |
| settings | `Again` | `Overview` | a `Held Overview` | (a) | `Again` is an ask. Its reading is the person's when the frame that issued it was. |

Two settings readings, `Device` and the overview when no `again()` follows, are not store states
and carry no frontier. If a settings act changes them and no ask follows, the reading arrives as a
reading. Its picture waits behind the gate until the window would not move or the person looks, which is
the gate's ordinary job. Today it is taken at once because settings owes everything after any act,
which is the coarse list the plan removes. The application PR checks each settings act. Where the
answer frame does not re-ask a source the act changed, it adds the `again()` (one effect, not a
cause). This is the one place where the application changes a page's behaviour rather than
deleting code. It is listed under the application stage.

Nothing in the table needs a page to name a cause. Every row is covered by (a), by (c), or by
(c) followed by (a).

## Why Read, Drawn and Added exist, and why they can go

`Hearing::Asked` already marks the answer to an ask the person's frame made (`host.rs`, `name`). But
`Runtime::hear` says `Whose::Person` only when `settles` returned a cause it owed. `Host::heard`
adds a frame's asks to `theirs` only when `whose == Person`. So:

1. An `Asked` answer with no cause is `Whose::Outside`. It goes through at once, since answers are
   never held, but the asks its frame makes are not added to `theirs`.
2. In the todos page, a person's fold makes `reread()` issue `Ask::Reading{at}`. That answer's frame
   issues `Ask::Tree{n}`. Without a cause, the `Ask::Reading` answer is `Outside`, so `Ask::Tree`
   is not theirs, and the tree arrives as a reading and is held. The page wrote `Read(at)` and
   `Drawn(n)` only to keep the chain marked as the person's.
3. `Added` is the same for the Add's own answer, so that the asks it makes are theirs.

The fix is one rule in the runtime: **an `Asked` hearing is `Whose::Person`**. With it, the host's
existing `theirs.extend(asked)` carries the mark down the chain, and `Read`, `Drawn`, `Added` and
settings' `Answer` have nothing left to do. The variants go.

A reading that is not the person's asks its effects when it is heard, in a frame of its own, so its
asks are never added to `theirs`, also when the page shows what it did later.

`Again{path}` becomes an ask for this purpose. The host gives the re-read a handle like any `Get`,
and its first answer arrives `Arrival::Once` or as a reading in the ordinary way. If the frame that
issued it was the person's, the handle is in `theirs`. This replaces settings' `Again => [Overview]`.

## Which readings can carry the frontier cheaply

The frontier is what (c) reads. It is `read: BTreeMap<String, Vec<String>>`, the heads of every
chain the reader read, as `FoldPayload` already has it.

| Reading | Carries it today? | Cost to add | Notes |
|---|---|---|---|
| fold (`FoldPayload`) | **yes**, `read` | none | The tab's local fold (web `pages/local.ts`) is read from `store.state()`, whose heads `store.heads()` gives. |
| prices (`PricesPayload { at, prices }`) | no | cheap | The box prices the fold it just made. It copies that fold's `read` into the payload. |
| waits (`WaitingPayload { count, unplaced }`) | no | cheap | It is read from the inbox and lines stores. `app/store/src/store/version.rs` already says "What a reading reads: stores at their heads", so the heads are at hand where the reading is made. |
| proposals (`DrawnPayload { title, proposals }`) | no | cheap | The same: the proposals are read from the lines store at its heads. |
| settings overview, device | no, and **cannot** | not applicable | These are not store states (device keys, the box's overview). They take (a) instead, as above. |

None of the four store readings is expensive to carry. The cost is one map per payload, whose size
is the number of chains read, and it is already computed. The settings readings cannot carry a
frontier, and they do not need one.

The inclusion test is cheap too. The tab seals the person's write, so it knows the write's object
name when the step is taken. Whether a frontier includes that object is an ancestry test in the
replica the tab already holds (Prodrome stores are event DAGs with heads). A pending write whose
object has not yet reached the frontier's chain is "not included". There is no network round trip.

## Where the pieces live

- **Prosopon `viewtree`**: `Hearing::Reading` and `Hearing::Asked` carry `Covered`, the sets of
  pending writes the message includes and ends, each an `ObjectKey`. The runtime keeps the writes
  it was told of, at most 64, which is what `writes.ts` keeps, and for each the sources that have
  ended it.
- **Prosopon `viewtree`** also holds `At`, the frontier (`read`), the box's waiting set and the
  objects it refused, and `Frontier`, which an input implements to answer a `ReadAt`: `Unread` (the
  source has read nothing yet), `Unsaid`, `State` with who made what changed, `Own` or `News`.
  **`prosopon`**'s `Input::Held`, `Input::Heard` and `Reply::Held` carry `at: Option<At>`. The host fills `includes` and `ends`
  from it before it calls `hear`. A reading with no state includes nothing, which is the safe side.
  A state that refuses a pending write is the person's like one that includes it, and each source
  ends a write for itself.
- **Prosopon `prosopon-store`** gains the one general function, written once over a Prodrome
  replica: `covers`, from an `At` and the pending writes to the two sets. The application's core
  installs it with `Host::cover_with`. No page calls it.
- **The application** names each object it seals with `writes.wrote`
  (`web/src/prosopon/writes.ts`), which tells every open page. It fills `read` in prices, waits and
  proposals, and deletes its lists.

`Program` loses `Cause`, `owes` and `settles`. Nothing replaces them on `Program`.

## Laws, as property tests

Each law is stated over the runtime alone, with a test program. The application only has to give
correct frontiers.

1. **Theirs exactly if it speaks of their write.** For any writes and readings, in any order of
   arrival, a reading is the person's when its state includes or refuses a write pending for its
   source, it answers an ask in `theirs`, or its host says that the person alone made what it shows,
   and not otherwise.
2. **A page with no cause code cannot hold the person's answer.** The first reading whose state
   includes the write, or the answer to an ask the step's frame made, goes through in the same
   frame.
3. **A name and a reading of it commute.** Hearing the reading and then the write's name gives the
   same view as the name and then the reading.
4. **An end ends, for one source.** A write stops pending for a source exactly when a message of
   that source names it in `ends`.
5. **`still` is identity through the window.** For any shown and newest views and window,
   `still` returns `Taken` iff the projections are equal under `alike`. This tests the
   existing function against its specification, so the plan does not change it.
6. **Optimistic pages pass unmarked.** For a test page whose update satisfies the homomorphism,
   a reading that includes the person's write and nothing else is taken with `Taken`, whatever
   `includes` says. This shows (b) and (c) agree where both apply.

### Inclusion is monotone, and a write always ends

A state that includes the person's write keeps including it in every later state, because a fold
only adds. So while a write is pending, another device's fold that includes it passes as the
person's. It is the person's: that state does include their write. A reading that arrives before
the write is named waits, and the name lets it in.

A write ends for a source by one of three things: the box refuses it (the object is held as
refused), it lands in a state the host reads and nothing it waits on is open, or the round is
closed. No timeout ends a write. `prosopon-store/tests/covers.rs` checks the first two over two
real replicas.

## One older model in place of `held`

`held: Vec<P::Msg>` kept the messages that would move the window and stepped none of them. So their
effects did not go, and every later message waited too, whatever it was about. A first version of this
plan sorted that queue into readings and changes. The queue itself was the fault: what waits is not a
message but the picture.

```
model:    P::Model                                // every message, folded
readings: Readings                                // how many readings it has taken that an older one may lack
picture:  Now | Behind { model, readings, rows }  // which model the lists of the page are a view of
```

What this does:

- **Bounds** what waits by one model.
- **Asks every effect at once**, so a program answers while somebody reads.
- **Makes the count a function** of the two views and the window: `rows` of `still`.
- **Requires nothing** of a program's readings. `Program::holds` still names the source of a reading,
  because a pending write ends for each source by itself.

`tests/behind.rs` states the laws: the model, the effects and the listeners of a run are those of the
same run with nobody looking; the page is the view of one model at every step; and what the person lets
in is the view of the model now.

## Stages

### Prosopon PR (about 100 steps)

1. Add property tests for the laws over today's code, the ones that can run now, to fix the
   baseline. Law 5 passes today. Law 3 is written to fail, documenting the bug class.
2. `Asked` is `Person`: change `hear`, keep `theirs.extend`, and add law 2's ask half. Treat
   `Again` as an ask with a handle.
3. Add `Turn`: number own frames, carry it with their effects to the host, and keep `pending`.
4. Add `At` on `Input::Held` and `includes`/`ends` on `Hearing`. The host fills them. With
   `at: None` nothing changes.
5. Add `prosopon-store::covers` over a Prodrome replica, with law 3 against two real replicas.
6. Convert the example (`prosopon-example`: `Cause = ActId`, `Frame.settles`) to turns. Delete
   its `owes` and `settles`. The acts the example's `Frame.settles` names become that frame's
   `ends`, filled by the example host from turn to `ActId`.
7. Delete `Program::Cause`, `owes`, `settles` and `owed`. Laws 1 to 4 now pass.
8. One older model in place of `held` (the section above), with its test program. This is last and
   separable.
9. Update DESIGN.md's paragraph on the gate.

### Application PR (about 100 steps), taking the new pin

1. Bump the Prosopon pin. The build breaks on every `type Cause`, `owes` and `settles`. That
   breakage is the list of what to delete.
2. Pass the turn from the Post effect to the sealing core, and record turn to object.
3. Deliver readings with `at`: the fold has it, so add `read` to prices, waiting and proposals on
   the box and the wire. Call `covers` where readings are delivered.
4. Delete `runtime::Due`, `runtime::owes`, `held::Reads`, `held::settles`, `fold_settles`,
   `refusal_owed`, settings' `Owed`, and each page's `owes`/`settles`, in that order, one commit
   per page.
5. Settings: for each act whose answer frame does not re-ask a source it changed, add the
   `again()`.
6. Run the application's own gate tests. The other-device fold case becomes a test there too.

## What the person sees, before and after

- Their own tap: drawn at once (unchanged).
- Their act's result from the box (landing, price, standing, return, answer): drawn at once
  (unchanged), now because the reading includes their write.
- A refusal of their act: drawn at once (unchanged).
- Another device's change while they read: the page **waits** until the window would not move or they look.
  Today it is drawn at once whenever this tab has any fold owed, which is the bug.
- A settings source no ask re-reads after their act: drawn when the window would not move. Today it
  is drawn at once.

## Proposed rows

Each row gives the moves, the likelihood that it holds as written, and the proof that would
show it.

| Row | Moves | Likelihood | Proof |
|---|---|---|---|
| 1. `Asked` is `Person` | change one match in `Runtime::hear`; `Again` gets a handle | high | law 2 (ask half); the todos chain reread then Tree passes in a runtime test with no cause |
| 2. Turn on own frames | counter in `Runtime`; `Sent` carries it; host forwards with effects | high | a runtime test where each own frame's turn increases and readings' frames carry none |
| 3. `At` on `Input::Held`, `includes`/`ends` on `Hearing` | new field and two sets; host fills them | high | law 1 with random frontiers |
| 4. `covers` in `prosopon-store` | one function over a Prodrome replica: ancestry and waiting | medium-high (depends on the waiting set naming objects; the stream and unsents already list waiting work) | law 3 against two real replicas |
| 5. Delete `Cause`/`owes`/`settles` | remove from `Program`, the runtime and the example | high once rows 1 to 4 land | the workspace builds, laws 1 to 4 pass |
| 6. One older model | `Picture::{Now, Behind}` in place of the queue | small | law 5 unchanged; the laws of `tests/behind.rs`; the #52/#53 timings do not regress |
| 7. App: `read` on prices, waits, proposals | wire fields; the box copies the heads it read | high | the application's wire tests; law 3 in the app |
| 8. App: delete `Due` and the page lists | delete per page | high after row 7 | the application builds with no `Cause`; its gate tests pass |
| 9. App: settings `again()` where missing | one effect per affected act | medium (needs a per-act check) | a settings test where each act's changed source is re-read by its answer frame |
