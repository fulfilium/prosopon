# A shelf and its holders

All of this is written. One shelf holds a store,
`prosopon_store::shelf::Shelf<R, P, O>`. `P` says who proves a write, and `O` who is at the other end: a server that
judges, or people who do not. `docs/kept-signed-judged.md` has the reasons. Below, "a page with a server" is the setting
`Session, Server`, and "a signing shelf" is `Signed, People`. "What a page reads of a shelf", at the end, says what the
settings share.

## The question

Is a shelf one store with a set of holders, where a server, another person and this device's storage are each a holder
with its own report?

**Yes, for holding.** "Kept on this device", "the server has it" and "the other person has it" are one question asked of
three holders, and nobody writes the answer down.

Two things are different, and stay so:

- **A refusal is not about holding.** The server's words about a write are a judgment. A server can hold a write and
  refuse it. A page reads one answer for each holder, `Said`, and in it a refusal is above having.
- **The device reports by keeping.** A letter to it is the things to keep, and its answer is that it kept them. It has
  the person's key and signs what the page asks it to, and it says nothing by itself.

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

**What to send is a join too, for each run.** A run is one life of a program, and its reports add up in any order
(`Peer::hear`). A holder that loses its store is a new run from then on, and may report less. What the living runs
reported decides only what to send. `R` decides only what to say. So when a server loses its store, the page sends the
write again, and a message that has arrived does not stop having arrived.

**"Settled" (Elliott)** has no meaning alone. It is `has(h, x)` for a named `h`. In a page with a server, `h` is the
server. In the chat there is no server, and the word "arrived" is `has(them, x)`.

**Who is believed about what (Miller).**

| Who speaks | Believed about | Not believed about |
|---|---|---|
| the device | what it was holding when it said `Kept`, or handed over at opening, and that a write it brings with no signature is the person's own | whether the browser has cleared it since |
| the server | what it holds, what it refuses, the values it computes and the heads it read them at | the name of a text |
| the other person | what their own program holds, in a report they signed for me | what anyone else holds, or who wrote an event |
| a stranger | nothing: they are answered and forgotten | |

A shelf is made with the others it believes. In a signed store the holder's name is the key that signs its reports, so a
report cannot be credited to the wrong holder. Nobody is believed about the name of a text: the shelf computes it, and
drops a text that is no object without dropping the ones beside it.

**An unknown state is not written as known (King).** The runtime used to break this: `Gap::KeptHere` was computed from
`Network::Offline`, and the page then said "Your changes are kept on this device", which no device had reported. The
line is now a reading of `with(x)`. `gap::offline(waiting, device)` says "kept on this device" only when the device is
among the holders of every write that waits. The device is a holder in each setting.

## A page that holds a part of the store

A page of a holder that computes its values holds its own writes and the things that it is shown. Then the server lacks nothing that
the page knows of, but the page lacks most of the store.

- **The page says what it needs** (`Needs`), and the server chooses the prints by that. It answers with the report whole
  and sends of its texts the streams of the things that the page is shown (piece 1 of `docs/kept-signed-judged.md`). The
  Prodrome allows a caller to take prints out of a letter, and the report stays true.
- **`both` settles a write.** It names the page's own tips once the server holds them, and the page needs no text for
  it.
- **Every letter between the two begins.** A request has one reply, so the store replies with a `Peer` that it makes for
  that request. It remembers nothing of the page, and there is nothing that it could hold back.
- **What the page lacks does not make it send.** Its letter is a function of what it holds and what it was told. Names
  it does not hold change nothing in it, and a letter that is equal starts no new request.

After the first answer the letter changes once: the write moves from `more`, with its text, to `both`, without. So one
small request with a report and no text follows, as an empty `objects` did before. Then the letter stays equal. The
clock's request goes on as before, because it is the only way a page hears of other people's writes. The law is
`a_page_gives_its_write_once` in `crates/prosopon-store/tests/reads.rs`.

## What becomes of the parts

| Today | Then |
|---|---|
| `own`, a map filled by `seal`, lost at reload | a reading: the events I wrote. In a page with a server, those with my actor. In a signing shelf, those my root key proves. |
| `frontier`, one set raised by the server's heads and by its values' heads | the tips of `R(server)`, computed. A value's heads no longer settle a write. |
| the outbox, own writes not under the frontier | the letter: what the holder's last report lacks, less what it refused |
| `heads` in an answer | a report |
| `Object { hash, text, refused }` | a text. The refusals are a map from name to words beside the letter. |
| `Gap::{Going, KeptHere, Refused}` | `Standing`, which says it for each holder. Being offline is `Network`, and `KnownPart::mark` reads both. |
| `Syncing::Send { objects, readings }` | `Syncing::Send { letter, needs }`, and the letter says what this side holds. A holder that refused it is told `Listen` |

`under` and `descends` stay. They ask about the heads a value was computed at, which has nothing to do with holders.

**Own writes from another device.** In a page with a server, a write I made on my phone is also "mine" on my laptop.
It gets no gap there, because it can only have come through the server, which therefore has it. Undo will see it as a
later write of mine, which it is.

## The types

```rust
/// Who can have an object besides this program: this device, or another by its name (`viewtree::state`).
pub enum Holder { Device, Other(String) }

/// An event that a trusted key proves.
pub struct Write<'a, E> { pub name: Hash, pub event: &'a E }

/// The store that one genesis begins, as the holder of one key has it.
pub struct Shelf<R: Recorded, P: Proves, O> { /* the writer, what it holds with its proofs, the device's part, what the other end has */ }
```

What a signing shelf answers:

| To write and read | `seal(event, at, over)`, `own()`, `by(root)`, `latest(root)` |
|---|---|
| For the holders, the device among them | `letters()`, `join(holder, line)` |

A write is two objects, the event and the signature on it. A holder has the write when what the holder has proves it:
the event, a signature on it, and the key that made the signature. So `own()` asks the same question of each holder
that `by` asks of this program.

**What a write is made over.** `over` is `Screen(saw)` or `Named(heads)`. `saw` is the heads that the screen stood at. A page that folds its store stands at all it
holds; a value that a server computed stands at the heads that the server gave with it, and the page can hold texts that
are newer. The write rests on the history of `saw` and on the person's own writes that nobody refused, because the page
shows those over the value. What such a write rests on comes with it, also when this screen does not show it yet: the
person saw it when they made the write, on another device or before the server was restored. A page is seen as a whole:
if one of its parts folds the store, a write rests on all that the store holds. `Live` keeps `saw`, so the author of a page names no heads for what the screen shows.

A row that was drawn elsewhere, such as one a server drew, is answered over the heads it was drawn from, and the page's
own store can be ahead of them. `Update::made_over(heads)` says so for every write of an update: each is made over the
history of `heads` and of the person's own writes, and over nothing else that is held. Its parents are, as for every
write, those of that history about the same thing. A shelf that does not hold one of the heads writes nothing and says
why, on a page that holds the whole store and on one that holds a part of it. So the heads to name are the last writes
about what the row shows, which a page that shows the row holds. What an Undo writes is made over the screen, because
the person sees the screen when they press it. A write made over the screen of a page that holds a part of the store is
made over what it holds of the screen's heads.

**One of the page's own writes over another.** `seal` rests a change on exactly what SPEC §3 says, which is never a
signature. So the signature of a change that was replaced stays a tip, and a report names every tip. A shelf with more
than 32 tips writes a snapshot over them, and its report stays short.

**The order of a person's writes** is causal, and by their own instants where neither rests on the other. Causal order
alone is not enough: a second try does not rest on the write that the server refused, and still it is the later one.

**A reading knows whose words it reads.** `by(root)` gives the events that one root key proves. Each key is read alone,
because with two in one list each could speak for the other. `Keys` has the keys that a shelf reads under, because the
shelf keeps a proof for each. For another key there is nothing to read.

**`Recorded` has the way back.** `own` as a reading needs the event out of the stored form, which is
`Recorded::event`. The law is `event(print(e)) = e`, and it is tested for `Records`.

**A letter says whether it begins or answers.** The first letter after a line opens begins, and those after it answer. The
shelf computes each with the Prodrome's `Peer::begin`, and turns one that follows into an answer. It counts what the line
took since the other program last began, and sends again what was taken before that. So a message that was lost goes when
either of the two connects again. A program that the shelf does not list is forgotten when its line opens again, and then
the message goes with the next letter that comes from there. Each letter that follows says a new name or brings a new
object, so the letters end. The laws of the Prodrome are 279 to 281, and 285 says that the order in which letters arrive
does not matter.

**A letter that has no room for everything can still be read.** The keys go first, and each signature goes next to its
object. A change does not rest on the key that proves it, so in the order of the names alone a first letter could bring
many changes and no key, and the reader could show none of them. The report of a letter that was cut also names the
tips of what it carries. The reader reports them back, and the next letter goes on from there. Without them, two programs
that had a long history from a third would send each other the same first prints for ever:
`two_that_share_a_long_history_through_a_third_get_everything` in `crates/prosopon-store/tests/signed.rs`.

## Before a concept is added

**`Holder` and the map of reports.** (1) Meaning: a function from holders to sets of names. (2) Already there: the
Prodrome's `Peer` is one entry of it; the shelf adds the map and the device. (3) Law: `with(x)` is monotone under
every join, and joining the same facts twice is joining them once. (4) By construction: no function sets a mark. (5)
What goes: `frontier`, `Gap::KeptHere`, and the chat's three sets.

**What the device keeps**, a set of `prosopon::kept::Thing`s. (1) A pair of sets, the durable part of a shelf. (2)
`prosopon::kept` already holds a set of byte strings, which only grows for a program that replaces nothing. An object
is its print there, and a report is `has`, a key and names, so no new type is needed. (3) `join(a); join(b) = join(a ∪ b)`. (4) What to keep is
the letter to the device, a difference, so no caller threads a list of news. If a `Keep` fails, the next one asks for the same facts
again. (5) The chat's `News`, and its `web/page/device.ts`.

**A part**, some of the objects of the shelf with their proof under each root. (1) A part is the value
`(objects, proofs)`, where `proofs` has `Proof::of(objects)` under each root, so it is a function of the objects and
the roots. The shelf has one for what it holds, one for the device and one for each other program. (2) The Prodrome
has `Dag::grow` and `Proof::grow`, and a part is the two together. (3) After any order of arrivals, a kept proof is
the proof of all the objects of its part. That a grown proof is the proof of the whole is law 276 of the Prodrome, and
that the shelf uses it rightly is `a_grown_shelf_reads_as_one_made_from_all_it_has` in
`crates/prosopon-store/tests/signed.rs`. (4) A proof changes only through its part's `grow`. That each part has the objects it should is
up to the shelf's `follow`, which each of its methods that adds objects or names calls. (5) The proofs that `by` and
`latest` made at each call, and the copy of each holder's objects that `by` made with them.

**No second copy of the reports.** The Prodrome's `Peer` holds `R(h)` and gives it out with `names`. The letter to the device is the
texts and reports the shelf has, less those the device has reported.

## What the person sees

A page with a server:

| State | What they see |
|---|---|
| before | the row and its press |
| just tapped | the row is changed at once |
| on its way | nothing more. After 10 seconds in which neither the device nor the server has it, on the row: "Not saved yet. Still trying." |
| the server out of reach | one line at the foot: "Offline. Your changes are kept on this device and go when the connection is back." |
| the server out of reach, and the device has not kept them all | the same line ends in "go when the connection is back. Keep this page open until then." |
| the device keeps nothing | one line at the foot, until the server has the changes: "Not kept: this device has no room left." |
| the server refuses all that is sent | its words, on one line at the foot, until it answers |
| refused | the server's words, on the row |
| done | nothing more |
| undone | as today: the undo is a write, and takes at once |

The chat. Its screen does not change. One sentence is new, for a message that the device does not have:

| State | What they see |
|---|---|
| before | the draft and the send button |
| just sent, and on its way | the message stands in the talk: "You · Thu 24 Dec, 14:02" |
| kept on the device, out of reach | the same row, and the line "No connection. What you write is kept here and goes when it is back." beside "Try now" |
| the device could not keep it, and out of reach | the same row, and the line "No connection. What you wrote goes when it is back. Keep this page open until then." beside "Try now" |
| the device could not keep it | "Not kept: this device has no room left.", until the other person has it |
| refused | cannot happen: the other program holds or does not hold, and does not judge |
| done | "You · Thu 24 Dec, 14:02 · arrived" |
| undone | a sent message cannot be taken back, as today |

## Two simplicities

**Behaviour.** The person has no new state to know. One sentence changed, from a promise the page did not keep to
something they can act on. After a reload, a write that the device kept is still theirs and still says whether it
arrived.

**Code.** One question replaces four pieces (`own`, `frontier`, the outbox and `KeptHere`), and the chat's exchange
goes. The board keeps no objects, no reports and no letters by hand. What grows is the library: it gains a signing
shelf.

## How they would go about it

- **Conal Elliott** writes `with(x)` first, and finds that "settled" needs a holder.
- **Edward Kmett** sees a product of joins, and takes the last report out of it because it can shrink.
- **Mark Miller** makes the signing key the holder's name, and gives a stranger an answer but no belief.
- **Alexis King** deletes `KeptHere`, and computes names from texts instead of accepting them.
- **Justin Le** wants a setting only where a function is generic in it: `seal`, `own`, `letters` and `join` are.
- **The Rust maintainers** keep `Peer`, `Report` and `Letter` the Prodrome's own types, with no wrapper here.

## Choices for the reviewer

1. **A page with a server keeps its unsent writes on the device**, as a signing one does. Where a write carries a name
   and no signature, the next person to sign in to the same browser could send the last person's unsent writes. So the
   device's store is one person's, and the host names it (`device.open`). This was not so at first;
   `docs/kept-signed-judged.md`, piece 2, says why it changed.
2. **The letter offers everything the server lacks**, also other people's writes, so that a server that lost its store
   gets it back. A server that must not take another person's writes from this page judges the actor of each object.
   It has to do that today too, because a page can post anything.
3. **A server and a person are not two kinds in one `Holder`.** Both are `Other`, with a name that the shelf gives:
   the page asks each the same question. Whether a holder judges is the shelf's to know.
4. **The chat keeps its own sentence for being offline.** The library's speaks of changes and is there only while a
   write waits. The chat's speaks of messages, and tells a person before they write that it will wait. It says "kept
   here" by the library's rule: only when the device has reported everything.

## Where the code departs from the first note

- **The first note's `Hand` is `Proves`.** For a time there were two shelves, because the two letters differ. The letter
  and the answer now belong to the setting (`Believes`), and the rest is written once.
- **No `Facts`.** What a device keeps already has a type, `prosopon::kept::Thing`.
- **The board moved too.** It kept signed events by hand. It now states its schema, its keys and its drafts.

## What the chat showed

The chat (https://github.com/fulfilium/lalia) on this shelf has no set of names of its own, no comparison of letters and
no file that writes to the browser's storage. The parts that were the exchange and the device (`talk.rs`, `letter.rs`,
`flags.rs`, `mail.ts` and `device.ts`) went from 643 lines of source to 420. The whole went down by 150: `app.rs` and
`meeting.rs` grew by 56, because a page now follows another page of the same person without loading itself again.

Reading a talk of 1,000 messages took long enough on a slow phone to be felt: the section below has the figures, and
the shelf now keeps its proofs.

## What one more message costs

Does a person feel that a letter with one message makes a long talk read everything
again? The bar: at 1,000 messages, `by` takes more than 100 ms, in which the page answers no press. It took 292 ms, so
the shelf now keeps its proofs.

Measured from a press that takes the next letter to the frame that shows its message (`total`), in `prosopon-talk`, in
headless Chromium with the processor slowed by 6, 390×844, the `wasm-release` build, on a 4-core cloud container, 20
letters for each length. Milliseconds, median / worst. Ada and Bo take turns in the talk. The page writes and signs it
before the first press, with the objects that `seal` writes but without `seal`'s read of the talk, and the two shelves
exchange letters until neither owes one.

| Messages | | `total` | `exchange` and `kept` | `by` |
|---|---|---|---|---|
| 200 | before | 148 / 210 | 12 / 16 | 57 / 67 |
| 200 | after | 92 / 142 | 17 / 20 | 2 / 3 |
| 1,000 | before | 602 / 817 | 38 / 46 | 292 / 443 |
| 1,000 | after | 307 / 350 | 46 / 50 | 7 / 8 |
| 5,000 | before | 3,060 / 4,096 | 245 / 336 | 1,574 / 2,412 |
| 5,000 | after | 1,529 / 1,767 | 267 / 305 | 36 / 40 |

The rest of `total` is outside both spans; it was not split, and the page draws every message again in it. `exchange`
now does the growing, and costs a little more. "Before" is commit `c9eb354` with `master` at `60c2929` merged in, and "after" is the shelf of pull request 162.
The command, for both:

`PROSOPON_E2E_WAIT_MS=200000 nix develop -c scripts/web-test.sh web/e2e/talk-measure.ts`

Each holder's part is a second copy of the objects that the holder has. What that takes in memory is not measured,
and neither is the time to load a talk.

## Order of the work

Each commit builds and passes its tests.

The first pull request:

1. `Recorded` reads back what it prints, and `own` becomes a reading.
2. Names are computed from texts; `Object` loses its name and its refusal.
3. The shelf holds a `Peer` for the server; `frontier` becomes a reading. `Syncing`, `Office` and `sources.ts` send
   letters.
4. `Gap::KeptHere` goes, and the offline line is chosen by `gap::offline`.

The second:

5. The signing shelf: `seal`, `by`, `exchange`, with its two tests.
6. The device as a holder: `join`, `kept`, `unkept`, on the Prodrome that gives a `Peer`'s names out.
7. The board on the signing shelf.
8. The chat on the shelf in a branch of a clone, its laws and its browser scene run, and its diff in the pull request.
   The recipe box and the example run too.

The test was that the chat then has no set of names of its own, no comparison of letters, and no file that writes to the
browser's storage.

## What a page reads of a shelf

The runtime of a page (`viewtree::page`) reads any store through the trait `viewtree::replica::Store`. A page reads the
same thing in each setting, a write's standing:

```text
has       :  Holder -> Set Event
standing  :  Event  -> Holder -> Said        Said = Waits < NotYet < Has < Refused, and of the device Kept = NotYet < Has
```

`Waits` says that the write can still be taken back, so the holder was not told of it (`Update::held`). `Standing` is the second function at one write. `kept`, `saved`, `arrived`, `refused` and `settled` are readings of it,
and no page writes one down. The answers of a holder join to the greater, so the order in which they come, and one that
comes twice, change nothing.

A store gives a letter for each holder (`letters`) and takes what a holder said (`join`). The runtime keeps one source
for each holder, and starts it again when its letter changes. So a page never sends, keeps or repeats anything.

| | `Session, Server` | `Signed, People` |
|---|---|---|
| holders besides this program | the device and the server | the device, and each person whose reports the shelf believes |
| a letter | for the device the things it has not kept, for the server what its last report lacks | for the device the things it has not kept, for a person letters of the Prodrome |
| an answer | of the device `prosopon::Line`, and of the server its letter and what it refused | `prosopon::Line`: the line opened, brought things, or took things |
| who refuses | the server | nobody |

`Signed, Server` is the first column, and its device signs each write as well.

What this replaced: `taken`, `said`, `Stands` and `Gap`, which were `Standing` for one judge; and in a program of two
people, its own code for what to keep, what to post, and what the relay answered. On the page's side of the browser,
`sources.holders` gives each holder what serves it: `sources.store` for a server of record, `line.kept` for the device
(`line.signed` where the device signs),
and `line.of` for a person behind a relay, whose `Carrier` says how a thing is posted and how one is heard.
