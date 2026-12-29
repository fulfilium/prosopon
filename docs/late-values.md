# What comes in late: one piece that corrects a state, in at most `n` steps at a time

The piece is `clocked::log`, and the balancing pole uses it. This note says what it means, why it answers as it does while it
is behind, and what it costs. Where a number comes from is said beside it.

**In five lines**

- `Log<K, E, S>` in `clocked` holds the state of a set of ordered events. No clock is in it.
- `advance(n)` takes at most `n` steps, first to the newest event and then from the first state that is not right.
- While it is behind, it answers `Now::Behind`, with a state that passes over the late events.
- The pole gives 256 steps to each turn, where a turn took up to 1294 before. The pole stays up as before.
- No tree and no group. The numbers of the pole do not ask for one.

## What it means

A log is a finite set of events. Each has a key, no two have the same, and the keys have a total order. With a start `s0`:

    whole(set, k) = the left fold of step from s0 over the events of set with a key up to k, in the order of the keys

The piece holds enough to answer `whole(set, k)` while the set grows at any place.

1. **Order.** The same set gives the same state, bit for bit, in whatever order the events came, as long as none of them was
   refused.
2. **Settling.** After `settle(k)`, an event with a key before `k` is refused, and the refusal is a value. No state asked at
   `k` or later changes by it.
3. **Bound.** `advance(n)` takes at most `n` steps. `advance(a)` and then `advance(b)` is `advance(a + b)`. When it has
   caught up, the state is that of law 1.
4. **Behind.** What it answers at `k` while it is behind is `whole(part(k), k)`, where `part(k)` is the set without some of
   the events that came since the log was last whole. So this is a state too, of fewer events, and not something half
   done. This holds as long as no event is moved.

**`part` depends on `k`.** Let `e1` come late, and let the correction pass it and stop at `q`. Then `e2` comes late, before
`q`. A state between `e2` and `q` has `e1` and lacks `e2`. A state after `q` lacks both. So the answers at two keys may be
the folds of two different sets.

**After `moved` (below), `was` is a state that stood in the log before the move.** If it refused none, then where `m` of the
events held are up to a key, `was` is the state that stood at the `m`th place before. If it refused some, `was` is one of
those states or what is settled.

Four things in these laws are easy to get wrong.

- *Settling has two points.* What is refused depends on `settle` alone. What is forgotten depends on how far the state is
  right, because only a right state may stand for the events before it. If one point did both, then `n` would decide which
  events are too old, and law 1 would be false.
- *The room is a limit too.* What cannot be forgotten yet takes room. If `n` is too small for long, the room is full, and
  then the next event is refused, whatever its key. So `n` can decide that one refusal, and it has a name of its own, `Full`.
- *Law 3 holds by construction.* `advance(n)` does one small act `n` times, and that act depends on nothing but the log. If
  it chose its work by the size of `n`, for example not to go to the newest event first when `n` is large, the law would be
  false.
- *Law 1 is about keys that differ.* Two events with one key have no order but that of arrival. So a second event at a key
  that is there is refused too.

## What it answers while it is behind

Three answers were tried on the pole with a sketch of the piece, each with ten bounds: a minute of the page's troubles, the
same minute with each picture 900 ms late, and 100 random lives of four seconds. Without a bound, 46 of the 100 are still up
at the end. The number is the furthest lean after the first two seconds. The sketch and the program that printed this table
are at commit `18e344c`, in `crates/prosopon-balancingpole/examples/late/`, which pull request 234 keeps.

| steps a turn | acts on | page | page, 900 ms late | random lives |
|---|---|---|---|---|
| 4 | any of the three | fell | fell | 0 |
| 8 | as it was | up, 0.087 | fell | 41 |
| 8 | right, but old | up, 0.225 | fell | 23 |
| 8 | nothing, it brakes | fell | fell | 0 |
| 32 | as it was | up, 0.024 | fell | 45 |
| 32 | right, but old | up, 0.025 | fell | 42 |
| 32 | nothing, it brakes | up, 0.026 | fell | 42 |
| 64 | as it was | up, 0.023 | up, 0.024 | 45 |
| 64 | right, but old | up, 0.025 | fell | 45 |
| 64 | nothing, it brakes | up, 0.024 | fell | 44 |
| 128 | as it was | up, 0.023 | up, 0.024 | 46 |
| 128 | right, but old | up, 0.024 | up, 0.070 | 46 |
| 128 | nothing, it brakes | up, 0.024 | up, 0.072 | 46 |
| 256 | as it was | up, 0.024 | up, 0.024 | 46 |
| no bound | | up, 0.024 | up, 0.024 | 46 |

- **As it was** has the newest events and passes over the late ones.
- **Right, but old** is the state folded again so far. It lacks everything after that, also what the motor was told since.
- **Nothing** is what a caller has that waits until it is right.

From 8 steps on, "as it was" is as good as each other answer or better, to a thousandth of a radian. So the piece answers
with that one alone. To give both would be free, but nothing would use the second.

"As it was" costs no memory. Each event keeps the state after it. When a late event comes in, the states after its place are
the old ones, and they are exactly the fold without it. They are replaced from the left, a few each turn. It costs one step
more for each event that comes while the log is behind.

    pub enum Now<S> {
        /// The fold of every event up to the key.
        Whole(S),
        Behind(Behind<S>),
    }
    pub struct Behind<S> {
        /// The fold of the events as they were when it was made.
        pub was: S,
        /// So many steps were taken since the log was last whole.
        pub taken: usize,
    }

There is no way to the state but a `match`, so nobody takes the one for the other.

**What the pole does with it.** It acts on `was`. That is honest there without a new field, because a `Belief` already says
on which sightings it rests, and when they were. If it is behind for long, no new lean is in `was`, the lean is soon older
than 50 ms, and `Steer` brakes, as it does when no lean comes.

### When events come in faster than the steps can take them

There are two ways to fall behind for good, and they show differently.

- **Too few steps for the events themselves.** While it is behind, an event takes two steps, one for `was` and one for the
  state that is right. The pole has 1.23 events a turn. With one or two steps nothing settles, the log fills its room of
  1600, and `insert` answers `Refused::Full`. In the page's minute the sketch refused 42,781 and 12,991 readings so. The pole
  falls.
- **Enough for the events, too few for how late they are.** When a way stays late, each event makes every state after it
  wrong again before the last correction has ended. It settles, so the room is enough, and the log is never whole.

**`taken` shows the second.** If nothing more came, each event held would be folded at most twice before the log is whole. So
when `taken` is above twice the room, what came in since has cost more steps than all that the log can hold. If it goes on
growing, `n` is too small. This needs no `n`, no clock and no count that the caller keeps.

**The rule for `n`.** If a late event comes at every `t`-th turn and has `d` events after it, and `a` events come each turn,
then `n` has to be about `d / t + 2a`. When every lean is a second late, the thousand records of the motor and the 30
pictures are after it: `1030 / 5 + 2.5`, which is 209. **The pole takes 256.** The test
`the_steps_are_enough_when_everything_stays_late` in `belief.rs` makes each lean and each picture 980 ms late for four
seconds, with both clocks telling their times: with 256 steps `taken` stays below twice the room, and with 192 the test
fails. The piece does not compute `n`, because only the caller knows `d`, `t` and `a`.

**A way that gets quicker costs more for a while.** The leans of before and those of after then come at the same time, and
the work of both adds up. In one trial, whose program is not kept, a way went from 789 ms to 632, and the log took 4352
steps, 17 turns, until it was whole. So `taken` may pass twice the room and the log still catches up, and no test may forbid
that in a random schedule. Several such changes close together keep it behind for as long as the late leans overlap. A new
lean is not in `was` then, since it comes behind the last records of the motor, and the pole brakes. The pole that folded
everything at once would have used it.

## The numbers

### What the piece costs

`cargo run --release -p prosopon-balancingpole --example late` prints these times. "Before" is the same program on the
`Estimate` that had its own window. The first two columns are native, on a virtual machine with 4 cores of an Intel Xeon at
2.30 GHz, each the least of 200 runs. The last two are the program built for WebAssembly with the options of the page's
release build, in Chromium 159 on that machine with its processor slowed 6 times, each the mean of 100 runs. It was built for
`wasm32-wasip1`, and a page gave it the clock `performance.now()`, which has steps of 5 µs there. That page is not in the
repository. No phone was measured. The browser's figures below 100 µs vary by up to a half from run to run.

| in one turn of the push | before | now | slowed browser, before | now |
|---|---|---|---|---|
| one picture is put in its place, 33 ms late | 0.1 µs | 0.2 µs | 20 µs | 18 µs |
| the same, 500 ms late, which is the worst place | 1.2 µs | 1.6 µs | 64 µs | 60 µs |
| the same, 980 ms late | 0.3 µs | 0.4 µs | 29 µs | 14 µs |
| all are placed again after a pair of times, and none passes another | 15 µs | 22 µs | 259 µs | 275 µs |
| the same, and each lean moves by half a second | 684 µs | 44 µs | 5600 µs | 574 µs |
| the states are folded again after a picture 980 ms late | 33 µs | 11 µs | 384 µs | 83 µs |

- **`n` bounds the steps and nothing else.** Two costs are outside it. `insert` moves the events on the shorter side of the
  place, up to half of those held. `moved` looks at all of them and sorts them.
- **Each has a worst case that the room gives.** The worst turn of the pole puts a few readings in, places all again once for
  each clock, and takes 256 steps. By the table that is about 1.3 ms in the slowed browser if both clocks also move their
  readings by half a second, and it was above 11 ms. A turn of the push is 1 ms, and the page runs 16 of them for a picture.
- **`moved` is still the most of the worst turn.** To bound it too is another design: while it is half done, the events are
  in two orders at once.

The whole toy in a minute of the page's troubles, native, the least of 5 runs for each turn:

| | mean | 99th percentile | most |
|---|---|---|---|
| before | 0.8 µs | 16.6 µs | 65 µs |
| now | 1.1 µs | 21.5 µs | 61 µs |

**In the ordinary minute little is won, and the mean turn is a third slower.** The steps of the worst turn cost less, and the
sort costs more. The old loop moved an event one place at a time, which is quick when the leans pass two or three records of
the motor, as they do here, and slow when a clock is off by much. The sort takes from 22 to 44 µs, however few events pass
each other. What is won is the bad case.

### The steps, by the bound

These are from the sketch at commit `18e344c`, and what is built takes the same steps in the page's minute. The sketch's
program compares its bits with those of the pole that shipped then. The steps are exact, and the same on every machine. A
turn is one of the push, 1000 a second.

**A minute of the page's troubles**, with the picture 0 ms late

| steps a turn | mean | 99th | most | turns behind | longest behind |
|---|---|---|---|---|---|
| 8 | 4.6 | 8 | 8 | 39.0 % | 370 |
| 16 | 4.8 | 16 | 16 | 18.0 % | 95 |
| 64 | 4.9 | 64 | 64 | 3.6 % | 21 |
| 128 | 5.0 | 128 | 128 | 1.4 % | 10 |
| 256 | 5.0 | 77 | 256 | 0.5 % | 5 |
| no bound | 5.0 | 76 | 1294 | none | 0 |

**100 random schedules of four seconds**, drawn as the laws of the toy draw them

| steps a turn | mean | 99th | most | turns behind | longest behind |
|---|---|---|---|---|---|
| 64 | 8.7 | 64 | 64 | 8.8 % | 2943 |
| 128 | 10.8 | 128 | 128 | 4.5 % | 2375 |
| 256 | 11.9 | 256 | 256 | 2.2 % | 8 |
| no bound | 12.0 | 126 | 1286 | none | 0 |

**Turns behind after one late picture**, with no pair of times after it

| steps a turn | 100 ms late | 500 ms | 980 ms |
|---|---|---|---|
| 16 | 8 | 43 | 85 |
| 32 | 3 | 20 | 39 |
| 64 | 1 | 9 | 18 |
| 128 | 0 | 4 | 9 |
| 256 | 0 | 2 | 4 |

Two things were not expected.

- **Late readings are not the main cause.** In the page's minute, the pairs of times made 150,530 states wrong, in 1031
  turns. The leans made 47,969 wrong, because each comes behind the last records of the motor, and pictures and records of
  the motor 10,830.
- **A step is only as short as the caller makes it.** The pole's `step` moves the physics on in parts of 1 ms from one event
  to the next. The motor writes a record each millisecond, so a step is one part or less. If the push misses 50 turns, one
  step is 50 parts. The piece counts steps and cannot see this.

## Where the algebra decides

| What `step` is | What it buys | One late event costs | Who |
|---|---|---|---|
| a function | keep states, fold again from the nearest | the events after it | the pole |
| an act of a small monoid | a tree of products | the logarithm of the length | nobody here |
| an act of a commutative monoid | add the late part, in any order | one step | the shared state, in its registers |
| an act of a commutative group | also take an old part away | the length of the part | the looper |

**One signature does not cover two of these without a flag.** Every `step` is an act of a monoid, that of the functions from
state to state. But a product of a thousand such functions is not small: to apply it costs a thousand steps. So a tree needs
a product that the caller gives, a commutative monoid needs a promise about the order, and a group needs an inverse. Each is
one more thing to ask of every caller, and the first row is the only one that asks nothing.

**The pole has no small product.** `Body::after` is not linear in the lean, and the cart stops at the end of the rail. Nor
would a tree help it much. Most late events are leans, about four events back, and a tree over 1230 events takes about eleven
products for it.

**What each would need.** The tree: a type `M` with a product, `E -> M`, and `M` acting on `S`, with the law that the act of
a product is the acts one after the other. The commutative monoid: nothing at all, because a late event is then like any
other, and a plain fold is enough. The group: an inverse as well.

**How many states to keep: one for each event.** It takes 104 bytes of the 184 of an event, so 166 of 294 kB for the room of
1600. With one for every 16 events, each correction starts about 8 steps early. A correction comes about every fourth turn,
so the mean goes from 5 steps to about 7, and 156 kB are saved. But then "as it was" is no longer there for nothing, and that
is what holds the pole up. If a user has states that are large, this is the place to look at again.

## The types

    /// The state of a set of events, folded in the order of their keys, while events still come in at any place.
    pub struct Log<K, E, S> { .. }

    impl<K: Ord + Copy, E: PartialEq, S: Copy> Log<K, E, S> {
        /// `room` is the most events that it holds. Nothing is allocated after this.
        /// Nothing before `open` is heard.
        pub fn new(start: S, open: K, room: usize, step: fn(S, &E) -> S) -> Self;
        /// Takes no step, and moves the events on the shorter side of the place.
        pub fn insert(&mut self, key: K, event: E) -> Result<(), Refused>;
        /// Replaces each event that is not settled by `place(event)`. How many of them it refused: they are no longer in it.
        /// Takes no step, looks at every event held and sorts them.
        #[must_use]
        pub fn moved(&mut self, place: impl Fn(&E) -> (K, E)) -> usize;
        /// At most `n` steps.
        pub fn advance(&mut self, n: usize);
        /// Nothing before `key` is heard from now on.
        pub fn settle(&mut self, key: K);
        /// Asked before what is settled, it answers at the settled point.
        pub fn at(&self, key: &K) -> Now<S>;
    }

    pub enum Refused { Settled, Twice, Full }

- `step` is given once, at `new`. If each `advance` took one, two calls could fold with two functions.
- `step` is a function and not a trait, because one type would implement it. It does not get the key: an event carries what
  its step needs.
- `Refused` is in a `Result`, so the compiler warns a caller that does not look at it.
- Two cursors do the work. The states before `right` are whole. Those from there to `front` are as they were. After `front`
  nothing is folded.

### `know`: the map between the clocks

The map moves the times of events that are in the log. This has a place in the piece, `moved`, and the map itself stays with
the pole. It means the log of another set, `{ place(e) | e in the set }`. What is forgotten stays as it was folded. As long
as nothing is refused,

    insert e, then moved place  =  moved place, then insert (place e)

It cannot stay outside. It changes the order of the events and says from where the states are wrong, and both are inside. The
other way would be to build a new log, and that folds everything again after each of the 17 pairs a second.

**It can refuse, as `insert` can.** An event may land before one that is settled, or on a key that is taken. Such an event is
taken out, and `moved` says how many there were. An event whose place is settled already, but which is not forgotten yet,
stays where it is. An event that lands before the point of `settle`, but after every settled one, is still in the right
order, so it stays too. The pole settles 50 ms after it refuses, and that `SLACK` stays with it, because it is about how much
a clock can be wrong. A few readings are always at that edge, and a pair of times may move one of them past a settled record
of the motor. It is taken out then, after it was used for a second, and the pole counts it with those that it refused. The
old `Estimate` folded it out of its order.

**Its cost is not in `n`.** It sorts with `sort_unstable`, which allocates nothing and whose worst case is `m log m` for the
`m` events held, at most the room. The states lie in an array of their own and do not move.

## Who uses it

### The balancing pole

`Estimate` keeps the two maps, what a reading says (`Seen`), the physics (`State::until`, `State::take`), the window after
which a reading is refused, and the count of those refused. The queue of readings with a state beside each, the settled
state, the cursor and the loops that sorted, folded and settled are gone. `at(now)` is `advance(256)`, `settle` at 1.05 s
before `now`, and a `match` on `log.at`. The laws in `laws.rs` do not change. A change to the belief asks for them with more
cases:

    PROPTEST_CASES=5000 cargo test -p prosopon-balancingpole --lib

A `Time` is a number of seconds without a total order, since such a number may be none. So the pole's key is a small type of
its own that compares with `total_cmp`, then puts the motor before the lean before the place.

### The shared state, which should not

**The order fits, and the state does not.** These are two answers.

*The order.* `order_among` gives parents first, and of those that are ready the one with the least name. An event names its
parents when it is made, so nothing rests on a new event that has just come in. To put it in the order takes one turn of the
walk and makes no other event ready. So all others keep their order, and which of two events is first depends only on them
and on what is under them. That is a total order that belongs to the events. It is no key, though: to compare two needs the
graph. And `order_among` over a part of the history passes over the parents outside it, so its order can differ from that of
the whole.

*The state.* The value of a store is not the fold of `apply` in that order. The first lines of the Prodrome's
`dag/src/fold.rs` say that only ancestry decides what a write supersedes, and that no linearisation picks a winner. For
`Writers::MultiValue`, two events written apart about one thing are both kept (`crates/viewtree/src/state.rs`). A fold of
`apply` in any one order would let the last one win. So `Log` over `apply` would give a value that the store does not have,
and **the shared state should not take this piece.**

**What `onward` would do in place of `None`.** The registers of the store join, and a join commutes. So nothing is folded
again and no order is needed: a write that comes late joins the register of the thing it is about, at the cost of one write.
`onward` has only the value, and in the value it can no longer be seen which writes a register held. So it would have to move
the registers on, and read the value from them. The Prodrome's store folds so already (`store/src/store/memory.rs`). For
`Since::Unknown` it stays `None`: the events are not there, or a key came or went, which changes what an older write says.
Whether this is worth it is decided by how often an application starts over, and that is counted elsewhere.

**What has to stand in the order so that a new event leaves everything before it alone.** The new event has to rest on
everything before that place. The Eg-walker paper (arXiv 2409.14252, section 3.5) calls a version critical when each event of
the graph is either in it or under it, or happened after all of it. What rests on such a version comes after all of it in the
order, so the state there can be kept and what is before it forgotten. That is `settle`. A device that was away can still
bring an event that rests on something older, and then the version was not critical after all. For the pole, a second of time
decides that such an event is refused. A store may not refuse it, so it could forget states and never the events. An
application whose `step` does not commute, such as a text edited by several people, would need `Log` with such versions. None
of the three is one.

### The looper, which should not

Its tape is a commutative group. For as long as no new recording begins, it folds nothing again: it adds the new part and
takes the old away. What is long there is one part, up to 48,000 samples, and not the number of events. So `Log` would be the
wrong piece, and one copy of the tape for each event would be far too much.

- **What it could take:** law 3 and `Now`. Its note says that one thing is missing, a bound on the work of one block, and
  proposes a `change` that is spread over some blocks. Such a correction is a list of small additions that commute, so it can
  stop after any `n` of them, and a tape that is half corrected is a state that is behind. That is a cursor over one range,
  and its `sweep` does this with pages already. `begin` finishes the sweep before it records, so it would have to finish the
  correction there too, or carry it over.
- **What stays its own:** the tape, the group, and what a press means. A press there is decided no earlier than the one
  before it was, so its state depends on the list of what was told, and law 1 does not hold for it.

Its note says that a second circuit which keeps its last inputs would change the answer about a piece in `clocked`, and
sketches one, `Past<T>`, a ring of inputs. The pole is that circuit, but the two share the question and not the method. So
this piece has another name, and that ring still has one user.

## Where it lives

In `clocked`, as `clocked::log`. `crates/viewtree/Cargo.toml` has `clocked` as a dependency, and `clocked` depends on
nothing. So `clocked` is below both already, and a crate of its own would add a name and no freedom. No clock is in the type
of the piece.

## What the person sees

Nothing new. In the page's minute the belief is behind for at most 5 turns, 5 ms, and the screen shows a picture every 16 ms.
While it is behind, the page draws `was`, which is what it would have drawn if the picture or the pair of times had come a
little later. No word on the page changes, and no state is added to a tap.

## Before a concept is added

1. **Meaning.** `whole(set, k)`, above. While behind, `whole(part(k), k)`, or a state from before a move.
2. **Already there?** The state as it was lay in memory before too, and was written over before anyone could read it.
3. **Law.** The state depends on the set. So "a late event" is no special case: every event is put in at its place.
4. **By construction.** A state that is behind is another variant. A step can only be the one given at `new`. A log that is
   not right yet cannot be made to forget.
5. **What goes.** In `Estimate`: the window, the cursor, the settling and the sort.
6. **Language.** None. It is one function, folded.

**Is it worth it?** (1) That the order of arrival does not count is now said once, in the piece, with a test on lists in
place of a pole. (2) Nobody can act on a state that is behind without having said so, and an event that a new map
puts too early is no longer kept in silence. (3) A circuit with a deadline can correct a long past. (4) The next author
writes a key, a `step` and a number. (5) A reader holds in mind two cursors.

**The two simplicities.** For the person nothing changes. The code gets one general type more, and the pole keeps only what
is about a pole.

## Who would say what

- **Conal Elliott** writes `whole` first, and asks what the answer means while it is behind. It is the same function of fewer
  events.
- **Edward Kmett** asks the least of `step`: that it is a function. He would not put a monoid in the signature that its only
  user cannot give.
- **Alexis King** wants `Now` and `Refused`, and no `is_behind()`.
- **Justin Le** wants one function for one step, and `advance` as its repetition. Then the law of the bound needs no thought.
- **Somebody who writes games** asks for the worst turn, finds the pairs of times in it, and does not believe the word
  "bound" before all of that turn is measured on a phone.
