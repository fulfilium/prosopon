# What comes in late: one piece that corrects a state, with a bound on the work of each tick

This is a design note. The piece is not built yet. A sketch of it is in `crates/prosopon-balancingpole/examples/late/`, and
`cargo run --release -p prosopon-balancingpole --example late` prints every number below.

**What is proposed, in five lines**

- A type in `clocked` that holds the state of a set of ordered events, `Log<K, E, S>`. No clock is in it.
- `advance(n)` takes at most `n` steps, first to the newest event and then from the first that is not right.
- While it is behind, it answers `Now::Behind`, with the state that has the newest events and passes over the late ones.
- The pole gives 256 steps to each turn. The worst turn falls from 1294 steps to 256, and its time from about 100 µs to 40
  (from 114 to 60 in the random schedules), and the pole stays up as before.
- No tree and no group. The numbers of the pole do not ask for one.

## What it means

A log is a finite set of events. Each has a key, no two have the same, and the keys have a total order. With a start `s0`:

    whole(set, k) = the left fold of step from s0 over the events of set with a key up to k, in the order of the keys

The piece holds enough to answer `whole(set, k)` while the set grows at any place.

1. **Order.** The same set gives the same state, bit for bit, in whatever order the events came, as long as none of them was
   refused.
2. **Settling.** After `settle(k)`, an event with a key before `k` is refused, and the refusal is a value. No state asked at
   `k` or later changes by it.
3. **Bound.** `advance(n)` takes at most `n` steps. `advance(a)` and then `advance(b)` is `advance(a + b)`. When nothing is
   left, the state is that of law 1.
4. **Behind.** What it answers while it is behind is `whole(part, k)`, where `part` is the set without the events that came
   late and are not folded in yet. So this is a state too, of fewer events, and not something half done. After the events
   were moved (`moved`, below), each event of `part` counts as it was when it was last folded, at the place that it had then.

Four things in the brief's laws had to be corrected.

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

Three answers were tried on the pole, each with ten bounds: a minute of the page's troubles, the same minute with each
picture 900 ms late, and 100 random lives of four seconds. Without a bound, 46 of the 100 are still up at the end. The number
is the furthest lean after the first two seconds.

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
        /// The fold without the events that came late and are not in yet.
        pub was: S,
        /// So many events held are not right yet.
        pub left: usize,
        /// So many steps were taken since it was last whole. Above twice the room, `n` is too small for what comes in.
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
  1600, and `insert` answers `Refused::Full`. In the page's minute 42,781 and 12,991 readings are refused so. The pole falls.
- **Enough for the events, too few for how late they are.** When a way stays late, each event makes every state after it
  wrong again before the last correction has ended. It settles, so the room is enough, and `left` stays above zero. With 128
  steps, one random life was behind for 2375 turns at a stretch.

**The second must show as well, and `left` does not show it.** One answer with 900 events left is a short delay or a fault,
and nobody can tell which. So `Behind` also says how many steps it took since it was last whole, `taken`. If nothing more
came, each event held would be folded at most twice before the log is whole. So when `taken` is above twice the room, what
came in since has cost more steps than all that the log can hold. That is a sign that `n` is too small, and no proof: it may
still catch up, slowly. This needs no `n`, no clock and no count that the caller keeps. The sketch does not have it.

**The rule for `n`.** If a late event comes at every `t`-th turn and has `d` events after it, and `a` events come each turn,
then `n` has to be about `d / t + 2a`. When every lean is a second late, the thousand records of the motor and the 30
pictures are after it: `1030 / 5 + 2.5`, which is 209. Late pictures and pairs of times add up to about 50 to that. **So the
pole takes 256.** With that no life was behind for more than 8 turns. The piece does not compute `n`, because only the caller
knows `d`, `t` and `a`.

## The numbers

On a virtual machine with 4 cores of an Intel Xeon at 2.30 GHz, native, optimised. Not measured on a phone. The steps are
exact and are the same on every machine. Each time is the least of three equal runs. A turn is one of the push, 1000 a
second. The row "no bound" is the sketch with as many steps as it wants. It takes the steps of the toy that ships and gives
the page's minute with the same bits; the program checks the bits first. Its time is that of the sketch, not of the toy.

**A minute of the page's troubles**

| steps a turn | mean | 99th | most | turns behind | longest behind | µs, mean | 99th | most | most for the pairs of times |
|---|---|---|---|---|---|---|---|---|---|
| 8 | 4.6 | 8 | 8 | 39.0 % | 370 | 0.8 | 18.5 | 36.6 | 35.9 |
| 16 | 4.8 | 16 | 16 | 18.0 % | 95 | 0.8 | 18.8 | 36.7 | 35.6 |
| 64 | 4.9 | 64 | 64 | 3.6 % | 21 | 0.8 | 20.8 | 39.4 | 35.9 |
| 128 | 5.0 | 128 | 128 | 1.4 % | 10 | 0.8 | 21.2 | 40.2 | 35.8 |
| 256 | 5.0 | 77 | 256 | 0.5 % | 5 | 0.8 | 20.8 | 39.7 | 35.8 |
| no bound | 5.0 | 76 | 1294 | none | 0 | 0.8 | 21.1 | 95.6 | 35.7 |

**100 random schedules of four seconds**, drawn as the laws of the toy draw them

| steps a turn | mean | 99th | most | turns behind | longest behind | µs, mean | 99th | most | most for the pairs of times |
|---|---|---|---|---|---|---|---|---|---|
| 64 | 8.7 | 64 | 64 | 8.8 % | 2943 | 0.9 | 15.6 | 49.3 | 37.4 |
| 128 | 10.8 | 128 | 128 | 4.5 % | 2375 | 1.0 | 15.3 | 52.4 | 37.1 |
| 256 | 11.9 | 256 | 256 | 2.2 % | 8 | 1.0 | 15.4 | 60.2 | 36.1 |
| no bound | 12.0 | 126 | 1286 | none | 0 | 1.0 | 21.1 | 114.4 | 37.1 |

**Turns behind after one late picture**, with no pair of times after it

| steps a turn | 100 ms late | 500 ms | 980 ms |
|---|---|---|---|
| 16 | 8 | 43 | 85 |
| 32 | 3 | 20 | 39 |
| 64 | 1 | 9 | 18 |
| 128 | 0 | 4 | 9 |
| 256 | 0 | 2 | 4 |

Three things were not expected.

- **Late readings are not the main cause.** In the page's minute, the pairs of times made 150,530 states wrong, in 1031
  turns. The leans made 47,969 wrong, because each comes behind the last records of the motor, and pictures and records of
  the motor 10,830.
- **A bound on the steps is not yet a bound on the turn.** After a pair of times, every reading in the window is placed
  again, and that is no step. With 8 steps a turn, the longest pass takes 35.9 µs, and no whole turn takes more than 36.6.
  What to do about it is below, at `know`.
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
      so the mean goes from 5 steps to about 7, and 156 kB are saved. But then "as it was" is no longer there for nothing,
      and that is what holds the pole up. If a user has states that are large, this is the place to look at again.

## The types

    /// The state of a set of events, folded in the order of their keys, while events still come in at any place.
    pub struct Log<K, E, S> { .. }

    impl<K: Ord + Copy, E: PartialEq, S: Copy> Log<K, E, S> {
        /// `room` is the most events that it holds. Nothing is allocated after this.
        /// Nothing before `open` is heard.
        pub fn new(start: S, open: K, room: usize, step: fn(S, &K, &E) -> S) -> Self;
        /// Takes no step.
        pub fn insert(&mut self, key: K, event: E) -> Result<(), Refused>;
        /// The log of what `place` makes of each event held. How many it refused: they are no longer in it. Takes no step.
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
- `step` is a function and not a trait, because one type would implement it.
- `Refused` is in a `Result`, so the compiler warns a caller that does not look at it.
- Two cursors do the work. The states before `right` are whole. Those from there to `front` are as they were. After `front`
  nothing is folded.
- The sketch is not all of this. It also answers the state that is right but old, so that the pole could try it, and it
  counts for the tables. It does not refuse a second event at a key, or one that `moved` puts before what is settled, and it
  has no `taken`.

### `know`: the map between the clocks

The map moves the times of events that are in the log. This has a place in the piece, `moved`, and the map itself stays with
the pole. It means the log of another set, `{ place(e) | e in the set }`. What is forgotten stays as it was folded. As long
as nothing is refused,

    insert e, then moved place  =  moved place, then insert (place e)

It cannot stay outside. It changes the order of the events and says from where the states are wrong, and both are inside. The
other way would be to build a new log, and that folds everything again after each of the 17 pairs a second.

**It can refuse, as `insert` can.** An event may land before what is settled, or on a key that is taken. In the sketch, an
event that lands before what is settled stays, and the answer is a wrong state called `Whole`. The piece takes such an event
out and says how many it took. The pole adds them to what it refused already. It should be none: the pole settles 50 ms after
it refuses, and that `SLACK` stays with it, because it is about how much a clock can be wrong.

**Its cost is not in `n`.** It looks at every event held and sorts them. The sketch moves an event one place at a time, as
the toy does today, so the cost grows with how many events move and how far. When a clock is off by much, that is far more
than in the tables. So the piece sorts with `sort_unstable`, which allocates nothing and whose worst case is `m log m` for
the `m` events held, at most the room. The states then lie in an array of their own and do not move. Then I would measure
again, also in a browser with a slowed processor. If this pass is still the worst part of the worst turn, it needs a bound of
its own, and that is another design: while it is half done, the events are in two orders at once.

## Who uses it

### The balancing pole, in this work

`Estimate` keeps the two maps, `Seen`, `State::until`, `State::take` and `WINDOW`. Its `VecDeque`, `Entry`, `folded` and the
loops that sort and settle go. `at(now)` is `advance(256)`, `settle(now - 1.05 s)`, and a `match` on `log.at(now)`. The laws
in `laws.rs` do not change. The sketch passes all six with 2500 cases and a bound of 256:

    PROPTEST_CASES=2500 cargo test --release -p prosopon-balancingpole --example late

A `Time` is a number of seconds without a total order, since such a number may be none. So the pole's key is a small type of
its own that compares with `total_cmp`, then puts the motor before the lean before the place.

### The shared state, in this note alone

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
Whether this is worth it is decided by how often an application starts over, and that is counted elsewhere. `viewtree` does
not change here.

**What has to stand in the order so that a new event leaves everything before it alone.** The new event has to rest on
everything before that place. The Eg-walker paper (arXiv 2409.14252, section 3.5) calls a version critical when each event of
the graph is either in it or under it, or happened after all of it. What rests on such a version comes after all of it in the
order, so the state there can be kept and what is before it forgotten. That is `settle`. A device that was away can still
bring an event that rests on something older, and then the version was not critical after all. For the pole, a second of time
decides that such an event is refused. A store may not refuse it, so it could forget states and never the events. An
application whose `step` does not commute, such as a text edited by several people, would need `Log` with such versions. None
of the three is one.

### The looper, in this note alone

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

Its note says that a second machine which keeps its last inputs would change the answer about a piece in `clocked`, and
sketches one, `Past<T>`, a ring of inputs. The pole is that machine, but the two share the question and not the method. So
this piece has another name, and that ring still has one user.

## Where it lives

In `clocked`, as `clocked::log`. The brief says that `clocked` and `viewtree` do not depend on each other. That is no longer
so: `crates/viewtree/Cargo.toml` has `clocked` as a dependency, and `clocked` depends on nothing. So `clocked` is below both
already, and a crate of its own would add a name and no freedom. No clock is in the type of the piece.

## What the person sees

Nothing new. With 256 steps the belief is behind for at most 8 turns, 8 ms, and the screen shows a picture every 16 ms. While
it is behind, the page draws `was`, which is what it would have drawn if the picture had come a little later. No word on the
page changes, and no state is added to a tap.

## Before a concept is added

1. **Meaning.** `whole(set, k)`, above. While behind, `whole(part, k)`.
2. **Already there?** The state as it was is in memory today, and is written over before anyone can read it.
3. **Law.** The state depends on the set. So "a late event" is no special case: every event is put in at its place.
4. **By construction.** A state that is behind is another variant. A step can only be the one given at `new`. A log that is
   not right yet cannot be made to forget.
5. **What goes.** In `Estimate`: the window, the cursor, the settling and the sort.
6. **Language.** None. It is one function, folded.

**Is it worth it?** (1) That the order of arrival does not count is now said once, in the piece, with a test on small whole
numbers in place of a pole. (2) Nobody can act on a state that is behind without having said so, and an event that a new map
puts too early is no longer kept in silence. (3) A machine with a deadline can correct a long past. (4) The next author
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
  "bound" before that is measured on a phone.

## The order of the work

1. `clocked::log`, with a property test for each of the four laws against the plain fold, and one that nothing is allocated.
2. `Estimate` on it, with `laws.rs` unchanged. The old window goes in the same commit.
3. `moved` with its sort. Measure again, on a slowed browser too.
4. The texts that are then no longer true: in `docs/balancingpole.md` what the belief is while it is behind, the cost of
   `know`, and "What goes into the library: Nothing"; in `docs/design-machines.md` how the pole folds again; the comments of
   `belief.rs`. The sketch goes, and the program uses the piece.

## To be decided by the reviewer

I would go on with the first answer of each.

1. While behind, only `was`, and not both states.
2. 256 steps for the pole.
3. `clocked`, and no new crate.
4. The pass of `moved` stays whole, with its worst case made smaller and measured.
5. `taken` in `Behind`, so that a caller can see that its `n` is too small.
