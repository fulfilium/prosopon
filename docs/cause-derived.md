# Readings that answer the person's act, known by construction

Status: plan, no code. The plan covers one Prosopon PR and then one application PR that takes
its pin. It was written against Prosopon `master` at #53 and the application's #475 at
`e7f93365`.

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
  person's, and the asks its frame makes are the person's too, transitively. `Again` counts as such
  an ask.
- (c) **a turn and a frontier**: the runtime numbers each step of the person's (`Turn`). A write
  that step makes is known by the object it seals. A reading carries the frontier of the store
  state it was read at. A reading is the person's when its state includes a write of a pending
  turn. A turn stops pending when the state includes the box's last word on its write.

(b), the optimistic page, is not needed for correctness. It stays a choice a page may make. The
algebra section shows why an optimistic page then passes the gate without any of this, and why it
still cannot stand alone.

With (a) and (c), `Program::Cause`, `owes`, `settles` and the runtime's `owed` go away. So do the
application's `Due`, `Owed`, `held::settles`, `fold_settles`, `refusal_owed`,
`waiting::stages_in_cards` as a cause source, and every page's `owes` and `settles` impls. The
Still gate stays as it is: `still()` and one held queue, which becomes one held state.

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

`still(shown, newest, window)` returns `Taken` exactly when, through the window's run of keyed
rows, the newest view equals the shown one, where equality is "same keys in the same order, each
`drawn_alike` by the painter". Write `π_w` for that projection. Then

```
still(shown, newest, w) = Taken   iff   π_w(view(newest)) = π_w(view(shown))
```

So `still` is exactly "the held readings act as the identity seen through the window". Nothing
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

In each of these places the reading moves the window, and only a turn can say it is the person's.
Also, (b) cannot tell two devices apart. Another device's fold that happens to leave the window
alone is taken too. That is harmless to see, but by the law below it is not the person's. So (b)
is a property a page may have, which makes its own readings cheap. (c) is what makes "the
person's" a fact.

## Every hand-written `owes` in #475, and what covers it

The key is (a) for the asks of an answer, (b) for an optimistic page, and (c) for the turn and
frontier. "End" means the box has read the write and is not waiting on it.

| Page | Act (effect) | Cause it owes today | Settled today by | Covered by | Why |
|---|---|---|---|---|---|
| todo, todos (`runtime::owes`) | any `AppEffect::Act` | `Landing` | any fold (`fold_settles`, unconditionally) | (c) | The box's fold carries `read`, the heads of every chain it read. The act's object is under those heads. Another device's fold does not include it, which fixes the bug. |
| todo, todos | any `AppEffect::Act` | `Refusal` | `Unsents.refused` non-empty (`refusal_owed`) | (c) | A refusal record names the refused object, so it names the turn. Today any refusal, even of another act, settles it. |
| todo, todos | any `AppEffect::Act` | `Priced` | a `Prices` reading | (c), after the wire change | Prices are computed at the fold's heads. `PricesPayload` gains `read` (see the frontier section). |
| todo, todos | `Act::Lifecycle`, `Act::Revise` | `Return(todo)` | a fold with that todo `Open` | (c) | The return is in the box's fold that includes the write. Including the write is enough. No per-todo key is needed. |
| todos | `Core{ask: Ask::Reading{at}}` | `Read(at)` | the `Ask::Reading` answer | (a) | It is the answer to an ask made by the frame of a person's reading. |
| todos | `Ask::Tree{n}` | `Drawn(n)` | the `Ask::Tree` answer | (a) | The same, one step further: the reading answer's frame asks for the tree. |
| todos | `Act::Add` (its `ask: Ask::Added`) | `Added` | the `Ask::Added` answer | (a) | It is the answer to the person's own Post. |
| secretary | any `AppEffect::Act` | `Landing`, `Refusal` | a `Hold::Stream` reading; `Refusal` if `stream.refused` non-empty | (c) | Same as the todo rows. The stream reading carries the lines store's heads. |
| secretary | `Core::Line` (a question) | `Answer` | a stream with nothing waiting and an answered last round | (c), with the end | The turn stays pending until the end: the box has read the line and does not list it as waiting. That is the same "nothing waiting" test, keyed by the line's object instead of "the last round". |
| mail | `CancelWatch` | `Read("watches")` | a `Hold::Watches` reading, or a `Done`/`Found` ask standing | (c), then (a) | The `Hold::Asks` reading that includes the cancel is the person's by (c). Its frame issues `Effect::Again{Watches}` (mail.rs ~389), whose reading is then the person's by (a). |
| mail | any act on an ask | `Landing`, `Refusal` | ask standings `Waiting`, `Done`, `Found`, `Declined`, `Conflict` | (c) | The standings live in the asks store. The reading carries its heads. A refusal or conflict names the object. |
| inbox | `Undoable` (`LetGo`) | `Undo` | `Answered LetGo` | (a) | It is the answer to the person's own ask. |
| inbox | any owing act | `Standing` | a `Card(_)` reading | (c) | The card is read from the store and carries its heads. |
| inbox | any owing act | `Verdict`, `Posting`, `Taken`, `Refusal`, `Landing` | `Rows(Cards)` via `waiting::stages_in_cards` | (c) | Each of these is a stage of the same write in the box's lines. Including the write makes the reading the person's. The end (not waiting) closes the turn. The page no longer maps stages to causes. |
| inbox | any owing act | `Waits` | `Rows(Waiting)` | (c), after the wire change | `WaitingPayload` gains `read`. |
| inbox | any owing act | `Proposed` | `Rows(Proposals)` | (c), after the wire change | The proposals reading (`DrawnPayload`) gains `read`. |
| settings | `Post`, `Core`, `NewKey`, `Act`, `Put`, `Endorse` | `Overview`, `Device`, `Rows`, `Card`, `Answer` | any `Held` of those, and any `Answered` | (a) for `Answer`, `Overview`, `Device`; (c) for `Rows`, `Card` | The answer is the person's by (a). Its frame issues `again()` (settings.rs ~561) for the overview, which is then theirs by (a). `Rows` and `Card` are store readings, as in the inbox. |
| settings | `Again` | `Overview` | a `Held Overview` | (a) | `Again` is an ask. Its reading is the person's when the frame that issued it was. |

Two settings readings, `Device` and the overview when no `again()` follows, are not store states
and carry no frontier. If a settings act changes them and no ask follows, the reading arrives as a
reading. It waits behind the gate until the window would not move or the person looks, which is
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

One case must stay as it is. The asks of the frame that releases held readings (`after`) are not
added to `theirs`. They react to readings that are not the person's. That is already true and the
plan keeps it.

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
replica the tab already holds (Prodrome stores are event DAGs with heads). A pending turn whose
object has not yet reached the frontier's chain is "not included". There is no network round trip.

## Where the pieces live

- **Prosopon `viewtree`** gains `Turn`, a step number from one counter per runtime. It is
  given to every frame `own` produces, with its effects. `Hearing::Reading` and `Hearing::Asked`
  gain the set of pending turns the message includes and the set it ends. The runtime holds
  `pending: BTreeSet<Turn>` in place of `owed: BTreeSet<Cause>`.
- **Prosopon `viewtree`** also holds `At`, the frontier (`read`), the box's waiting set and the
  objects it refused, and `Frontier`, which an input implements to say its `At`. **`prosopon`**'s
  `Input::Held` and `Input::Heard` carry `at: Option<At>`. The host fills `includes` and
  `ends` from it before it calls `hear`. A reading with `at: None` includes nothing, which is the
  safe side.
- **Prosopon `prosopon-store`** gains the one general function, written once over a Prodrome
  replica:
  `covers(replica, at, pending: &BTreeMap<Turn, Object>) -> (includes, ends)`. The application's
  core installs it with `Host::cover_with`. No page calls it.
- **The application** passes the turn through its Post path, so each sealed act records its
  turn. It fills `read` in prices, waits and proposals, and deletes its lists.

`Program` loses `Cause`, `owes` and `settles`. Nothing replaces them on `Program`.

## Laws, as property tests to write later

Each law is stated over the runtime alone, with a test program. The application only has to give
correct frontiers.

1. **Not theirs unless it includes theirs.** For any sequence of own steps and readings, a
   reading whose `includes` is disjoint from `pending` is heard as `Whose::Outside`. If it moves
   the window, it is held. Generator: random steps, readings with random frontiers. Property:
   `whose == Person => includes ∩ pending ≠ ∅ || hearing is Asked of a handle in theirs`.
2. **A page with no `owes` code cannot hold the person's answer.** Write the test program with no
   cause code at all (there is none to write). For any own step that seals a write, the first
   reading whose frontier includes that write, or the answer to an ask the step's frame made,
   goes through in the same frame (`held` unchanged). Property: after `hear`, no held message
   includes a pending turn.
3. **Two devices' folds are told apart.** Two replicas, A and B, each make a step. Deliver to A a
   fold whose frontier includes only B's write. Property: A hears it as `Outside` and A's turn is
   still pending. Then deliver the join of both frontiers. Property: A hears it as `Person` and A's
   turn ends exactly when `ends` says it does.
4. **An end ends.** A turn leaves `pending` exactly when a heard message's `ends` names it, and
   never otherwise. So no turn is still pending once a message naming it in `ends` was heard.
5. **`still` is identity through the window.** For any shown and newest views and window,
   `still` returns `Taken` iff the projections are equal under `drawn_alike`. This tests the
   existing function against its specification, so the plan does not change it.
6. **Optimistic pages pass unmarked.** For a test page whose update satisfies the homomorphism,
   a reading that includes the person's write and nothing else is taken with `Taken`, whatever
   `includes` says. This shows (b) and (c) agree where both apply.

### Inclusion is monotone, and a turn always ends

A state that includes the person's write keeps including it in every later state, because a fold
only adds. So while a turn is pending, another device's fold that includes the person's write
passes as the person's. It is the person's: that state does include their write. A reading that
arrives before the host has said what the turn wrote is heard as outside, and the next fold passes,
since it includes the write too.

A turn always ends, by one of three things: the box refuses the write (the object is held as
refused), the write lands in a state the host reads and nothing it waits on is open, or the round
is closed. No timeout ends a turn. `prosopon-store/tests/covers.rs` checks the first two over two
real replicas.

## One held state in place of `held` and `ahead`

Today `held: Vec<P::Msg>` grows by one per reading. `ahead()` clones the model and replays every
held message to build one view. #52 skips this while nothing is held. #53 builds one view per
reading and keeps the gate's view as the one drawn.

A held reading is a whole state of one source at a frontier. Two readings of one source are
ordered by their frontiers, since the box serves a source monotonically, and the later one
subsumes the earlier. So the held readings form a join, the product over sources of "the latest
reading", and they can be kept as one state:

```
held: BTreeMap<Source, P::Msg>     // the latest reading per source; a later frontier replaces
ahead: Option<Ahead<P>>            // shown with `held` applied, kept up to date as readings arrive
```

`Source` is the slot the host already resolves for each handle (`asks.resolve`). What this
deletes and keeps:

- **Deletes** the unbounded `Vec` and the replay of every held message on every arrival. A new
  reading applies once to the kept `ahead`. Replay from `shown` is needed only after an own step,
  because the person acts on what they see and not on what is held. It runs over at most one
  message per source.
- **Subsumes #52.** "No view while nothing is held" is `ahead == None` by type, not a branch.
- **Keeps #53's point** as the invariant: there is one view per reading, and the gate's view is the
  one drawn when it is taken.
- **Requires**: a page's update of a held reading replaces its source's slot. That is true of every
  `Input::Held` handler in #475 except the mail `Hold::Asks` handler, which also issues `Again`.
  Its effect is collected with `ahead` as today, so it is not lost. A page whose handler
  accumulates across readings of one source would see only the latest. The Prosopon PR states the
  requirement on `Input::Held` and adds a test program that would catch an accumulating handler.

**What the application's pages show (checked against every `Input::Held` and `Input::Heard`
handler).** Every `Input::Held` handler replaces its source's slot, or diffs the new reading against
the one before it, which the later reading alone still answers. The sentence "a held reading is a
whole state of one source" fails for a different case: a stream. The host holds every message that
comes through a handle after the first, and a stream's later frames come through its handle. The
conversation page's `Input::Heard` handler steps a `Landing` machine once per frame: `Frame::Delta`
appends its text to the tail, `Frame::Working` counts, and `Frame::Turn` asks for a `Sync`. A frame
is a change, not a state, so keeping only the latest frame of the stream would drop deltas and
`Sync` effects. The slot of a stream is therefore not a source in the sense above, and the map
cannot hold its frames. The fallback below applies to it.

If the requirement proves false for some page, the fallback keeps `Vec` and the cached `ahead`,
which is #53 as it is. The pending-turn work does not depend on this change. It is staged last for
that reason.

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
8. Held as one state (the section above), with its test program. This is last and separable.
   Blocked: see the note on streams in that section; it needs a decision on streamed frames.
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
- Another device's change while they read: **held** until the window would not move or they look.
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
| 6. Held as one state | `BTreeMap<Source, Msg>` and a kept `Ahead` | medium (rests on slot-replacing handlers) | law 5 unchanged; a test program with an accumulating handler fails loudly; the #52/#53 timings do not regress |
| 7. App: `read` on prices, waits, proposals | wire fields; the box copies the heads it read | high | the application's wire tests; law 3 in the app |
| 8. App: delete `Due` and the page lists | delete per page | high after row 7 | the application builds with no `Cause`; its gate tests pass |
| 9. App: settings `again()` where missing | one effect per affected act | medium (needs a per-act check) | a settings test where each act's changed source is re-read by its answer frame |
