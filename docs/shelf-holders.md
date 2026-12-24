# A shelf and its holders

Design note for row `shelfpeer`. No code in `crates/` is written yet. The idea was tried in a scratch copy of the
[chat](https://github.com/fulfilium/lalia); "What the trial showed" has the numbers.

## The question

Is a shelf one store with a set of holders, where a server, another person and this device's storage are each a holder
with its own report?

**Yes, for holding.** "Kept on this device", "the server has it" and "the other person has it" are one question asked of
three holders, and nobody writes the answer down.

Two things are different, and stay so:

- **A refusal is not about holding.** The server's words about a write are a judgment. A server can hold a write and
  refuse it.
- **The device is not written to by letter.** It gets things with `Effect::Keep` and reports with `Keeping::Kept`. It is
  a holder when we ask who has a write, and no correspondent when we ask whom to tell.

## What it means

A shelf is a set of objects `S` and, for each holder `h`, the set of names `h` has ever reported, `R(h)`.

```text
has(h, x)  =  x is in R(h), or something in R(h) rests on x
with(x)    =  { h | has(h, x) }
```

`with(x)` is where a write stands. It is a set of holders and not a rung on a ladder: the other person can have a message
that this device could not keep.

**The algebra (Kmett).** `S` joins by union. `R` is a map from holders into sets, joined holder by holder, so it is a
join too, and `with(x)` only grows. Opening from the device, hearing another tab and hearing a letter are the same join.
The order does not matter and a repeat adds nothing.

**The last report is not part of the join.** It replaces the one before and may shrink, because a holder can lose its
store. It decides only what to send. `R` decides only what to say. So when a server loses its store, the page sends the
write again, and a message that has arrived does not stop having arrived.

**"Settled" (Elliott)** has no meaning alone. It is `has(h, x)` for a named `h`. In a page with a server, `h` is the
server. In the chat there is no server, and the word "arrived" is `has(them, x)`.

**Who is believed about what (Miller).**

| Who speaks | Believed about | Not believed about |
|---|---|---|
| the device | what it was holding when it said `Kept`, or handed over at opening | whether the browser has cleared it since |
| the server | what it holds, what it refuses, the values it computes and the heads it read them at | the name of a text |
| the other person | what their own program holds, in a report they signed for me | what anyone else holds, or who wrote an event |
| a stranger | nothing: they are answered and forgotten | |

A shelf is made with the others it believes. In a signed store the holder's name is the key that signs its reports, so a
report cannot be credited to the wrong holder. Nobody is believed about the name of a text: the shelf computes it, and
drops a text that is no object without dropping the ones beside it.

**An unknown state is not written as known (King).** The runtime breaks this today. `Gap::KeptHere` is computed from
`Reach::Offline`, and the page then says "Your changes are kept on this device". No device reported that. Only
`web/src/prosopon/device.ts` writes to the browser's storage, and only the recipe box's office asks it to; the example
page keeps nothing, so a reload loses what the line says is kept.

## What becomes of the parts

| Today | Then |
|---|---|
| `own`, a map filled by `seal`, lost at reload | a reading: the events my hand wrote. For a named hand, those with my actor. For a signing hand, those my root key proves. |
| `frontier`, one set raised by the server's heads and by its values' heads | the tips of `R(server)`, computed. A value's heads no longer settle a write. |
| the outbox, own writes not under the frontier | the letter: what the holder's last report lacks, less what it refused |
| `heads` in an answer | a report |
| `Object { hash, text, refused }` | a text. The refusals are a map from name to words beside the letter. |
| `Gap::{Going, KeptHere, Refused}` | `Gap::{Going, Refused}`. Being offline is `Reach`, one fact of the page. |
| `Syncing::Send { objects, readings }` | `Syncing::Send { letter, readings }`, and the letter says what this side holds |

`under` and `descends` stay. They ask about the heads a value was computed at, which has nothing to do with holders.

**Own writes from another device.** With a named hand, a write I made on my phone is also "mine" on my laptop. It gets no
gap there, because it can only have come through the server, which therefore has it. Undo will see it as a later write of
mine, which it is.

## The types

```rust
/// Who can have an object besides this program.
pub enum Holder<P> { Device, Other(P) }

/// What a shelf knows. It only grows, and it is all that a device has to keep.
pub struct Facts<P> { texts: BTreeMap<Hash, String>, reports: BTreeSet<(P, Hash)> }

/// Who writes here, and so who the others are and how they are believed.
pub trait Hand { type Other: Ord + Clone; /* seal an event; which events are mine */ }
pub struct Named { actor: String }     // Other = Server. A write is one object.
pub struct Signing { secret: Secret }  // Other = PublicKey. A write is the event and my signature on it.

pub struct Shelf<R: Recorded, H: Hand> { /* the Dag, a Peer for each other, the device's report */ }
```

`Hand` is a trait and not a sum, so that an unsigned server beside signed writes, or a key beside named ones, has no type.

What a shelf answers: `seal(event, at)`, `join(facts)`, `kept(facts)`, `unkept() -> Facts`, `letter(&other)`,
`by(whose) -> writes`, each write with its event and its holders. A signing shelf also has
`exchange(letters) -> letters`. A write of two objects is had by a holder when the holder has the signature, which rests
on the event.

**A reading knows whose words it reads.** `Folded::read` gets the events with their writer: an actor in a named store, a
root key in a signed one. Each key is read alone, because with two in one list each could speak for the other.

**`Recorded` gains the way back.** `own` as a reading needs the event out of the stored form. The law is
`read(print(e)) = e`, and it is tested for `Records`.

**`exchange` does not repeat an answer.** The Prodrome asks its caller never to send a letter equal to the last one it
sent. The trial forgot this once, and two programs answered each other until the stack overflowed. So the shelf remembers
its last answer to each holder and no application has to. A report that names nothing in common starts a new run and
clears that memory; otherwise a program that reloads would be met with silence.

## Before a concept is added

**`Holder` and the map of reports.** (1) Meaning: a function from holders to sets of names. (2) Already there: the
Prodrome's `Peer` is one entry of it; the shelf adds the map and the device. (3) Law: `with(x)` is monotone under every
join, and joining the same facts twice is joining them once. (4) By construction: no function sets a mark. (5) What goes:
`frontier`, `Gap::KeptHere`, and the chat's three sets.

**`Facts`.** (1) A pair of sets, the durable part of a shelf. (2) `prosopon::kept` already holds a set of byte strings
that only grows, so facts are kept there one thing each. (3) `join(a); join(b) = join(a ∪ b)`. (4) What to keep is
`unkept()`, a difference, so no caller threads a list of news. If a `Keep` fails, the next one asks for the same facts
again. (5) The chat's `News`, and most of its `web/page/device.ts`.

**`Hand`.** (1) How an event becomes objects, and which objects are mine. (2) Not there: `Shelf` holds an actor's name,
which cannot sign. (3) What a hand seals, that hand reads as its own. (4) See above. (5) The `own` map and `actor`.

**One gap in the Prodrome.** `Peer` holds `R(h)` and does not give it out, so the shelf has to keep a second copy for the
device. One accessor there would remove it. That is a change for the Prodrome's own repository, so this row does not wait
for it.

## What the trial showed

The shelf was written in a scratch copy of the chat, on the Prodrome at `861b2f45`, and `Talk` was moved onto it: its
sets and its exchange were deleted.

- All 40 of the chat's tests pass (`cargo test`: 15 of the meeting, 12 of the page, 13 of the talk), as they do before
  the change. The tests' helper functions were adapted to the new signatures.
- Lines, with `wc -l`:

| | Before | After |
|---|---|---|
| `talk.rs` and `letter.rs` | 548 | 349 |
| the chat's `src/` without the shelf | 2263 | 2075 |
| the shelf, which would live here | | 265 |

The two files that held the exchange lose 36%. The whole chat loses 8%, since the rest of it is the meeting and the
screens. **That is not yet "much shorter".** The part not tried is the device: the chat's own `web/page/device.ts`
(68 lines) and the messages that serve it can go when it uses `Effect::Keep` and `Sub::Device` from #112. The proof in
the pull request will include that.

Not tried: the browser scene of the chat, a page with a server, `Named`, and `Recorded`'s way back. The trial's shelf also
uses `expect` where the Prodrome returns an error for a broken store; the real one returns that error.

## What the person sees

A page with a server:

| State | What they see |
|---|---|
| before | the row and its press |
| just tapped | the row is changed at once |
| on its way | nothing more. After 10 seconds, on the row: "Not saved yet. Still trying." |
| the server out of reach | one line at the foot: "Offline. Your changes go when the connection is back. Keep this page open until then." |
| refused | the server's words, on the row |
| done | nothing more |
| undone | as today: the undo is a write, and takes at once |

The chat. Its screen and words do not change:

| State | What they see |
|---|---|
| before | the draft and the send button |
| just sent, and on its way | the message stands in the talk: "You · Thu 24 Dec, 14:02" |
| kept on the device, out of reach | the same row, and the line "No connection. What you write is kept here and goes when it is back." beside "Try now" |
| the device could not keep it | "This phone could not keep that. Free some space, or it is gone when you close this page." |
| refused | cannot happen: the other program holds or does not hold, and does not judge |
| done | "You · Thu 24 Dec, 14:02 · arrived" |
| undone | a sent message cannot be taken back, as today |

## Two simplicities

**Behaviour.** The person has no new state to know. One sentence changes, from a promise the page did not keep to
something they can act on. After a reload, a write that the device kept is still theirs and still says whether it
arrived.

**Code.** One question replaces four pieces (`own`, `frontier`, the outbox and `KeptHere`), and the chat's exchange goes.
What grows is the shelf: it gains the map of holders and a second kind of hand.

## How they would go about it

- **Conal Elliott** writes `with(x)` first, and finds that "settled" needs a holder.
- **Edward Kmett** sees a product of joins, and takes the last report out of it because it can shrink.
- **Mark Miller** makes the signing key the holder's name, and gives a stranger an answer but no belief.
- **Alexis King** deletes `KeptHere`, and computes names from texts instead of accepting them.
- **Justin Le** pairs the hand with its kind of holder in one trait.
- **The Rust maintainers** keep `letter` and `exchange` the Prodrome's own types, with no wrapper here.

## Choices for the reviewer

1. **A page with a server does not start to keep its unsent writes in this change.** The line says so honestly instead.
   Keeping them raises a question of its own: with a named hand, the next person to sign in to the same browser would send
   the last person's unsent writes. The shelf has everything such a change needs.
2. **The letter offers everything the server lacks**, also other people's writes, so that a server that lost its store
   gets it back. A server that must not take another person's writes from this page judges the actor of each object. It has
   to do that today too, because a page can post anything.
3. **A server and a person are not two kinds of `Holder`.** Both are `Other`; the hand says how they are believed.

## Order of the work

After the answer to this note, and on the Prodrome at `861b2f45` (#118). Each commit builds and passes its tests.

1. `Recorded` reads back what it prints, and `own` becomes a reading.
2. Names are computed from texts; `Object` loses its name and its refusal.
3. The shelf holds a `Peer` for each other; `frontier` becomes a reading. `Syncing`, `Office` and `sources.ts` send
   letters.
4. `Gap::KeptHere` goes, and the offline line changes, with pictures at phone width before and after.
5. `Hand`, with `Named` and `Signing`; `Folded` knows the writer; `exchange`.
6. The device as a holder: `Facts`, `kept`, `unkept`.
7. The chat on the shelf in a branch of a clone, its laws and its browser scene run, and its diff in the pull request.
   The recipe box and the example run too.
8. `docs/one-machine.md`, `docs/components.md`, `docs/DESIGN.md`, `README.md` and `changelog.d/`.
