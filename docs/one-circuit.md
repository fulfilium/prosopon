# One state, composed updates, and where a part lives

The names `Gap`, `Unsettled` and "settled" of this plan are readings of `viewtree::state::Standing` now, which says for
each holder of the store what it said of a write. `docs/shelf-holders.md` has the meaning.

Status: plan, no code. Written against Prosopon `master` at #54 (`329da22`) and the Prodrome at the
revision the workspace pins (`95a1525`). It judges one conception and says where it breaks. If the
verdict holds, it is followed by one experiment (stage 2) and, only if that experiment wins, a
migration (stage 3).

## The conception, and the verdict in one paragraph

The conception: a page has **one state**. Updates to it are **composed from smaller parts**. Whether
a part is **kept here or shared across machines** is a choice of where that part lives, not a
second model.

Verdict: **partly right.** The meaning is one: a page is a function of one state, and every part,
local or shared, is read and updated by the same laws. The distribution layer (the Prodrome) already
satisfies those laws: a replica is a lower bound of knowledge, sync is the join, an overlay is a
local layer over a base, and a refusal is a fact the replica keeps. What this deletes is real: every
hand-written "sending", "on its way", "kept here", "refused" and "unsent" state in pages becomes one
reading of the replica, and `Effect::Post` stops being how a page writes.

It breaks in three places, and they are why the verdict is "partly":

1. **Where a part lives is not an evaluation choice.** In the Prodrome, the store an item is born
   in is part of its identity. An item cannot move to another store later. Placement also decides
   who can read the part and whose signature it carries. So placement is a declaration made once,
   at the part's first event, with consequences for meaning (identity, audience, attestation). It
   is not a knob the runtime may turn for speed.
2. **Some facts are not joins.** Five: refusal, "nothing waiting", end of turn, redaction and a
   send to the world. (Deletion by tombstone is monotone and is not among them. Redaction, erasing
   an event others already hold, is.) Each needs the store of record: a decision it records, or a
   threshold (a frontier) it writes. No placement removes them. Four become *events that replica
   writes*, after which everything downstream is monotone again. Redaction becomes a migration to a
   successor store.
3. **Position is not monotone.** A view can be monotone in content and still move rows on the
   screen. The Still gate exists for position, not for knowledge, and stays.

The smallest experiment that shows it: rewrite the Prosopon example's task list (in this repository)
and then one small application page that writes (adding a todo) with no `Effect::Post`, no `Sending`
state and no refusal handling, against a `Known` reading of one shared part. Then property-test the
homomorphism, the lens laws, order-free convergence of the monotone view, and stillness. In the
example alone it deletes `owes`, `settles`, `type Cause`, `State::Sending`, the hand-written act
counter and `acted`: about 70 of its 599 source lines. (cause-derived alone would remove `owes`,
`settles` and `type Cause`; the rest is new here.)

## Consistency with `docs/cause-derived.md`

`cause-derived.md` (merged in #54) decides which readings answer the person's act from what the
runtime already sees. Its pieces, and what this plan does with each:

| cause-derived keeps | What it is here | What this plan simplifies further |
|---|---|---|
| (a) an `Asked` hearing is the person's, transitively, but for a timer's ask; `Again` is an ask | a read the person's frame caused is the person's | unchanged. With writes going to a part instead of `Post`, fewer frames ask at all. |
| (c) the written object and the frontier `At`; the runtime's pending writes | pending = own writes not under the store of record's frontier | the write is already the **object** it sealed. `pending` becomes a set difference the replica computes (`own \ ↓frontier`), so the runtime keeps no counter. |
| `covers(replica, at, pending) -> (includes, ends)` in `prosopon-store` | the one seam between L0 and L1 | becomes `Known<P>`: the same function, returned to the page as part of the state as known here, instead of a pair of sets handed to `hear`. |
| (b) the optimistic page as a homomorphism, a property a page may have | the law every page satisfies by construction: the local replica already holds the tap | stops being a page's choice. The tap is written to the local replica, so `view(fold(s + a))` is drawn from `fold(s + a)` itself. |
| the Still gate, unchanged | the threshold for position | unchanged, and its reason is narrowed: it guards position, not knowledge. |
| the last model the page was allowed to show, `Picture::Behind` | the state shown, without the remote state heard since | becomes literally "the newest remote state per part, not yet joined"; the gate decides when to join. |
| laws 1 to 6 | instances of the one homomorphism law below | law 6 becomes law H here; laws 1 to 4 become properties of `Known`. |

So cause-derived is the special case of this plan where every part's writes still travel as
`Effect::Post`, and the runtime reconstructs from frontiers which readings include them. This plan
removes the reconstruction by making the write and the reading the same object in the same replica.
Nothing in cause-derived is contradicted. Its stages can land first and are not wasted: `covers` is
the function `Known` calls.

## The frame: three levels

### L0, meaning

A page's state is a product of parts:

```
State = P₁ × P₂ × … × Pₙ
```

Each part `Pᵢ` has a focus, a lens `ℓᵢ : State ⇄ Pᵢ` with `get : State -> Pᵢ` and
`put : Pᵢ × State -> State`. The lens laws:

```
get (put p s) = p             (put-get)
put (get s) s = s             (get-put)
put p' (put p s) = put p' s   (put-put)
```

Updates form a monoid `End(Pᵢ)` under composition, acting on `Pᵢ`. They lift through the lens:

```
over ℓ : End(P) -> End(State)       over ℓ u = λs. put (u (get s)) s
over ℓ id = id                       (from get-put)
over ℓ (u ∘ v) = over ℓ u ∘ over ℓ v (from put-get and put-put)
```

So `over ℓ` is a monoid homomorphism. Updates to disjoint parts commute, since a product lens's
components do not overlap. A page's act is one composed update:

```
act : Act -> End(State)
view : State -> View
```

That is the operational reading. The denotational reading is below, under specification versus
implementation, and is what the laws are stated against.

### L1, distribution

A shared part is not a value but knowledge of a value. L1 supplies events, identity (content
names), order (ancestry), signing (actor keys) and merge (union). The obligations L1 puts on an L0
part that is declared shared:

1. **A lattice of knowledge.** The part's state is a join-semilattice `(K, ⊔, ⊥)`. In the Prodrome
   it is a set of sealed events closed under ancestry, and `⊔` is union.
2. **Updates as events.** An update is not an arbitrary `End(P)` but the image of an event: the
   part supplies `Event` and `apply : Event -> End(P)` such that the meaning of a set of events is
   independent of the order of concurrent ones. That is the CRDT obligation, operation-based form:
   concurrent events commute under `apply`, or the part reads them as a multi-value register (the
   Prodrome's choice for registers that are not inflationary).
3. **A reading is a function of the set.** `read : K -> P`, so two replicas that hold the same set
   read the same value (Prodrome law 33).
4. **Inflationary where it must be monotone.** A value that must only grow is the join of all
   writes, not a function of the causal frontier, which a writer could lower by choosing its
   parents (the Prodrome's inflationary-reading design).

A local part has none of these obligations. That asymmetry is the point of L2.

### L2, locality

A local part needs no event. Its update is any `End(P)`, applied in place. It is not named, not
ordered, not signed and not merged. Locality is chosen for three reasons, and only the first is
speed:

- **cost**: a keystroke should not seal, hash or sign;
- **privacy**: what is never sealed cannot be synced or leaked by a replica;
- **trust**: what is never signed cannot be taken as the person's commitment.

There are three places:

| Place | Lives | Survives | Merges | Signed |
|---|---|---|---|---|
| `view` | this view's memory | until the view closes | no | no |
| `device` | this device's own store, unsealed | restarts | no (one writer) | no |
| `shared(store)` | a Prodrome store, every replica of it | everything | yes, by union | yes, by actor |

The Prodrome already has the middle step between the second and third rows: an **overlay** reads
`own ∪ base` and writes to memory until flushed, and `flush = sync(overlay, base)`. A device's
unsent writes are the overlay's own objects. So L2 over L1 already exists below Prosopon. It is not
yet surfaced to pages.

## Testing the levels against two framings

### Specification versus implementation

`update : State -> State` is too operational to be the specification. It names a step, and a step
is what differs between replicas: two replicas apply the same events in different orders. The
specification has to be a function of what is known, not of the order it was learned in.

Two candidates:

- **State as a function of time**, `State = Time -> Value`. This is right for the local parts that
  are continuous (scroll, a field while typing). It is wrong for shared parts, because there is no
  global time. Two replicas disagree on "now" and agree on the set.
- **State as a function of knowledge**, `meaning : K -> P` for a shared part, where `K` is the set
  of events held. This is right for shared parts. Time enters only as an event (a clock reading
  written by someone) or as a threshold (a frontier).

So the meaning of a page is

```
⟦page⟧ : K_shared × L_local -> View
⟦page⟧(k, l) = view(read k, l)
```

where `K_shared` is the product of the shared parts' lattices and `L_local` the product of the local
registers. The operational `update` is then **an implementation**, and its correctness is one
statement:

> **Law H (the homomorphism).** For every replica holding `k`, and every operation `o` (a local act,
> a write, a sync, a flush), `⟦·⟧` commutes with `o`:
> `read (o_K k) = o_P (read k)`.

Instances: for a write `e`, `read (k ∪ {e}) = apply e (read k)` when `e` is causally after `k`
(the optimistic law of cause-derived, now true by construction); for a sync, `read (k ⊔ k') =`
the merge of the two reads; for a local act, the identity on `K`.

A part's code is then **written once, against L0**, and interpreted twice: once over a local
register (where `apply` runs in place) and once over a lattice of events (where `apply` is replayed
over the set by the replica). Law H is what makes those two interpretations agree.

### The algebra

**(i) Knowledge is a join-semilattice, and sync is join.** Each machine holds a lower bound of the
state: its set `k` is below the union of every machine's set. Sync is `⊔`. It is idempotent,
commutative and associative, so the order and the repetition of syncs do not matter (Prodrome law
35, `sync_is_the_join`).

**(ii) Updates form a monoid acting on the state, and lift through lenses.** Shown above under L0.
For shared parts the monoid is the free monoid on events, quotiented by the commutation of
concurrent events; the action is `apply`.

**(iii) Monotone views converge and compute incrementally.** Two separate properties are often run
together here, and the plan keeps them apart:

- *Convergence in any arrival order* needs only that a view be a **function of the set** (law 33).
  That holds for every view of a shared part, monotone or not.
- *Monotonicity* (`k ⊑ k' ⇒ v(k) ⊑ v(k')` in some order on views) adds two things: what is shown
  under partial knowledge is never retracted, and the view can be computed **incrementally** from the
  new events alone (semi-naive evaluation: `v(k ∪ Δ) = v(k) ⊔ v'(k, Δ)`).

Which present views are monotone in knowledge:

| View | Monotone? | Why |
|---|---|---|
| the set of rows of a list (tasks, todos, a feed of lines) | yes, as a set | adding events only adds rows, under union |
| a count of things that only accrue (lines, acts) | yes | it is the size of a growing set |
| a thread of messages, ordered by ancestry | yes, as a set; not as a screen | content grows; positions move (see position below) |
| a register that only rises (a version, "seen up to") | yes, if inflationary | the join of all writes |
| a task's standing, `Open -> Done -> Open` | **no** | an undo or a return lowers it; it is a multi-value register until decided |
| "settled today" | **no** | the day boundary removes entries; it is a threshold on time |
| a list sorted by a key the box assigns | as a set yes, as a list no | a new key re-sorts existing rows |
| "refused: …" on a row | **no** (see iv) | it is a belief of this replica, not part of the set |

**(iv) The non-monotone facts, each needing a frontier or a threshold.**

| Fact | Why it is not a join | What makes it monotone again |
|---|---|---|
| **refused** | the event is in the set; the replica does not believe it | the store of record writes a decision event; the replica's readings leave out the refused object and everything resting on it (Prodrome law 201). The refusal is then a monotone fact *about* the object, and kept per replica. |
| **redacted** | erasing an event other replicas already hold removes it from a growing set. (Deletion by tombstone is not in this table: the tombstone is an event, and filtering by it is monotone.) | nothing within the store: the store of record compacts into a successor store, a migration (see trust below) |
| **nothing waiting** | the absence of a thing, true at one frontier and false at a larger one | a threshold: "at frontier `f`, the store of record lists none of my objects as waiting". It is stable only because the store of record writes it at `f`. |
| **end of turn** | the same absence, for one object | cause-derived's `ends`: the box's last word on the object is under the frontier. |
| **a send to the world** | performing is not idempotent, and the world joins with nothing | the store of record writes its decision to perform under its lock, before performing (answer 3) |
| **pending, held, refused** | facts *as known here* | they are not part of the state at all. They are the **gap** between this replica's set and the store of record's frontier, as this replica knows it. |

That last row is the important one. "Pending", "held" and "refused" are not values of the page's
state. They are functions of a pair, (what I hold, what I know the store of record holds), and so
they differ between replicas by design. The plan gives them one home, `Known<P>`, below.

**Position.** A list that only gains rows still moves the rows on the screen when a new one lands
above the window. No order on knowledge makes screen position monotone. The Still gate,
`still(shown, newest, w) = Taken iff π_w(view newest) = π_w(view shown)`, is exactly the threshold
for this: it takes a remote join only when the window's run of rows would not move. So the gate is
not a symptom of the old model. It is the one non-monotone fact the view itself owns.

## Answers

### 1. Is a Prosopon program exactly a Prodrome schema plus a place it lives?

Almost, and the "almost" is exact. A Prodrome schema gives a shared part's events, its lattice and
its reading. A Prosopon program adds three things a schema does not have:

- **local parts** with no events (open sheet, scroll, focus, a field while typing);
- **a view** from the product of parts to nodes, and the Still gate over it;
- **effects on the world that are not writes** (navigate, copy, focus, announce).

What breaks if you insist on "exactly":

- a page that reads **two stores** has two schemas and two frontiers; its parts are a product, not
  one schema. That is fine for L0 (a product of parts is what L0 is) but it means "the program's
  place" is per part, never per program;
- a part cannot **change place** after its first event, because the store is part of its identity
  (items cannot move between stores; see the sharing guide's laws 23 and 29). Moving a draft from
  `device` to `shared` is a write of a *new* item in the shared store, from the draft's value. It is
  not a re-placement of the old item;
- readings the box **computes from secret inputs** (a price from a rate table the page cannot read)
  are not readings of a schema the page holds. They are events the box writes (see 3).

So: a program is a product of parts, each part a schema (shared) or a register (local), with one
place each, plus a view and world effects.

### 2. What falls out if it holds

| It falls out | As | Deletes (present mechanism) | Does not delete |
|---|---|---|---|
| pending | `own \ ↓frontier`: my objects not under the store of record's frontier | `Program::Cause`, `owes`, `settles`, `Runtime.owed` (cause-derived already removes these); cause-derived's list of pending writes; the example's `State::Sending` and act counter `acts`; the application's per-page "asks in flight" lists and timers that say a write is late | the store of record's frontier on each reading (`At`); the inclusion test (`covers`) |
| optimistic drawing | the local replica already holds the tap, so `view(read(k ∪ {e}))` is drawn from the replica | each page's "mark it sent at once" branch (the example's `act` setting `Sending`); the pattern of drawing a guess and then reconciling it with the answer | nothing: law H makes it true by construction |
| "the person's own" | the authoring replica: the actor that sealed the object is this device's key | cause-derived's `Whose::Person` decision for store readings; the application's "own" annotations on rows | `Whose` for asks (cause-derived (a)), since a plain `Get` has no author |
| the Still gate | when to take the join of a remote state into what is shown | nothing. It is the threshold for position. | `still()`, `Window`, `alike`; the runtime's `Picture`, now "the newest remote state per part" |
| device journal, unsent list, drafts, held questions | the same store kept on the device: sealed but unsynced objects are the overlay's own; drafts are a `device` register; a held question is a sealed object the store of record has not decided | the application's separate outbox, unsent list, "kept until the connection is back" marks and their timers; the page-level unsent and refused folds | the overlay itself (Prodrome), and the store of record's decision (below) |
| refused | a decision event the store of record writes, kept by this replica as a belief | each page's `Answered::Refused` handler that writes words into a row (the example's `acted`); hand-written refusal rows | the decision itself; the words come from the store of record |
| `Effect::Post` for a write | a write to a shared part | `Effect::Post` as the way a page writes; the ask type a write carries only to be matched against its answer | `Effect::Get`/`Post` for calls that are not writes to a part (an upload, a one-off query) |

What it does not delete, beyond the table: the Still gate; the store of record's decisions; world
effects; and asks that read rather than write.

### 3. Where "only for speed" is wrong

| Concern | (i) an event that replica writes | (ii) a pure function of state, computed elsewhere | (iii) something else |
|---|---|---|---|
| **who reads** a part | | | **placement at genesis**: one store per audience. A private part is a store others do not hold. It cannot become private later, since its events were already synced. |
| **who writes** a part | each event carries its actor and signature | **policy is the reader's**: whether an event binds or only claims is a function of the set and the reader's trusted keys (sharing guide, laws 11 and 27). Two readers may read the same set differently, by design. | |
| **redaction** | a tombstone, if hiding suffices | | **not a join**. Erasure of an event others hold needs a new store (compaction into a successor) or the cooperation of every holder. It is a migration. |
| **refusal** | **yes**: the store of record writes its decision; replicas keep the refused object and do not believe it | | the belief itself is replica-local, which is why it lives in `Known`, not in the state |
| **price** computed by the box from the fold | | **yes, when the inputs are in the set**: a cache with a content key, the fold's frontier (`read`), as cause-derived adds to the prices payload. Any replica holding the set and the function could compute it. | |
| **price** from inputs the page cannot hold (a rate table, a quote) | **yes**: an observation of the world, written as an event with its frontier | | |
| **a decision that must be taken once** ("is it still standing, so I may perform?") | **yes**, written by the store of record under its lock, appended and synced *before* the effect (the Prodrome's "a decision is the store of record's") | | the lock is not a lattice operation; it is the one place where order is total |

**Effects on the world and their outcomes.** A send is three facts, and each is an event on the side
that knows it:

1. the intent, written by the authoring replica (the person's write to the shared part);
2. the decision to perform, written by the store of record under its lock, before performing, so
   that a crash or a second replica cannot perform twice;
3. the outcome (delivered, bounced, refused by the far end), written by the performer.

The world is not a replica: nothing joins with it, and performing is not idempotent. The lock in
step 2 is what makes it at most once. Steps 1 and 3 are ordinary monotone events.

### 4. Non-monotone local state

The open sheet, scroll offset, focus and a text field while typing live **outside the lattice**,
as registers in the `view` place (or `device`, for a draft that should survive a restart). They are
L0 parts with arbitrary `End(P)` updates.

Why outside, not as last-writer-wins registers inside the lattice: a register inside the lattice is
named, ordered and signed per write. For these parts that would cost a seal per keystroke and would
leak attention (what the person opened, scrolled to, half typed) to every replica of the store.

The cost of a keystroke, then: one in-place update of a `view` register, one view rebuild of the
parts that read it (memoised, below), one diff. No hash, no seal, no signature, no sync. A `device`
draft adds one unsealed write to the device's own store, debounced.

What must never be sealed or signed:

- keystrokes and partial text, until the person commits (send, save, leave the field when the page
  says leaving saves);
- focus, scroll, the open sheet, a hover;
- a draft the person has not sent, including a question composed and not asked;
- the gap itself (pending, refused-as-known-here): it is a reading, not a fact anyone wrote.

The commit is the one point where a local part's value becomes a shared event: `seal(value)`. That
is a write of a new item, as in answer 1, never a promotion of the register.

### 5. The one composition law, and caching as one fold

**The law.** The state is a product of parts, and the view is a homomorphism from updates to views
on the parts it reads:

```
State = Π Pᵢ                   act a = Π (over ℓᵢ uᵢ)         (disjoint parts commute)
view ∘ over ℓᵢ u = δᵢ(u) ∘ view (for the parts the view reads through ℓᵢ)
```

`δᵢ(u)` is the change the view sees. For a monotone part it is a join with new rows; for a register
it is a replacement of one keyed subtree. Law H is this law with `u` ranging over events, syncs and
local acts.

**Caching.** The view is one fold over the tree of parts, memoised by content: the Prodrome's
`memo::fold`, `memoCata alg (Fix f) = memo (name (Fix f)) (alg (fmap (memoCata alg) f))`, where a
cache is a tabulation of a pure function (SPEC §6, law 57: `memo f = f`). A shared part's subtree
is named by its frontier; a local part's subtree by the hash of its value. The fold does not care
where a leaf came from.

So keeping state local **is** an evaluation choice for the meaning function: the same fold, over
leaves that never left the device. It is **not** an evaluation choice for identity, audience or
attestation, which is break 1 in the verdict. The plan keeps both statements, because both are true.

### 6. Four parts

**(a) Present code that works with events though it lives at L0.**

- `Program::Cause`, `owes`, `settles` and `Runtime.owed`: page code naming events to match answers
  (cause-derived removes them).
- `Runtime.held: Vec<Msg>`: a log of events where a state would do (`Runtime` now keeps one older
  model in its place).
- `Effect::Post` used for writes: a write is an event dressed as an effect, and its answer comes
  back as another message the page must fold.
- `Input::Held { behind }`, `Input::Answered`: the page sees the transport, not the state.
- In the example: `Model::act` sets `Sending` and posts; `Model::acted` writes refusal words;
  `Frame.settles` carries act numbers.
- In the application: the per-page in-flight lists, outbox timers, unsent and refused folds, and the
  map from a store's standing to what the person sees. That map is good code. It is in the wrong
  layer: it reads the gap, which belongs to `Known`.

**(b) The one interface between L0 and L1.** One trait, implemented once per kind of part, and one
declaration per part:

```rust
/// A part of a page's state, with its update algebra.
trait Part {
    type Value;                    // what the view reads
    type Event;                    // () for a local register
    fn apply(value: &mut Self::Value, event: &Self::Event);
}

/// Where a part lives. Chosen once per part, at the part's declaration.
enum Place { View, Device, Shared(StoreName) }
```

A shared part's `Event` must satisfy the L1 obligations (law C below). A local part's `Event` may be
any function, and nothing checks it beyond L0's lens laws. The page declares the place beside the
field (the sketch below). That is the only place it appears.

**(c) Where the gap lives.** In the replica, as the difference between this replica's set and its
knowledge of the store of record's frontier, plus the replica's refused set and its last sync
outcome. Pages see it only as part of the state as known here:

```rust
struct KnownPart<P: Part> {
    value: P::Value,                    // read of own ∪ base: already holds my taps
    gap: BTreeMap<ObjectKey, Gap>,      // my unsettled objects; absent means settled or not mine
}
enum Gap {
    Going { since: Instant },           // the store of record has said nothing of it yet
    Refused { words: String },          // the store of record refused it, in these words
}
```

`Gap` is a reading, not a state anyone writes, and it has two kinds and no settled case: a settled
object is simply not a key of the map. Another device's object is never a key either. `since` is
when this replica sealed the object, a local reading used only by the drawing's bound (below). A
local part has no objects, so its `gap` is always empty.

**`Known` of a product.** `Known<S>` for a page's state is `<S as Parts>::Known`, a struct that
`#[derive(Parts)]` generates with the same field names, each field a `KnownPart` of that part. So
`s.draft.value` is the device register's value (its `gap` empty) and `s.tasks.gap` is the shared
part's map. A single part is a product of one, so `Known<P> = KnownPart<P>` for it.

The framework draws the gap; a page reads it only if it wants to place it somewhere other than the
default (below).

**(d) Is the Prodrome L1's implementation and Prosopon L0's, with one seam?** Yes. The Prodrome
implements events, identity, order, signing, merge, the overlay, the refused set and the store of
record's decision. Prosopon implements state, acts, view, the Still gate and the view's memo. The
seam is `prosopon-store`, which already reads Prodrome stores in a page. It gains the write side and
computes `Known` (cause-derived's `covers` is its gap half). Nothing else in Prosopon names the
Prodrome, and nothing in the Prodrome names a view.

## The ideal page

A neutral example: a list of tasks someone named Ada shares with a team, a filter box, and a
draft line.

```rust
#[derive(Parts)]
struct State {
    #[place(shared = "tasks")]  tasks: Tasks,          // a Prodrome store; merges by union
    #[place(device)]            draft: String,          // survives a restart; never sealed until added
    #[place(view)]              filter: String,         // this view only
    #[place(view)]              open: Option<TaskId>,   // the open sheet
}

enum Act { Type(String), Add, Toggle(TaskId), Filter(String), Open(Option<TaskId>) }

impl Page for Tasks {
    type State = State;
    type Act = Act;
    type Effect = World;   // navigate, copy, focus, announce: no writes
    type Flags = ();

    fn act(s: &Known<State>, a: Act) -> Update<State> {
        match a {
            Act::Type(t)   => State::draft.set(t),
            Act::Add       => State::tasks.write(Event::Add(s.draft.value.clone()))
                                  .then(State::draft.set(String::new())),
            Act::Toggle(i) => State::tasks.write(Event::Toggle(i)),
            Act::Filter(f) => State::filter.set(f),
            Act::Open(o)   => State::open.set(o),
        }
    }

    fn view(s: &Known<State>) -> Node<Act> { /* rows keyed by task id; no gap handling */ }
}
```

There is no `Effect` for a write, and no unsent, hold, again, owes, settles, pending or refused
handling in the page. `Update<State>` is a composed value of the update monoid, built from lens
setters (`set`, `over`) and part writes; `then` is the monoid's operation.

The gap is drawn by the framework, at the keyed row whose key the part maps from the object. The
rule is the owner's: the tap takes at once, and only a refusal or a loss speaks.

- **`Going`: nothing is drawn.** The row in place is the answer. If an object stays `Going` past a
  bound, 10 seconds from `since`, while the store of record is reachable, it has become a loss and
  speaks like one: its row says "Not saved yet. Still trying." The bound is far above an ordinary
  round trip, so a working connection never shows it.
- **Out of reach: one line for the page, not one per row.** While the store of record is out of
  reach and a write waits for it, the page shows one line, and no row says "Still trying." The line
  is `gap::offline`. It says "Offline. Your changes are kept on this device and go when the
  connection is back." only when the device has reported every write that waits, and otherwise
  "Offline. Your changes go when the connection is back. Keep this page open until then." The cause
  is one (the connection), so it is said once. It must be said at all because it is a loss the
  person must act on knowingly: others cannot see these changes yet. When nothing waits, nothing is
  shown, even offline.
- **`Refused`: per row**, with the store of record's words. The row's press keeps its label and sends the same act.

A mark that comes and goes must not move its row or the rows below it. The drawing never adds a
line. A row's mark is drawn inside the row's existing height: the words take the place of the row's
secondary text, clipped to one line, with the full words in the row's announced label. The row's own
press stays as it is. (The example's task rows already draw a refusal this way: the state line
changes, the row's height does not.) The page's one
line is an overlay at the foot of the window (`floor.ts` places it), outside the flow of rows, so it
moves no row. So no mark changes `π_w(view)` positions, and the Still gate is unaffected by marks coming and
going.

The Still gate already works over the rows of lists, so the key is there. Where a write has no row (a
settings toggle), the part names the key of the row that shows it. That is one line per part, not
per act. If even that is too much for some page, `view` reads `s.tasks.gap` directly, and the
experiment counts how often that happens.

**What `Program` becomes.** Today it has seven associated types: `Model`, `Msg`, `Effect`, `Flags`,
`Slot`, `Sub`, `Cause`. cause-derived takes it to six. This plan takes it to four:

| Today | Here | Why |
|---|---|---|
| `Model` | `State` | a product of declared parts, seen as `Known<State>` |
| `Msg` | `Act` | only the person's acts and the world's; readings are not messages, they are joins into parts |
| `Effect` | `Effect` (world only) | writes leave it |
| `Flags` | `Flags` | unchanged |
| `Slot` | gone | a part's place names its source |
| `Sub` | gone | a shared part is subscribed by being declared |
| `Cause` | gone | removed by cause-derived; pending is `own \ ↓frontier` |

`update(&mut Model, Msg) -> Vec<Effect>` becomes `act(&Known<State>, Act) -> Update<State>`, with
world effects returned beside the update. `owes`, `settles` and `subscriptions` go.

## Laws, as property tests

- **L (lens laws).** For every part's lens: put-get, get-put, put-put. Derived lenses get them by
  construction; the test runs over random states and values.
- **M (lifting is a monoid homomorphism).** `over ℓ id = id`, `over ℓ (u ∘ v) = over ℓ u ∘ over ℓ v`,
  and updates through disjoint lenses commute.
- **C (L1 obligation).** For a shared part, for any two causally concurrent events `e₁`, `e₂`:
  `apply e₁ ∘ apply e₂ = apply e₂ ∘ apply e₁` on the read value, or the part declares the field a
  multi-value register.
- **H (the homomorphism).** For any sequence of local acts, writes, syncs and flushes over two
  replicas, `read` of each replica's set equals the page's value computed by applying the same
  operations to L0. In particular, the value right after a tap equals the value read from any later
  set that includes the tap and nothing else.
- **O (order-free convergence).** For a set of events and every permutation of their arrival, two
  replicas that end with the same set draw the same view. For a monotone view, every intermediate
  view is below the final one.
- **S (stillness).** `still` returns `Taken` iff the window's projection is unchanged, and a remote
  join that only adds rows outside the window is taken.
- **G (the gap).** For each part's `gap: BTreeMap<ObjectKey, Gap>`: its keys are a subset of this
  replica's own objects, so another device's object is never a key (cause-derived's law 3). A key
  maps to `Refused { words }` exactly when the store of record wrote a refusal naming it, with those
  words. Otherwise it maps to `Going` exactly while the store of record has not reported it. An own
  object that the store of record has reported and not refused is not a key. For a local part the map is
  empty.

## What the person sees, on the experiment page

The experiment page is adding a task (in the example) and adding a todo (in the application). One
line per state:

- **Before**: the list, and an empty line to type into.
- **Just tapped, within 100 ms**: the new row is in the list, in place, with the line cleared. It is
  drawn from the local replica, which already holds it.
- **On its way**: nothing more. The row in place is the answer. Only if it is still unsettled 10
  seconds after the tap, with the box reachable, does its row say "Not saved yet. Still trying.",
  inside the row's height.
- **Kept on the device, the box out of reach**: the rows look ordinary. One line for the page,
  at the foot of the window over the content: "Offline. Your changes are kept on this device and go
  when the connection is back." It is one line because the cause is one. It is shown because the
  person may otherwise close the page or switch devices believing others can see the change. A page
  whose device keeps no writes says "Keep this page open until then." instead.
  Closing and reopening the page shows the same rows and the same line.
- **Refused**: the row stays, struck through, with the store of record's exact words in place of
  its secondary text, for example "Refused: a task with this name is already in the list", and its
  own press beside them. The row's height does not change.
- **Done**: nothing changes on screen, because nothing was drawn.
- **Undone**: the row leaves the list (a tombstone event) at once. Nothing is drawn while the
  tombstone is unsettled.

### The two simplicities

- **Behaviour**: a page speaks only on a refusal or a loss: a refusal per row, offline once per
  page, and an unsettled write only past 10 seconds. It says them in the same words on every page,
  because one piece draws them, and it never moves a row to say them. Today each page words them its
  own way, and some draw a sending state on every tap.
- **Code**: the page has no state for any of them. The example loses `State::Sending`, the act
  counter, `acted`, `owes`, `settles` and `Frame.settles`.

## Concepts this plan proposes, and the five questions

| Concept | MEANING | ALREADY THERE | LAW | BY CONSTRUCTION | WHAT GOES |
|---|---|---|---|---|---|
| `Part` with `Event` and `apply` | a schema (shared) or a register (local) | Prodrome schemas; `memo::Tree` | C, M | a local part's update is any `End(P)`, so there is nothing to check; a shared part's is tested by C | the page's own `Msg` cases for readings and answers |
| `Place` (three kinds) | where a part lives, chosen once | Prodrome store genesis; the overlay | none of its own; consequences under L1 | a part's place is in its declaration and nowhere else | `Slot`, `Sub` |
| `Known<S>`, `KnownPart<P>` and `Gap` (three kinds, keyed by object) | the state as known here, and the difference to the store of record | `covers` (cause-derived); the Prodrome's refused set; the replica's sync outcome | G | computed by one function in `prosopon-store` | `Cause`, `owes`, `settles`, the runtime's pending writes, every page's sending and refused states |
| `Update<State>` | a value of the update monoid | lenses are new to Prosopon; the monoid is `End(State)` | L, M | built only from lens setters and part writes | `Vec<Effect>` for writes |
| `#[derive(Parts)]` | the product and its lenses | nothing in Prosopon; proc macros already used for `FromJson` | L | lenses are generated, so the laws hold for every field | hand-written getters and setters |

No hand-written piece is needed in more than three places: the gap drawing is one piece, the seam is
one module. `Gap` has three kinds and `Place` three, and neither mirrors another list. Where `Gap`
could grow (a fourth kind for "removing"), it is the same `Going` on a tombstone event, not a new
kind.

## Stages

### Stage 1: this plan

This document. No code.

### Stage 2: an experiment on a branch (about 100 steps)

1. In `prosopon-store`, add the write side and `Known<P>` for one shared part, over an in-memory
   Prodrome replica and an overlay. `Gap` comes from cause-derived's `covers` if it has landed;
   otherwise from the same ancestry test, written once.
2. Add `Part`, `Place` and `Update<State>` to `viewtree`, beside `Program`, not replacing it.
3. Add `#[derive(Parts)]` for structs with one field per part.
4. Add the one gap drawing over keyed rows.
5. Rewrite the example's task list as a `Page`: tasks shared, the act counter gone, no `Sending`,
   no `acted`, no `owes` or `settles`. Keep the old page in the branch for the line count only.
6. Property tests: L, M, C, H, O, S and G, over the example and a two-replica harness.
7. Rewrite one small application page that writes and has the least gap handling (adding a todo),
   on a branch of the application that pins this branch by revision.
8. Report, in a PR comment on the experiment: source lines before and after for each page, lines
   added to the framework, which laws held, and every place where a page had to read `gap` itself.

The experiment wins if, summed over both pages and the framework, it deletes more than it adds, and
every law holds.

### Stage 3: migration, only if stage 2 wins (about 100 steps per batch)

Order: the pages with the most gap handling first, since they delete the most and test the gap
drawing hardest. In the application that is the conversation, the todos list and one todo, the
inbox, then settings. Each PR:

1. moves one page to `Page`, its parts declared;
2. deletes, in the same PR, that page's in-flight, unsent, held and refused code and its `Hold`
   and `Again` uses;
3. deletes any shared helper (outbox, unsent fold, refused rows) once its last user is gone;
4. once the last page moves, deletes `Program` itself, `Effect::Post` for writes, `Slot`, `Sub`
   and the runtime's `Picture` in favour of the per-part remote state.

No compatibility layer: Prosopon changes in its own PR and the application takes the pin.

If stage 2 fails, its report says where the meaning broke: which law failed, on which part, and
whether the failure is in L0 (a lens or a non-commuting update), L1 (a part that cannot merge) or the
gap (a state the person must see that `Gap` cannot say).

## Proposed rows

| Row | Moves | Likelihood | Proof |
|---|---|---|---|
| 1. `Part`, `Place`, `Update` in `viewtree` | three types and the lens lifting | high | laws L and M over random states |
| 2. `#[derive(Parts)]` | one proc macro generating lenses | high | law L for every generated lens; a compile test for a struct of four parts |
| 3. Write side and `Known` in `prosopon-store` | write to an overlay; read `own ∪ base`; compute `Gap` | medium-high (rests on the overlay's flush reporting reachability, and on the refusal naming the object) | laws H and G over two in-memory replicas |
| 4. The gap drawing | one piece over keyed rows: nothing for `Going` under 10 seconds, one page line while the store is out of reach, words per row for `Refused` | medium (a write with no row of its own needs a named key) | S holds with marks coming and going: for every gap map, the keyed rows' positions in the window equal those with an empty map; a `Going` object under the bound draws exactly the view with no gap; a test page with a write that has no row |
| 5. The example as a `Page` | rewrite tasks; delete `Sending`, `acted`, `owes`, `settles`, the act counter | high once rows 1 to 4 land | law O over all arrival orders of a small set; about 70 example lines gone |
| 6. One application page | adding a todo as a `Page`, pinned by revision | medium (the page's fold and prices readings must become parts; prices are (ii) in answer 3) | the application's own tests for that page, and law H against its store |
| 7. The report | count lines and gap reads | high | the numbers, posted on the experiment |
| 8. Migration, most gap handling first | one page per PR, deletions included | medium, and only if row 7 wins | each PR deletes more than it adds; the application's gate tests pass |

## The numbers this plan starts from

- Prosopon's example: 599 source lines; about 70 deal with the gap (`owes`, `settles`, `Cause`,
  `State::Sending`, `acted`, the act counter, `Frame.settles`).
- The application at its latest release: 29,889 lines in its pages crate, with 16 pages that
  implement `Program`. The release pins an older Prosopon (#46), from before `Cause`; so the count
  of gap handling there is of the page-level helpers, not of `owes` lists. Files naming the hold
  machinery: 20; the re-read effect: 12; unsent writes: 9; pending or optimistic drawing: 8. Six
  helper modules, about 1,500 lines together, read the gap: an in-flight list, a map from standing to
  what the person sees, refused rows, unsent and held folds, an outbox with a lateness timer, and the
  waiting and settled lists. These are what stage 3 deletes or moves into the one gap drawing.

## Verdict

**Partly right.** One state, composed through lenses, with the meaning a function of knowledge and
not of arrival, is right, and the Prodrome already supplies L1 with the laws it needs. Pending,
optimistic drawing, "the person's own", the device journal and the unsent list all fall out of it,
and they delete real code.

"Kept local versus shared is only a choice of where a part lives" is right for the meaning and
wrong for everything else a place decides: identity (a part cannot move), audience (who holds it)
and attestation (whose signature it carries). A place is chosen once, per part, at its first event,
and moving it is a migration. And five facts are never joins: refusal, nothing waiting, end of
turn, redaction and a send to the world. Four become events the store of record writes, after which
everything is monotone again; redaction becomes a migration to a successor store. Position on the screen is never monotone, and the Still gate stays
for it.

The smallest experiment: the example's task list, then adding a todo in the application, as
`Page`s over `Known` with laws L, M, C, H, O, S and G. If it wins, it deletes `Effect::Post` for
writes, `Slot`, `Sub`, every page's sending, unsent and refused states, and the six helpers that
read the gap today.

## Page state by kind, and values read at heads

For the main session to read before any more runtime code.

This section counts, from code, what each page of the application holds. It then states one meaning
that covers values the tab computes and values the server computes. It names one type for both, and
one law. It ends with the smallest experiment that would decide it.

### The count

The count is of the application at commit `f0ed5a1`, every page in `app/pages/src`. A page here is a file
with `impl Program`, plus the four views that `app/pages/src/reading.rs` runs (`briefing.rs`,
`briefings.rs`, `calendar.rs`, `thread.rs`). Each piece of a page's state is one of four kinds:

- **(a) view-local.** It lives in this view and dies with it: an open sheet, a filter, a press, a
  scroll anchor, the address the page was opened at.
- **(b) device.** It lives on this device and outlives the view: the clock, a draft, a scroll
  register, an inset, the device's own list of asks.
- **(c) a store the tab replicates.** The tab holds the store's objects and folds them itself: the
  fold of a chain, the unsent writes, a conversation's rounds.
- **(d) a reading the server computes.** The tab holds only an answer the server sent: a page
  payload read through `hold(...)`, a price, a drawing of a card, a waiting list, a briefing.

The method is mechanical, and a script in the session's scratch space ran it. It drops test
modules, blank lines and comments. It gives each field of each page's `Model` one kind, and each
`Local` source one kind (`app/pages/src/runtime.rs`). A line counts toward a kind when it names a
field or a source of that kind. A line that names two kinds counts toward both. A line that names
none is drawing or plumbing and counts toward none. A line counts as hand-made (d) machinery when it
names `hold(`, `Sub::Hold`, `Held`, `Input::Held`, `Input::Answered`, `Again`, `again(`, a reread or
`Retry`, `Reading::Loading`, `Reading::Error`, `Reading::Val`, `loading()`, `behind` or `Behind`, or
`.heard(`. Every machinery line also counts as (d).

| page | code lines | (a) view | (b) device | (c) replica | (d) server | (d) machinery |
|---|---:|---:|---:|---:|---:|---:|
| `about.rs` | 154 | 0 | 4 | 0 | 27 | 25 |
| `conversation.rs` | 2020 | 167 | 37 | 22 | 115 | 84 |
| `conversations.rs` | 144 | 14 | 12 | 13 | 5 | 5 |
| `desk.rs` | 718 | 70 | 0 | 0 | 2 | 2 |
| `inbox.rs` | 580 | 15 | 19 | 0 | 35 | 5 |
| `mail.rs` | 426 | 23 | 5 | 0 | 66 | 43 |
| `memory.rs` | 378 | 0 | 10 | 0 | 37 | 34 |
| `message.rs` | 344 | 19 | 5 | 1 | 37 | 32 |
| `needsyou.rs` | 169 | 18 | 0 | 0 | 11 | 4 |
| `secretary.rs` | 1027 | 106 | 24 | 29 | 34 | 29 |
| `settings.rs` | 1107 | 31 | 21 | 0 | 78 | 43 |
| `sheet.rs` | 233 | 5 | 7 | 2 | 8 | 8 |
| `todo.rs` | 1932 | 117 | 32 | 40 | 85 | 68 |
| `todos.rs` | 2321 | 201 | 31 | 51 | 59 | 35 |
| `typstlist.rs` | 354 | 21 | 8 | 20 | 8 | 8 |
| `route.rs` | 444 | 0 | 0 | 0 | 0 | 0 |
| `unknown.rs` | 61 | 0 | 0 | 0 | 2 | 2 |
| `reading.rs` | 216 | 0 | 0 | 0 | 31 | 31 |
| `briefing.rs`, `briefings.rs`, `calendar.rs`, `thread.rs` | 383 | 0 | 0 | 0 | 0 | 0 |
| **all** | **13011** | **807** | **215** | **178** | **640** | **458** |

The four views hold no state of their own. Each draws one (d) value that `reading.rs` holds and
hands them, so their lines name no field. Their whole state is (d).

The support files hold more (d) machinery: `waiting.rs` 25 lines, `card.rs` 5, `held.rs` 3 (the
`again` of `Prices`, which re-asks a price over a (c) fold), `named.rs` 2 and `runtime.rs` 1. With
them the hand-made (d) machinery is **494 lines**. By token, over the pages and those support
files (a line can fall in two groups):

| machinery | lines |
|---|---:|
| loading pairs: `Reading::Loading`, `Reading::Error`, `Reading::Val`, `loading()` | 182 |
| `Held`, `Slot::Held`, `Input::Held` | 151 |
| rereads and `Retry` | 70 |
| `Behind` and `behind` | 36 |
| `Again` and `again(` | 31 |
| `Input::Answered` and `.heard(` | 30 |
| `hold(` and `Sub::Hold` | 18 |

The prosopon crate the application pins holds the other half of the hand-made form:
`crates/prosopon/src/behind.rs` (12 lines), `crates/prosopon/src/held.rs` (32 lines), the `hold` and
`watch` arms of `slot.rs` and `sub.rs`, `Input::Held`, `Input::Answered` and `Effect::Again`.

**Is (d) the larger share?** Of the state that leaves the view, yes. (b), (c) and (d) together name
1033 lines, and (d) names 640 of them, which is 62%. (d) names 3.6 times as many lines as (c).
View-local state (a) is the largest kind overall, at 807 lines. Most (d) lines are machinery, not
use of the value: 458 of the 640, which is 72%. The (c) pages carry their own hand-made gap work
too (`Taps`, `Owed`, `Unsents`), which #59 to #61 already replace. Nothing yet replaces the 494
lines of (d) machinery.

### What a value the server computes means

A neutral example: a list of notes in a store, and a counter beside it. The tab replicates the
notes. The server computes the counter: how many notes every list the person shares holds, across
stores the tab does not hold.

**The meaning.** A (d) value is `f(S at H)`. `S` is the union of the stores `f` reads. `H` is a set
of heads, one per store, and it names everything at or below those heads. `f` is a pure function.
So an answer is a pair: the heads `H` and the value `f(S at H)`. An answer without its heads has no
meaning a page can trust, because the page cannot tell what it already includes.

**The order.** Two answers to the same reading are ordered by their heads. One answer is newer than
another when its heads descend from the other's heads. The tab keeps the newest answer it heard. An
answer that arrives late, with older heads, changes nothing. Two answers with heads neither of
which descends from the other are both stale; the tab asks again at the join of their heads. So
answers arriving in any order end at the same value, which is law O for (d).

**Settled.** A person's own write `w` is settled exactly when the store of record's frontier
descends from `w`. The tab learns that frontier from two places: the store's answer to a sync, and
the heads of every answer to a reading. Both raise the same frontier, so there is one per store.
A (d) answer whose heads descend from `w` therefore settles `w`, because the server computed it
from a store that held `w`.

**The tap shows at once.** The part's lens `apply(event, value)` is the same as for (c). The tab
shows `apply` of each own write the answer's heads do not cover, over the answer's value. When the
counter's answer predates the person's new note, the tab shows the count plus one. The law is the
one law H already states: `apply(e, f(S)) = f(S with e)`. A reading whose `f` has no such `apply` (a
total over inputs the tab cannot hold) declares `apply` as the identity. Its tap then shows nothing
until an answer covers it, and the gap draws `Going` meanwhile. No second law is needed.

**Behind, again and loading are readings, not state.** The answer is behind when the frontier the
tab knows descends strictly from the answer's heads. The tab asks again exactly while the answer is
behind. The reading is loading exactly while no answer has come. Each of `Behind`, `Again` and the
loading pair in the application is a hand-made copy of one of these three facts.

**(c) is the special case where the tab computes `f`.** For a (c) part the tab holds the stores and
`f` is the part's own fold, `read`. So the tab computes the answer itself, at its own heads. Its own
heads descend from every own write, so `apply` has nothing left to add. The store of record's
frontier still decides settled, exactly as for (d). (c) and (d) differ only in who computes `f`
and so at which heads the value stands.

### One `Known<P>`, one gap law

The type `KnownPart<P>` of #59 grows one field, the heads its value stands at:

```rust
pub struct KnownPart<P: Part> {
    /// The value at `at`, with `apply` of each own write `at` does not cover.
    pub value: P::Value,
    /// The heads the value was computed at; `None` while no answer has come.
    pub at: Option<Heads>,
    /// The person's own writes the store of record's frontier does not cover, or that it refused.
    pub gap: BTreeMap<ObjectKey, Unsettled<P::Key>>,
}
```

`Heads` is `At.read` of `crates/viewtree/src/at.rs` as it is: a map from store name to head
hashes. Nothing new names it.

Law G stays word for word, for both kinds. Its frontier is the store of record's frontier as the
tab knows it, raised by sync answers and by the heads of reading answers. Three readings follow from
`at` and that frontier, and no page stores them: loading is `at == None`, behind is "the frontier
strictly descends from `at`", and settled is "not a key of `gap`". For a (c) part, `at` is the
tab's own heads and is never behind. For a view or device part, `at` is `None`, `gap` is empty and
the value is the register's.

### What `Replica` becomes: who computes `f`

`Replica` today assumes a local store: `read` folds what the tab holds. It becomes the answer to one
question per shared part: who computes `f`.

- **The tab.** `Shelf` of `crates/prosopon-store/src/shelf.rs`, as it is. `read` folds the objects
  at the tab's heads.
- **The server.** A replica that holds the newest answer `(H, value)` and the person's own writes.
  `read` is that answer with `apply` of the writes `H` does not cover. `join` keeps the answer with
  the newer heads.

There is no second transport. The one `Store` source of #59 and #61 already sends the writes and
reads what the store holds after each answer. The send gains the names of the readings the page
shows, and which objects it needs with them. The answer gains the value of each. `Syncing::Send { letter }` becomes
`Syncing::Send { letter, needs }`. `Stored { letter, refused }` gains `values`. A part's `Place`
does not change: the notes and the counter are both `Shared("notes")`. Who computes `f` is a choice
of the replica, made once in `Page::init`, and the page's `act` and `view` cannot tell which it is.

**Where the heads-keyed answer lives.** In the Prodrome, beside sync, and it is neutral. The
Prodrome keeps a table of named pure functions over stores, and the application registers its own.
An answer is keyed by the function's name, its arguments and `H`. A pure function at fixed heads
never changes, so the key is a content key and the answer may be kept forever: the cache Answer 3
already names for a price. The Prodrome knows no application's meaning, only names, heads and
values. The page runtime knows no function, only that a part's replica is the server's.

### What of #59, #60 and #61 stays, and what goes

**Stays as it is.** `Part`, `Place`, `Writers`, `Gap`, `Unsettled`, `Parts` and its derive, `Known`
and `Update` from `crates/viewtree/src/state.rs` (#59). The runtime's split of events: a view or
device event applied at once, a shared event sealed into the replica (#59). The one `Store` source,
`Syncing`, `Heard` and `Reach`, and the rule that a write, an answer or a change of reach starts it
(#59). The fence that keeps every write out of the page's reach, with its `compile_fail` test (#59).
The tasks example on `Shelf` (#60), which is already the case where the tab computes `f`. The read
of the store of record when the page has nothing to send, and the restart rule (#61). The gap
drawing of `crates/viewtree/src/gap.rs`, whose `STILL_TRYING_AFTER` now also covers a reading with
no answer.

**Changes.** `KnownPart` gains `at`. `Reading<P>` of `crates/viewtree/src/page.rs` gains `at` and
loses `settled`, because settled follows from the frontier. `Replica::read` returns the value at
its heads, for either answer to "who computes `f`". `Syncing::Send` gains `needs`, and the
store's answer gains `values`.

**Goes from the runtime.** `Page`'s `type Replica`, `type Slot`, `type Sub` and `subscriptions`
(next part).

**Goes from the application: the deletion target.** The hand-made form of (d) is everything the
count names as machinery: 458 lines in the page files and 36 in `waiting.rs`, `card.rs`,
`held.rs`, `named.rs` and `runtime.rs`, so 494 lines in all. By token: 182 lines of loading
pairs, 151 of `Held`, 70 of rereads, 36 of `Behind`, 31 of `Again`, 30 of `Input::Answered` and
`.heard(`, and 18 of `hold(`. In the prosopon crate the application pins, `behind.rs` (12 lines),
`held.rs` (32 lines), the `hold` and `watch` arms of `slot.rs` and `sub.rs`, `Input::Held`,
`Input::Answered` and `Effect::Again` go with them.

### How many associated types

Answer 6 and "The ideal page" promised four. `Page` today has seven: `State`, `Act`, `Effect`,
`Flags`, `Replica`, `Slot` and `Sub`. The number is four, and the page owns all four: `State`,
`Act`, `Effect` and `Flags`.

- **`Replica` belongs to the runtime.** It follows from the state: one replica per shared part of
  `State`. `#[derive(Parts)]` names the type, as it already names `Known`. `Page::init` still
  chooses, per shared part, whether the tab or the server computes `f`, and returns that value
  without naming its type.
- **`Slot` and `Sub` belong to the runtime.** It already owns `Slot::Live`, `Source::Store` and
  `Msg::Store`. Every page source the count found is a store read, a server reading or a device
  register: (b), (c) or (d), and so a part. The remaining world listeners (keys, the clock, the
  address) are device parts the host writes, as `Page::now` already reads the clock.

The choice has one risk. If a world listener turns out not to be a device part, `Slot` and `Sub`
come back as one optional pair, and the count is six. The experiment below does not touch that
risk; the stage-3 migration of `todos.rs`, which listens to keys, would.

### The five questions, for the whole

1. **Meaning.** Every shared part's value is `f(S at H)`. The tab shows it with the person's own
   uncovered writes applied, and a gap for each own write the store of record's frontier does not
   cover. (c) and (d) differ only in who computes `f`.
2. **Already there.** Heads are `At.read`. The covering test is `covers` and `Shelf`'s heads. The
   lens is `Part::apply`. The gap is `Gap` and law G. The transport is the `Store` source. The
   cache with a content key is Answer 3's. The drawing of a slow answer is `gap.rs`. The new part
   is one field, `at`, and one replica kind.
3. **Law.** Law G, unchanged, over both kinds, with one frontier per store raised by both kinds of
   answer. Law O for (d): answers in any order end at the answer with the newest heads. Law H for
   (d): `apply` of an own write over an answer that does not cover it equals the answer that does,
   or `apply` is the identity. Each is a property test over random answers and arrival orders.
4. **By construction.** A page cannot store loading, behind or settled, because each follows from
   `at` and the frontier. A page cannot ask again, because only the runtime's source asks. A page
   cannot tell who computes `f`, because `act` and `view` see only `Known`. An answer cannot lack
   its heads, because its only constructor takes them.
5. **What goes.** The 494 lines of hand-made (d) machinery in the application, the old prosopon
   crate's `Held`, `Behind`, `hold`, `watch` and `Again`, and three of `Page`'s seven associated
   types.

### The smallest experiment that decides it

**The page.** `app/pages/src/memory.rs`. Its whole shared state is two (d) readings the server
computes, one of them a list. It has one tap that removes an item from the list. It has 378
code lines, of which 37 name (d) and 34 are machinery. It does not listen to keys or the clock, so
it tests the new part and nothing else.

**First, in this repository.** The tasks example gains the counter: a (d) reading the example's
server computes from the tasks store, with `apply` that adds one for each added task. Property
tests for laws G, O and H over (d) run in `crates/viewtree`. A test in `crates/prosopon-example`
drives a tap while the server is out of reach and checks that the count shows at once and the gap
shows `Going`.

**Then the page.** `memory.rs` declares its list as a shared part whose replica is the server's.
The tap writes an event through the part, and its `apply` removes the item. The page reads `Known`
and nothing else.

**What it would delete.** The 34 machinery lines of `memory.rs`: its two `Held` fields, its `hold`
subscriptions, its `Again`, its rereads and its loading pairs. Its `asks` field and the watch of the
device asks store go too, because the tap becomes a write to the part.

**What counts as a loss.** Any one of these:

- `memory.rs` ends with more code lines than it has today.
- A tap shows later than it does today, or a removed item comes back before an answer covers its
  removal.
- The page stores any of loading, behind or settled by hand.
- The runtime needs a second transport or a source per page.
- The tab sends more requests to the server per minute, at rest, than today's `hold` and `Again`.
- A law G, O or H property test fails for a (d) part.

If none of these happens, the same change runs on `about.rs`, `message.rs` and `mail.rs`, whose
shared state is (d) and nothing else. Each deletes the machinery the count names for it.
