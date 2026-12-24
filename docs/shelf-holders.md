# A shelf and its holders

Design note for row `shelfpeer`. The page with a server (steps 1 to 4 under "Order of the work") is written. The hands,
the device as a holder and the chat are not.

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

**An unknown state is not written as known (King).** The runtime used to break this: `Gap::KeptHere` was computed from
`Reach::Offline`, and the page then said "Your changes are kept on this device", which no device had reported. The line
is now a reading of `with(x)`. `gap::offline(waiting, device)` says "kept on this device" only when the device is among
the holders of every write that waits. Until step 6 no device reports to a page, so the runtime passes an empty set.

## A page that holds a part of the store

A page with a server often holds the genesis and its own writes, and asks for values. Then the server lacks nothing that
the page knows of, but the page lacks most of the store.

- **The server chooses the prints.** `Office::values_only` answers with the report whole and sends of its texts only the
  genesis, which a page needs once. The Prodrome allows a caller to take prints out of a letter, and the report stays true.
- **`both` settles a write.** It names the page's own tips once the server holds them, and the page needs no text for it.
- **What the page lacks does not make it send.** Its letter is a function of what it holds and what it was told. Names it
  does not hold change nothing in it, and a letter that is equal starts no new request.

After the first answer the letter changes once: the write moves from `more`, with its text, to `both`, without. So one
small request with a report and no text follows, as an empty `objects` did before. Then the letter stays equal. The clock's
request goes on as before, because it is the only way a page hears of other people's writes. The law is
`a_page_that_holds_a_part_of_the_store_says_nothing_more_once_its_write_is_there` in
`crates/prosopon-store/tests/shelf.rs`, on a store of 1,000 events.

## What becomes of the parts

| Today | Then |
|---|---|
| `own`, a map filled by `seal`, lost at reload | a reading: the events my hand wrote. For a named hand, those with my actor. For a signing hand, those my root key proves. |
| `frontier`, one set raised by the server's heads and by its values' heads | the tips of `R(server)`, computed. A value's heads no longer settle a write. |
| the outbox, own writes not under the frontier | the letter: what the holder's last report lacks, less what it refused |
| `heads` in an answer | a report |
| `Object { hash, text, refused }` | a text. The refusals are a map from name to words beside the letter. |
| `Gap::{Going, KeptHere, Refused}` | `Gap::{Going, Refused}`. Being offline is `Reach`, and `KnownPart::mark` reads both. |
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

**`Recorded` has the way back.** `own` as a reading needs the event out of the stored form, which is `Recorded::event`. The
law is `event(print(e)) = e`, and it is tested for `Records`.

**`exchange` does not repeat an answer.** The Prodrome asks its caller never to send a letter equal to the last one it
sent, because two programs would answer each other without end. What a program sent last is a fact about its transport, so
the shelf remembers it and no application has to. An answer is held back only when it is equal to the last letter, and it
then goes at the next tick of the clock. There is no other case. If the other program lost its store, or if there is
something new for it, the letter is different and goes at once. If the letter is equal, the other program misses only the
words "I heard you". Two tests: a program that starts twice with nothing new gets its answer at the next tick, and two
programs that share nothing send at most one letter for each tick.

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

**One gap in the Prodrome.** `Peer` holds `R(h)` and does not give it out. An accessor for it is being written there, and
step 6 waits for it. The shelf does not keep a second copy of the reports: `unkept()` is the texts and reports the shelf
has, less those the device has reported.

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

**Behaviour.** The person has no new state to know. One sentence changed, from a promise the page did not keep to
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

Each commit builds and passes its tests.

The first pull request:

1. `Recorded` reads back what it prints, and `own` becomes a reading.
2. Names are computed from texts; `Object` loses its name and its refusal.
3. The shelf holds a `Peer` for the server; `frontier` becomes a reading. `Syncing`, `Office` and `sources.ts` send
   letters.
4. `Gap::KeptHere` goes, and the offline line is chosen by `gap::offline`.

The second:

5. `Hand`, with `Named` and `Signing`; `Folded` knows the writer; `exchange`, with its two tests.
6. The device as a holder: `Facts`, `kept`, `unkept`, on the Prodrome that gives a `Peer`'s names out.
7. The chat on the shelf in a branch of a clone, its laws and its browser scene run, and its diff in the pull request.
   The recipe box and the example run too.

It worked if the chat then has no set of names of its own, no comparison of letters, and no file that writes to the
browser's storage.
