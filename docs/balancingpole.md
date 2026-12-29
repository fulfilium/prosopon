# balancingpole: a pole that keeps itself up, even when what it sees comes late

A toy. A pole stands on a cart, the cart moves left and right to keep it up, and a person pushes the pole with a finger.
Its four parts run at four speeds, on clocks that drift apart, over links that are late, lose messages and swap them. It
is here to show clocks, late readings and replay, and to find out what `clocked` does not say about them.

## What it means

- **The world** is a function of time. `World::after(self) -> World` is one millisecond of it: a pure step of the cart
  and the pole under the push of the motor and of the finger.
- **A reading** is a value with the time at which it was true, on the clock of the part that made it. It is a sample of a
  function of time. When it arrives is not part of it.
- **The belief** is a function of two sets: the readings so far, and the pairs of times so far. It is the fold of the
  readings in the order of their times. Arrival order does not occur in this sentence, so law 1 says only that the code means
  it. A turn of the push folds at most 256 readings. When more are wanted, the belief is for some turns the fold without
  those that came late, or with the leans where the last map put them ([what comes in late](late-values.md)). The window
  bounds what the code can do: a pair counts for the readings that are not settled yet when it comes and that it does not
  move to before a settled one, and a reading at the very end of the window is taken or refused by what is known of its clock
  when it comes.
- **The map from one clock to another** is the set of the newest 16 pairs of times. Each pair allows an interval for every
  mapped time, and the map is the intersection of these intervals: the middle is the time, half the width is the error.
- **A turn** is one tick of a part. Its value is `Done(what the part made)` or `Missed`. The clock counts both, so a missed
  turn is an element of the stream and not a hole in it.

## The types

```rust
/// A value with the time at which it was true. The value is private, and `within` is how it is taken out.
pub struct Reading<C, T> { when: Moment<C>, value: T }

/// What `within` answers. A caller has no value in the second arm, so it cannot use an old one.
pub enum Age<T> { Fresh(T), TooOld }

impl<C, T> Reading<C, T> { pub fn within(self, now: Time<C>, most: f64) -> Age<T>; }

/// One turn of a part.
pub enum Turn<T> { Done(T), Missed }

/// A moment as clock `C` knows it: `at`, give or take `off` seconds. `off` is 0 on the clock that made the reading.
pub struct Moment<C> { pub at: Time<C>, pub off: f64 }

/// What `B` knows of `A`'s time: the pairs it keeps, never none, because both clocks are started together.
pub struct ClockMap<A, B> { .. }
impl<A, B> ClockMap<A, B> { pub fn meet(&mut self, pair: Pair<A, B>); pub fn moment(&self, there: Time<A>) -> Moment<B>; }

/// The belief: the maps between the clocks, and a `clocked::log::Log` of the readings.
pub struct Estimate { .. }
impl Estimate { 
    pub fn hear(&mut self, now: Time<Push>, seen: Seen);
    pub fn know(&mut self, met: Met); // a pair of times, with one of the two clocks that it hears
    pub fn at(&mut self, now: Time<Push>) -> Belief;
}
```

`Time<C>` is `scene::Time`, which exists. `within` adds the error of the clock map to the age, so a time that is badly
known counts as older, never as younger.

### The map between clocks

A part sends a beat eight to ten times a second (the chooser at each of its four turns), on a quick lane that takes at
most 2 ms or loses it. The receiver is promised 4 ms, for the millisecond in which the world does one thing after another and for clocks that run fast. It looks
at every turn. A beat that it sees now and did not see at its last look arrived between the two looks, so it was sent
between `last look − 4 ms` and `now`. That interval is the pair. It stays true when the receiver itself missed turns: the
last look is then longer ago and the interval is wider.

From a pair, and a stated bound on the drift, each other moment of the sender has an interval that widens with the distance
to the pair. The intersection of the intervals of all pairs is a maximum of lower ends and a minimum of upper ends. Both
are exact in floating point and commute, so the map depends on the set of pairs and not on their order.
No rate is estimated, and a rate that wanders inside the bound does no harm.

### The belief: what was compared

| way | law 1, bit for bit | why |
|---|---|---|
| **Keep the readings of the window in time order, fold again from the last settled state** | holds | the fold sees only the sorted set |
| the same, with the state kept beside each reading | holds | the same function; the fold restarts at the place where the late reading goes in |
| correct the present state by a late reading, moved forward | fails | the state depends on what came between |
| add up what each reading says (least squares, an information filter) | fails | sums of floating-point numbers depend on their order, and the pole is not linear |
| take only the newest reading of each part | holds | but a late picture that was overtaken is lost, and so is the speed that it would have told |

The second row is built, as `clocked::log`. The readings of the window are the monoid (a union of sets), the belief is a fold
of it, and what is older than a second is settled into one state and forgotten.

The map changes when a pair comes, and with it the time of every reading in the window. A time that was fixed on arrival
would bring the arrival order back in. So a reading keeps its own clock's time, and `know` places the readings again. The
turns after it fold again from the first that moved. That happens about seventeen times a second and wants up to about 1300
steps, which six turns take.

Two limits. A set has each member once, and the code does not look for a repeat, because a link never repeats a message.
And settling waits 50 ms after the window, which is enough while a clock is known to 50 ms, that is, for twenty seconds
without a beat. The link would have to lose every beat for so long.

## Which of the five needs is new

| need | what `clocked` and `scene` say already | what is new |
|---|---|---|
| how old a value is | `scene::Time<C>`. `design-circuits.md` says "a value with its time is a pair" | the value cannot be had without its age |
| late values in order | `pop_if` and `Arrivals` hold back a value until it is due, for values that come early | a value that is due in the past: the fold over the window, which is `clocked::log` now |
| two drifting clocks | `Time::across`, from one pair, with equal seconds | many pairs, a stated drift, and the error |
| a missed turn | `Fixed::advance` counts `dropped`; `Runner::catch_up` passes ticks with an input of rest | the missed turn is the part's output at that tick, and the next part matches on it |
| several parts read one value | `#[derive(Part)]` with `every_tick`, on one clock | nothing on one clock. Between clocks each reader needs its own buffer, because a buffer has one reading end |

### The wiring, and a link between two clocks

`#[derive(Part)]` serves the parts of one clock: the push is such a struct. It cannot serve parts on different clocks. Its
step takes one `Tick<C>`, and a struct whose fields tick at different moments has no such step. That is the right refusal:
two clocks are joined only by buffers.

`Circuit::wiring` of the push names the ears as a part that hears nothing. That is all it can say. `Wiring` has one clock,
and `Delay` counts ticks of it. The other clock, the lateness and the loss of the link are not described. This toy does not
need them described, so nothing is added.

## One part in full

This is all that the author writes for the picture:

```rust
/// Thirty times a second: where the cart is, to half a centimetre.
pub struct Picture;
impl Clock for Picture {}
impl Periodic for Picture { const RATE: u32 = 30; }

pub struct Camera;
impl Circuit for Camera {
    type Clock = Picture;
    type In<'t> = &'t Body;
    type Out = f64;
    fn step(&mut self, _: Tick<Picture>, body: &Body) -> f64 {
        (body.cart.place * 200.0).round() / 200.0
    }
}
```

and its line in the wiring: `part(Who::Picture, Camera, |world| &world.body, place)`. It says nothing of time, lateness,
drift or missed turns. The clock stamps its output, the link makes it late, and the push reads it by its age.

A part at a fifth speed is one more such circuit and one more such line. It also needs its name in `Who`, so that a schedule
can trouble it, and a `link(ms, every)`, whose far end goes to the part that hears it.

The parts:

- **the angle** (200 a second) tells how far the pole leans, almost at once;
- **the picture** (30 a second) tells where the cart is, about 100 ms ago or as late as the person chooses;
- **the chooser** (4 a second) reads the belief and says where the cart should be: a step towards the middle;
- **the push** (1000 a second) folds the belief, and pushes the cart so that the pole stays up and the cart goes to the
  chosen place. It balances on an angle no older than 50 ms, and otherwise puts the brake on. When the chooser missed its
  turn or its word is old, the push only stops the cart from rolling.

The motor keeps its last push through a missed turn of the push part, and brakes after 20 of them.

The toy does not feel the finger. It learns of the lean at once, and of where the cart went only from a picture. Until then
it reckons the cart's place from what its motor did. So its belief stays close to the truth although its last picture is
far from it: the later the picture, the further the last picture stands behind, and the belief a little. That is the lesson
of the page.

## A schedule

The whole toy is one circuit on the clock of the truth, 1000 ticks a second. Its input at a tick is the slice of what
happens then:

```rust
pub enum Move {
    Finger(Finger),       // away, or at a place and a height, and the side to which it pushes
    To(Who, Trouble),
}
pub enum Trouble {
    Way(Weather),         // of the messages of this part
    Drift(i8),            // its clock runs so many times eight millionths fast: about a thousandth at most
    Miss(u16),            // it misses its next turns
}
pub enum Weather {
    Late(u16),            // from now on every message takes so many ms
    Hold(u16),            // the next one takes so many ms more, so later ones overtake it
    Lose(u16),            // the next ones are lost
}
```

So a schedule is a `clocked::Timed<Move>`, a recording is the same list, and `Runner::run_timed` plays it. There is no
second format. A clock that drifts is a `clocked::Fixed` that is given `1_000_000 + drift` nanoseconds for each millisecond.

**Can `crates/simulator` hold this?** No. Its world is people, devices, a server and a network, and time passes only by the
move `Wait(ms)`. A device hosts a page's `Program`, which acts when a message comes. Missing are: a thing that steps
because time passed, at its own rate; a clock that differs from the schedule's; and a world with a state between events.
Its idea is used here (a run is the left fold of a list of moves, and proptest shrinks that list), and no second simulator is
written: what steps the parts in the tests is the toy itself, the same code that the page runs.

## Laws, each a test with this name

1. `order`: the same readings, late by any amount inside the window, give the same belief as in time, bit for bit, and so do
   beats that come in another order before a reading is settled. A reading older than the window is refused and counted
   once. The test leaves out the 15 ms on each side of the window's end, where the error of the clock decides.
2. `age`: whenever the push part tells the motor to push, the angle it was reckoned from is at most 50 ms old. The motor
   keeps that push for at most 20 ms when the part then misses its turns.
3. `clocks`: a mapped time is wrong by at most the error stated with it. From the angle to the push, that error is at most
   3 ms and a four-hundredth of the time in which no beat was heard. A part that looks less often knows less: the
   chooser, with four looks a second, knows the push's time to about an eighth of a second.
4. `rest`: troubles and fingers come in the first two seconds. In the twelfth second the pole is up all the time, or the
   cart is at rest all the time. When the angle has stopped coming, the cart is at rest. A pole that stands stays up when
   only the chooser is in trouble.
5. `replay`: one recording, one run, with `laws::replay_is_exact`.
6. `nothing_is_allocated` after the start, with `laws::allocations`.

`order`, `age`, `clocks` and `rest` are asked of 1,024 cases each, and of ten thousand with `PROPTEST_CASES=2500`. `order`
needs no world, only readings and the moments at which they come; the others play random schedules.

## What the person sees

Three things in one picture, a sentence that says which is which, and one control: how late the picture comes.

- **what is true**, in full ink: the pole and the cart;
- **the last picture**, a grey cart: where the toy last saw it;
- **what the toy believes**, a wider blue pole and cart behind the true ones, so that an edge of it shows on the side to
  which it is wrong.

Pushing the pole:

| state | what the person sees |
|---|---|
| before | the pole stands, and the grey and the blue lie behind it |
| just touched | the pole gives way under the finger at the next frame, and a dot shows where the finger presses |
| on its way | the pole leans and the cart runs; the grey cart stays where the toy last saw it, and the blue one runs along with the true one, a little beside it |
| done | the pictures arrive, the grey cart comes after the true one, and the cart has brought the pole back to the middle |
| out of reach | nothing here leaves the device, so there is no such state |
| refused | pushed too hard, the pole falls and the cart brakes: "It fell. It will stand again in a moment." |
| undone | two seconds later it stands in the middle again. There is no button. A finger cannot lift a pole that lies; one that is still down pushes the new pole |

Choosing the lateness: the tapped choice is the marked one at once, and the next pictures come that late. It cannot be
refused, and is undone by tapping another.

Two simplicities. *Behaviour*: one thing to do, one thing to choose. Drift, loss, swaps and missed turns happen on the page
all the time and are not shown as settings, because the person need not know them. *Code*: the angle and the picture say
nothing of time. The chooser and the push say how old a value they take, and what they do without it. How late, lost or
badly timed the messages are is said only in the link, the clock map and the estimate, each rule once.

## Before a concept is added

1. **Meaning**: above, for each type, as a value or a function.
2. **Already there**: `scene::Time`, `clocked::{Fixed, Timed, queue, latest, laws}` and the `Part` derive are used as they
   are. `clocked::log` came from here.
3. **Law**: the belief is a homomorphism from the union of sets of readings; the clock map is a meet.
4. **By construction**: no value without its age; no output without its turn; no clock map without a pair.
5. **What goes**: nothing was replaced when the toy came, since no program did this. No list has to be kept right by a
   caller.
6. **Language**: `Move` is the language. It has one interpreter, which the tests and the page share.

## What goes into the library

The state of a set of readings that still come in late is `clocked::log`, and [late-values.md](late-values.md) says what it
means. The rest stays here. The rule is that two programs would otherwise both write it, and each of these pieces has one
user.

| piece | the rule that it states once | why it stays here |
|---|---|---|
| `Reading`, `Moment`, `Age` | nobody has the value without its age | the looper asks where a press belongs, not how old it is; for its microphone, see below |
| `Turn` | a missed turn is a value | the looper's clock can leave out blocks, and `Runner::catch_up` says that already; an empty queue of its microphone is counted |
| `ClockMap` | a time of another clock comes with its error | the looper must give one answer for a moment asked twice, and a new pair here changes the answer; for its microphone, a count is enough |
| `Estimate` | a reading keeps its own clock's time, so a new pair of times places it again | its physics and its two maps are this pole's; its sorted list with the states is `clocked::log` |
| `link` | none: it is the bad weather of the tests | no program wants it |

When a second program reads values that come late from a clock it does not share, `Reading` with `Age`, and `ClockMap`, are
the first to move, because they name nothing of the pole.

### The looper, read again

The files named here are in [fulfilium/flooper](https://github.com/fulfilium/flooper).

**A late press.** One press that is up to a second late leaves the same tape, bit for bit. But the looper does not have law 1:
its state is a function of the list of what was told, and not of the set (`docs/late.md`). `Session::press` lets a decision
stand no earlier than the one before it, so of two presses told in the wrong order, the second stands at the sample of the
first. That is on purpose. A person presses what the picture offers, and the picture is that of the decisions told so far. A
reading of the pole means the same whatever came before it, and a press does not. So `Estimate` would be wrong there.

**A press older than a second.** `lost.forgotten` counts samples, and sometimes more than were lost. An `Age` would say that
the press is too old, and not how much was lost, so it would not mend the count.

**The page's clock and the speaker's** (`crates/flooper/src/heard.rs`). The looper takes a pair at each press. It also keeps
the moments asked in the last second, each with its answer, and reads an older moment off the line between two of them. The
driver's clock may jump back and forward; still a later moment never gets an earlier sample, and a moment asked twice gets one
answer. `ClockMap` promises neither once a new pair has come, and a clock that jumps breaks its bound on the drift. It
would be worse there.

**The microphone's clock and the speaker's** (`crates/flooper-linux/src/device.rs`, `wire.rs`, and `Delivered` in
`crates/flooper/src/sound.rs`). In the Linux program these are two clocks, `Capture` and `Card`, joined by one queue of 2048
samples. The samples carry no time, and no rate is mapped. An empty queue gives a silent sample, which is counted. A full
one drops the sample, which is not counted. In between, the number that wait is a lateness of up to 43 ms that nothing states.
(In the browser one worklet has both ends, so the question does not arise.) What each piece would do there:

| piece | truer | shorter | cost at 48,000 samples a second |
|---|---|---|---|
| `Reading` with `Age` | the lateness is stated, and a dropped sample shows as a gap between two times. The arm `TooOld` has no use: a late sample is still the sound, and the looper wants it | no | with each sample, 24 bytes in place of 4. With each block, one time of 16 bytes, but then the queue holds blocks |
| `Turn` | an empty queue is `Missed`, and not a silence that looks like sound. The tape needs a sample there all the same, so it is folded to silence and counted, as now. A full queue is the writer's loss, and the reader's `Turn` cannot tell it | no | a tag with each sample |
| `ClockMap` | the time of a sample is known on the speaker's clock, with its error. One pair is only as good as the time that a block takes to come; many pairs together can be better | no | one pair with each block, and 16 pairs to intersect at each time that is asked |

No, for all three, because the queue already holds the number that is missing. How many samples wait, when one is taken out, is
exactly how far that one lies behind the newest that has come. What this leaves out is how long ago the newest came, which is
at most one block of the device. So the looper lacks two counts: how many wait, and how many a full queue dropped. Each is one
number at a place that exists.

None of the three would keep the queue from running empty or full. Two clocks that differ by a ten-thousandth move the number
that wait by about five samples a second, so a queue that starts half full reaches an end in about three and a half minutes.
Mending that needs the ratio of the two rates, and `ClockMap` gives times, not a ratio.

The answer would change if the looper had to place what it recorded more closely than one block. Then it would be the second
user of `Reading` and `ClockMap`. It would need one time for each block, a bound on the drift that belongs to the two clocks
(here it is one constant, a four-hundredth, which is far too wide for sound cards), and a way to take a reading's value at any
age, since a late sample is still wanted.

## Who would say what

Conal Elliott: say what a belief means without the word "arrive". Edward Kmett: the pairs are a semilattice and the readings
a set, so reorder freely. Gérard Berry and Paul Caspi: a missed turn is a value of the stream at that tick, and
clocks are types. Alexis King: do not check an age, make the value unreachable without it. Justin Le: one `part` function
for the three parts that speak, and under it the `acting` that the push shares, since it also moves the motor. The Rust
maintainers: enums and private fields, no new trait. Evan Czaplicki: `Steer` should read "if I know the lean, push; if not,
brake".
