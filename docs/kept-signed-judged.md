# A write that the phone keeps and signs, and that a server judges

This note comes before the library's code. The world it speaks of is there: `crates/simulator/tests/worlds/desk.rs`,
with its laws in `crates/simulator/tests/desk.rs`. "What fails today" says which laws do not hold yet.

## The application, as it should read

A desk collects requests, each with an amount. Ada answers each on a phone or a laptop. A yes pays the amount out, and
nothing takes a payment back. No line below exists yet, except the derive.

```rust
#[derive(Parts)]
#[store(Shelf<Desk, Signed, Server>)]
struct State {
    #[place(shared = "desk")]
    asked: Desk,
}

// The page: one line for a press. The row reads `asked`, and `asked.mark(&id)` has the words of a refusal.
Msg::Answers(id, says) => page.write(Update::held("Answered.", [Event::Answers(id, says)])),

// The desk: `seen` is what the writer had read, and `now` is what the desk has taken.
fn judge(event: &Event, seen: &Requests, now: &Requests) -> Result<(), String> {
    let Event::Answers(id, _) = event else {
        return Err("Only the desk asks.".into());
    };
    match (seen.get(id), now.get(id)) {
        (_, None) => Err("There is no such request.".into()),
        (_, Some(now)) if now.closed() => Err("This request was answered before.".into()),
        (Some(seen), Some(now)) if seen.amount == now.amount => Ok(()),
        (_, Some(now)) => Err(format!("The amount is {} now.", now.amount)),
    }
}
```

```ts
// The browser: where the device's key is.
const signs = (bytes: Uint8Array) => crypto.subtle.sign("Ed25519", key.privateKey, bytes)
line.kept(await device.open(`desk-${person}`), { signs })
```

What an application of this kind still writes itself:

- its events, its page, and its server's judgment;
- where the device's key is, and how a person admits a device;
- the record of what the server did outside its store. A payment is asked for under the name of the write, and the
  server reads that record when it begins from a backup.

The last is not in the wanted list. No library can do it, because the record has to be where the payment is.

## What it means

A write is what was said, by whom, when, and over what the person saw. In the Prodrome that is
`Change(genesis, deps, event)`, and its name is a function of these. A proof is a signature of the name, so it covers
`deps`. The rest follows from two questions about names:

```text
has       :  Holder -> Set Name                     it only grows, for one run of the holder
standing  :  Name -> Holder -> Said                 Said = NotYet < Has < Refused words
```

**A write is sealed at the tap, once.** That is true today of both shelves. Its signature is another object, and a
write gains it at any time without another name. So the brief is right that no "decision" waits to become an object, and
that two tabs which see the same write see the same name.

**One correction.** The brief says that a page needs only the *names* of the heads of the thing it answers. Names are
enough to seal: `mk_change` takes any names, and the change has the same bytes as one made from the whole store. They
are not enough to hold it or to send it. A history is a set of objects closed under `deps`. An object whose parent is not
held waits outside it (`Dag::grow`), so it is in no reading, and `Peer::begin` offers only what is in the history. A
husk does not help, because a husk with absent parents waits too. Piece 1 says what to do about it.

**A backup shows the same.** The amount changes from 1 to 2, Ada says yes to 2, and the desk goes back to a backup from
before both. With names alone, Ada's page can send only a write over an object that nobody has. With the objects
beneath, the page sends the change of the amount too, and the desk can judge.

### Where a write stands

No new word is needed for what the holders have. The first line is about the page and not about a holder.

| what a person would say | in the library's terms | in the world |
|---|---|---|
| I can still take it back | the device has it as waiting, and it is in no letter to anybody else | not in the library: piece 4 |
| it is on my phone, it hasn't gone out | `device: Kept::Has`, `others[desk]: NotYet`, no letter out | holds |
| it's on its way | the same, and a letter is out | holds |
| the server doesn't know this phone yet, or is too busy | `other(desk)` is `Reach::Failed(Fault::Refused(words))`, and the write stays `NotYet` | holds |
| the server said no | `Said::Refused { words }` | not said by a signing shelf: piece 0 |
| the server has it | `Said::Has` | holds |

The lines that hold are the test `what_a_person_says_of_an_answer_is_read_off_its_standing`.

## One shelf with choices

The two shelves of today become two settings of one. There are two choices, and each is a type:

```rust
/// Who proves a write: `Session` (its proof is nothing, and the server believes who is signed in) or `Signed`.
pub trait Proves { type Proof; }
/// Who is at the other end: `Server`, which judges, or `People`, who hold and do not judge.
pub struct Shelf<R: Recorded, P: Proves, O: Believes<P>> { /* the objects, a part for each holder, what was refused */ }

impl Believes<Session> for Server {}
impl Believes<Signed> for Server {}
impl Believes<Signed> for People {}
```

| setting | today | user |
|---|---|---|
| `Session, Server` | `shelf::Shelf` | the board, the recipes |
| `Signed, People` | `signed::Shelf` | the talk |
| `Signed, Server` | none | the desk |
| `Session, People` | cannot be written | a name in a letter from another person's program proves nothing |

- **What the page holds is no third choice.** A page that holds a part has a shelf with fewer objects. The set is closed
  under `deps`, so every law of a shelf is true of it.
- **The device is no choice either.** Every shelf in a page has the device as a holder.
- **The map from `Signed` to `Session`** forgets the signatures. The names stay, because a signature is an object beside
  the change. So the letters, the reports and the standings go over unchanged, and an application that starts to sign
  keeps its store.
- **What both share, and is written twice today:** `seal`, `own`, `letters`, `join`, the count of what a holder has, and
  the fold. One copy of each goes.
- **What could stop it:** the letters have different types. `shelf::Shelf` posts `{ letter, readings }` and hears values.
  `signed::Shelf` sends `Root`s and hears `Line`s. I expect one answer, `{ objects, report, refused, values }`, with
  `refused` and `values` in the `Server` setting only. If that type has a part which one setting must always leave
  empty, the two shelves do not fit in one, and the pull request says so.

## The pieces

### 0. A holder that judges what is signed

The brief lists five pieces, and this one comes before them. A judgment is a function of three things:

```text
judge : event -> what its writer saw -> what the server has taken -> Result<(), Words>
```

*What its writer saw* is the fold of the closure of the write's `deps`. The server computes it, so the event does not
repeat the amount, and no page can say that it saw something else than what it signed. This replaces
`Office::judging(fn(&Kind) -> Option<String>)`, which sees the event alone.

A refusal goes back beside the report, as `refused` does today. The device keeps it as it keeps a report, so its words
are there after a reload too. A write over a refused one is refused in the same words, which is `covers::refusals`.

A server that takes nothing from a device it does not know refuses the *letter*. That is a fault of the holder, and no
write is judged. When somebody admits the device, the server writes `KeyAdded` and says so to every page that listens.

**The page trusts its own device's key before the server does.** Otherwise the answers of a new phone would not show on
that phone, and law 1 would fail. The world does it by giving the page its own key as a root. In the library, `own`
should ask for a signature by this device's key and for nothing else.

### 1. A write over a value

The server sends, with each value, the objects beneath the heads of the entities that the value was computed from. For
one entity these are its own stream and the genesis. The page then holds a closed part of the store. `deps_for` gives the
same `deps` as the whole store does, and no function changes.

- **Law:** a page that was told a value writes the byte-identical change that a holder of the whole store writes.
- **What it replaces:** `Sends::Genesis`. A page of the board seals today over its own writes only, so its `deps` say
  that it saw less than it did.
- **What it needs:** in the `Signed` setting each object comes with its proof, the server's own among them.
- **What it costs:** about 300 bytes for each object where a name is 64. An entity with a long stream is expensive, and a
  page gets the text of each object beneath, also one that the person may not read.

**What the Prodrome would have to say, for names alone.** This is an extension, and nothing here works around it:

1. A letter may carry an object whose parents its writer does not hold, if the other holder reported those parents.
2. A report has a second set, `waits`: the names it holds without all their ancestors. Its `tips` still claim everything
   beneath them, so a name in `waits` is never a tip.
3. A holder that is told a name in `waits` and has its parents answers with the name in `both`.

With these a page could hold names in place of long streams. It would give up law 6 for a parent that the server lost.

### 2. The device is a holder of a judged store too

This reopens choice 1 of `docs/shelf-holders.md`. The reason was that the next person to sign in would send the last
person's unsent writes.

- **The device's store is named by the person** in both settings. A page opened for Bo does not open Ada's store, so it
  has none of Ada's writes to send. They go when Ada signs in again.
- **With a key**, a write cannot be sent as another person's at all, whatever store it came from.
- **With no key**, the server believes who is signed in when the letter comes, and not who tapped. Whoever can write to
  the browser's storage can put words in Ada's mouth. That is as true today of whoever can use Ada's session.

What goes: the sentence "Keep this page open until then", except where the device cannot keep.

### 3. The proof comes from outside the program

The key is at the device, so the device is asked. The letter to the device holds a write with no signature, and the
answer brings the signature, which joins as anything does.

```rust
pub enum Key { Here(Secret), Device(PublicKey) }
```

`Here` signs in the step that seals, and `Device` when the answer comes. A server has `Here`, a page has `Device`, and
the talk moves from the first to the second.

The secret signs a second thing today: the report of each letter to a person (`signed::Shelf::letters`), so that nobody
can say in another's name what they hold. A letter to a server needs no such signature, because the session says whose
it is. A letter to a person does. A report changes with each step, so a signature that joined later would always be
behind. The page therefore hands the line an unsigned letter and its reader, and the device signs it as it goes out.
That signature is kept nowhere. Only the setting `Signed, People` has this, so the talk needs it and the desk does not.

- **A write with no proof is not offered.** The letter to `Other` is made from proven writes, whose type
  has the signature. So an offered write without one cannot be written down. This is one line in `letters`.
- **A crash between the two costs nothing.** The next page finds the write at the device with no signature, and its letter
  asks again. Ed25519 gives the same signature each time, so two tabs that ask bring one object.
- **An unsigned write at the device is the person's own.** The device is believed about this, because it has the key.
  Nobody else is.

### 4. Taking back what has no inverse

`Update::held(words, writes)` stands beside `Update::undoable`. The page offers to take the writes back for some seconds,
and until then they are in no letter to `Other`, neither as objects nor under a tip of the report.

Two tabs share the device, so the device decides between them. A waiting write is a root that is marked as waiting. Two
things can happen to it, each in one transaction:

- **It goes out:** a root without the mark takes its place (`Root::instead`).
- **It is taken back:** the root goes.

Whichever comes first wins, and the other finds no waiting root. For that a keep has to fail when what it takes the
place of is gone, and today it does not. A write is in a letter to the server only after the device said that it goes
out. If the device can keep nothing, the page alone has the write, and the page decides.

- **No instant is stored.** The wait is a source of the page that shows the offer. A clock that jumps changes nothing.
- **A hidden page ends the wait at once.** A page that dies without being hidden leaves a waiting root. The next page
  that opens offers to take it back again, for the whole wait.
- **A write that rests on a waiting one waits with it.** Taking back the first takes back both, because the second was
  said over something that was never said. The page offers this in one press.
- **What is seen:** taking back shows at once. If another tab had sent the write in that instant, it comes back on the
  row. The page must not say that a payment was stopped when it was not.

### 5. One store read by several pages

In general: a program with no view holds the store, and its readings are sources of the pages. Today every page has its
own replica. Tabs hear of each other's writes through the device (`device.ts`, `hear`), so none of the eight laws needs
this piece. What it would save is a second fold and a second connection. It changes `Live`, which owns its replica, so it
is a pull request of its own, after the others.

## The laws

Each is a property over any schedule of the world, except where a line says otherwise.

| | law | today |
|---|---|---|
| 1 | the tap takes effect in the page at once | holds |
| 2 | no tap is lost: the server has it, or refused it and says why, or it was taken back, or the device has it | the first and the last hold; **the reason for a refusal does not come** |
| 3 | an answer is acted on at most once | holds |
| 4 | what is signed is what was shown | holds, because the world judges over `deps` by hand |
| 5 | what was taken back in time never reaches the server | **fails** |
| 6 | a server back from an old backup gets the lost writes again | holds |
| 7 | where a write stands never goes backwards for one holder | holds, for one open page; `Refused` is never reached |
| 8 | a page that opens with no network shows what it showed last, and the taps over it | holds |

Law 2 begins when the device says that it has the write. A page that closes before that loses the tap, and no
library can promise more.

### What fails today, with the shortest schedule

Every schedule begins where both devices are admitted, there is a request `rent` over 1, and all pages have read it.

| law | schedule | what happens |
|---|---|---|
| 2 | the phone says yes, the laptop says no | the laptop reads `Has`. The desk refused the answer, and nobody says so. |
| 2 | the amount becomes 2, the phone says yes before it hears of that | the same, on the phone |
| 5 | the phone says yes, the phone takes it back | the desk has the yes and has paid. The undo wrote an inverse, which came after. |

They are tests with `#[should_panic]`, so each goes red when its piece arrives, and then becomes a law of any schedule.

### What the world cannot play yet

- **A reload between a write and its signature.** The page has the secret today, so nothing is between them. It comes
  with piece 3.
- **A page that is hidden during the wait.** The simulator has no move for it. It comes with piece 4.
- **A page that knows a value and not its store.** Every page of the world holds the whole store. It comes with piece 1.

## Law 8 and the chat

I know the row `keepsalone` only by the brief's one sentence about it. For a signing shelf law 8 holds already, because
the device has the store and the page folds it. For a page that is told values it fails, because no value is kept. With
pieces 1 and 2 it holds for the entities that the page was told of. A value over many entities, such as a total, needs its
last value kept beside them. If `keepsalone` is about such values, it is that remainder and not this piece.

## Before a concept is added

**A judgment over what was seen** (piece 0). (1) A function of the event, the past of the write, and the store. (2)
`Office::judging` is it with two arguments missing. (3) Two servers with the same writes in the same order refuse
the same ones. (4) The server computes `seen`, so no page can claim it. (5) The older `judging`. (6) No new language.

**The part beneath a value** (piece 1). (1) The closure of the heads that the value read. (2) `Dag::closure` is it. (3) The
byte-identical change. (4) A part is always closed, so there is no write over an unknown name. (5) `Sends`. (6) None.

**Where the key is** (piece 3). (1) A function from a name to its signature, which answers now or later. (2) The letter to
the device and `join` carry it. (3) `join(signature)` in any order gives the same shelf. (4) Only a proven write has the
type that a letter takes. (5) `Writer::secret`, and the talk's secret in the page. (6) None.

**A waiting root** (piece 4). (1) A write that one holder has and that is offered to no other. (2) `Root::instead` moves
it on; only the mark and the refusal of a late keep are new. (3) Of "goes out" and "taken back" exactly one happens, in
any order of the tabs. (4) `letters` cannot reach a waiting write. (5) The inverse that an application would write for
something that has none, and `Says::Nothing` of the world. (6) None.

**The settings of a shelf.** (1) A product of two choices. (2) The two shelves. (3) The laws of `signed.rs` and `shelf.rs`
in each setting they are about, and that forgetting the proofs commutes with `seal` and `join`. (4) `Session, People`
does not compile. (5) One of the two shelves. (6) None.

## What the person sees

| State | What they see |
|---|---|
| before | the request, its amount, Yes and No |
| just tapped, within 100 ms | the row reads "Yes", with no controls. At the foot: "Answered." and Undo, for ten seconds |
| on its way | nothing more |
| kept on the device, the server out of reach | the row as above. At the foot: "Offline. Your changes are kept here and go when the connection is back." |
| the device could not keep it | at the foot: "Offline. Your changes go when the connection is back. Keep this page open until then." |
| the server does not know the phone | at the foot, its words: "The desk does not know this device yet." The row still reads "Yes" |
| refused | the row shows the request as it is now, and on it the server's words: "The amount is 2 now." Yes and No are there again if it is open |
| done | nothing more |
| undone in time | the row as before the tap |

The person learns one thing, that the tap took. They hear more only when the server says no, or when something is in
the way that they can act on. The waiting, the signature and the letters are not shown.

## Two simplicities

**Behaviour.** A page with a server stops asking the person to keep it open. An undo of a payment is a real one or is not
offered. A refusal is read where the answer was given. One thing becomes harder to explain: an answer goes out up to ten
seconds after the tap.

**Code.** One shelf in place of two, and one judgment that sees what the writer saw. An application of this kind has no
journal, no copy of the store, no table of names, no counter of tries and no lock, because a write has one name from the
tap on and the device's transactions order the tabs. The library gains the two marks: where the key is, and what waits.

## How they would go about it

- **Conal Elliott** says what a tap means before how it is sent, and finds that only `deps` ties it to what was shown.
- **Edward Kmett** takes the shelf as a product of two choices, and the map that forgets proofs as the test that they are
  independent.
- **Alexis King** gives a letter to the server only proven writes, so an unsigned offer is a type error.
- **Mark Miller** asks who is believed about what: the device about what is the person's own, the key about who said it,
  the server about what it did, and nobody about what somebody else saw.
- **Evan Czaplicki** reads the page and finds one line for a press, and no word about sending.
- **Justin Le** wants the settings only if one function is generic in them. `seal`, `own`, `letters` and `join` are.
- **The Rust maintainers** keep the Prodrome's `Peer`, `Report` and `Letter`, and add no wrapper.

## The order of the work

1. This note and the world.
2. Piece 0, with the one shelf: a judge in the `Signed` setting is the setting that is missing. User: the board, whose
   server then judges over what was seen.
3. Piece 3, with the device's key. User: the talk, whose secret leaves the page.
4. Piece 4. User: the talk, where a sent message can then be taken back for some seconds.
5. Piece 2. User: the board, which then keeps unsent writes.
6. Piece 1. User: the board, whose server sends values.
7. Piece 5, if a page needs it.

Each pull request corrects `docs/shelf-holders.md` and `docs/shared-parts-inside.md` where it makes a sentence untrue.

## Choices for the reviewer

1. **Objects beneath a value, not names** (piece 1). This departs from the brief. The alternative is the extension of the
   Prodrome above.
2. **The device decides between going out and being taken back** (piece 4), and no instant is stored.
3. **A page that died during the wait offers to take back again.** The other choice is to send at once.
4. **A write over a waiting one is taken back with it.**
5. **Piece 5 waits.** No law of this world needs it.
