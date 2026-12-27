# A write that the phone keeps and signs, and that a server judges

This note comes before the library's code. The world it speaks of is there: `crates/simulator/tests/worlds/desk.rs`,
with its laws in `crates/simulator/tests/desk.rs`. "What fails today" says which laws do not hold yet.

## The application, as it should read

A desk collects requests, each with an amount. Ada answers each on a phone or a laptop. A yes pays the amount out, and
nothing takes a payment back. What does not exist yet: the choices in `Shelf<…>`, `Update::held`, a judge of three
arguments, and `signs`.

```rust
#[derive(Parts)]
#[store(Shelf<Desk, Signed, Server>)]
struct State {
    #[place(shared = "desk")]
    asked: Desk,
}

// The page: one line for a press. The row reads `asked`, and `asked.mark(&id, now)` has the words of a refusal.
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
- the record of what the server did outside its store: which request was paid, and by which write. A server that begins
  from a backup reads this record before it judges. A write that is in the record is taken without a judgment, and every
  other answer to that request finds it closed. The name of the write alone would not do. After a backup from before the
  phone's yes, a yes of the laptop could come first, and the request would be paid twice.

The last is not in the wanted list. No library can do it, because the record has to be where the payment is.

## What it means

A write is what was said, by whom, when, and over what the person saw. In the Prodrome that is
`Change(genesis, deps, event)`, and its name is a function of these. A proof is a signature of the name, so it covers
`deps`. The rest follows from two questions about names:

```text
has       :  Holder -> Set Name                     it only grows, for one run of the holder
standing  :  Name -> Holder -> Said                 Said = NotYet < Has < Refused words
```

A write that can still be taken back (piece 4) is the one thing that a page and its device can lose from `has`.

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
| it is on my phone, it hasn't gone out | `device: Kept::Has`, `others[desk]: NotYet`, and `other(desk)` is `Reach::Failed(Fault::Away)` | holds |
| it's on its way | the same, and `other(desk)` is `Reach::Here` | holds |
| the server doesn't know this phone yet | `other(desk)` is `Reach::Failed(Fault::Refused(words))`, and the write stays `NotYet` | holds |
| the server is too busy | the same for a status below 500, such as 429. From 500 on it is `Fault::Away` | not played |
| the server said no | `Said::Refused { words }` | not said by a signing shelf: piece 0 |
| the server has it | `Said::Has` | holds |

The lines that hold are the test `what_a_person_says_of_an_answer_is_read_off_its_standing`. `Said::Has` means that a run
of the server had the write. A server that went back to a backup may lack it until the page's next letter, and the page
goes on saying `Has`.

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
| `Session, Server` | `shelf::Shelf` | the recipes, the example, the shared list |
| `Signed, People` | `signed::Shelf` | the talk, the board |
| `Signed, Server` | none | the desk |
| `Session, People` | cannot be written | a name in a letter from another person's program proves nothing |

- **What the page holds is no third choice.** A page that holds a part has a shelf with fewer objects. The set is closed
  under `deps`, so every law of a shelf is true of it.
- **The device is no choice either.** Every shelf in a page has the device as a holder.
- **The map from `Signed` to `Session`** forgets the signatures. The names stay, because a signature is an object beside
  the change. So the writes and where they stand go over unchanged. A letter loses the signatures, and a report loses
  the tips that are signatures. An application that starts to sign keeps its store, and its page believes the server
  about the older writes (piece 1).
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

*What the server has taken* depends on the order in which writes arrive, so the server records what it refused, with its
words, beside what it took. Without the record this goes wrong: the amount goes from 1 to 2 and back to 1. A yes over 1
is refused at 2, and one tab reads that. A tab that has not read it offers the same write again, and it is paid. With
the record a write has one answer for each run of the server. The doc of `Office` says today that an answer does not
depend on the order, which is true of a judgment that sees the event alone. It changes with this piece.

*What its writer saw* is the fold of the closure of the write's `deps`. The server computes it, so the event does not
repeat the amount, and no page can say that it saw something else than what it signed. This replaces
`Office::judging(fn(&Kind) -> Option<String>)`, which sees the event alone.

A refusal goes back beside the report, as `refused` does today. The device keeps it as it keeps a report, so its words
are there after a reload too. A write over a refused one is refused in the same words, which is `covers::refusals`.

**After a refusal a new answer counts.** The shelf seals over the history without what was refused and what rests on it,
in every setting. `shelf.rs` does this, and `signed.rs` seals over everything it holds. There a second yes would rest on
the refused one, and would be refused with it for good. The rule is the same for anything else that the page holds and
does not show, such as a change whose signature has not come. `deps` are the heads of the history that the page reads.

**A refusal is final.** A device that has read a refusal of a write never offers that write again, to any run of the
server. So a server from an old backup, which has lost its record too, is not handed what the person was told is
refused. The order `NotYet < Has < Refused` is then safe as the join: a holder that has read a no keeps it, whatever a
later run says. The server also gives a refused write to no other device, so nobody else can offer it. The world's desk
does give it today.

Two cases are left, both only when the server goes back to a backup from before its no. The new run then judges the
write afresh and may take it:

- a second tab has not read the no, and its letter is under way in that moment;
- the device could not keep the no, and the page that had read it is gone.

A server that takes nothing from a device it does not know refuses the *letter*. That is a fault of the holder, and no
write is judged. When somebody admits the device, the server writes `KeyAdded` and says so to every page that listens.

**The page trusts its own device's key before the server does.** Otherwise the answers of a new phone would not show on
that phone, and law 1 would fail. The world does it by giving the page its own key as a root. In the library, `own`
should ask for a signature by this device's key, or for a write that the page or its device has and that is not signed
yet (piece 3). It should ask for nothing else.

### 1. A write over a value

The server sends, with each value, the objects beneath the heads of the entities that the value was computed from. For
one entity these are its own stream and the genesis. The page then holds a closed part of the store. `deps_for` gives the
same `deps` as the whole store does, and no function changes.

- **Law:** a page that was told a value writes the byte-identical change that a holder of the whole store writes.
- **What it replaces:** `Sends::Genesis`. A page of such a server seals over its own writes only, so its `deps` say that
  it saw less than it did. No page of this repository has such a server today, only a test in `prosopon-store`.
- **Why the proofs travel with the objects:** a page does not need them to read. It believes its server about what the
  server took, and the server gives it its code as well. They are needed on the way back. A server from an old backup is
  handed its own lost change of the amount by a phone, and only its own signature lets it believe that. So a page reads
  an object of its server that has no proof, and it keeps the proofs that come.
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
- **With a key**, nobody without this device's key can send a write as Ada's. Whoever can write to the browser's storage
  can still put an unsigned write there, and the next page has it signed (piece 3).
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

The write shows in the page at once, before its signature comes. The device signs also what it has no room to keep: its
answer says which signatures it made, and whether it kept them. So a full device does not stop a write from going out.

The secret signs a second thing today: the report of each letter to a person (`signed::Shelf::letters`), so that nobody
can say in another's name what they hold. A letter to a server needs no such signature, because the session says whose
it is. A letter to a person does. A report changes with each step, so a signature that joined later would always be
behind. The page therefore hands the line an unsigned letter and its reader, and the device signs it as it goes out.
That signature is kept nowhere. Only the setting `Signed, People` has this, so the talk needs it and the desk does not.

- **A write with no proof is not offered.** The letter to `Other` is made from proven writes, whose type
  has the signature. So an offered write without one cannot be written down. This is one line in `letters`.
- **A crash between the two costs nothing.** The next page finds the write at the device with no signature, and its letter
  asks again.
- **Two proofs of one write are harmless.** Two tabs may both ask, and some platforms put randomness into a signature,
  so the two can differ. A write is proven when one of them is held, and a report says that the write is there when
  either is. The world will sign with a random part.
- **An unsigned write at the device is the person's own.** The device is believed about this, because it has the key.
  Nobody else is, and whoever can write to its storage is believed as the device.

### 4. Taking back what has no inverse

`Update::held(words, writes)` stands beside `Update::undoable`. The page offers to take the writes back for some seconds,
and until then they are in no letter to `Other`, neither as objects nor under a tip of the report.

Two tabs share the device, so the device decides between them. A waiting write is a root that is marked as waiting. Two
things can happen to it, each in one transaction:

- **It goes out:** a root without the mark takes its place (`Root::instead`).
- **It is taken back:** the root goes.

Whichever comes first wins, and the other finds no waiting root. For that a keep has to fail when what it takes the
place of is gone. A keep does not look at `instead` today. It does answer `Lacks` when a thing that is only named is not
held, so the root without the mark should name the write and not bring it. Piece 4 checks first whether that is enough.

A write is in a letter to the server only after the device said that it goes out. If the device could not keep the
write, the page alone has it, and the page decides. If the device kept it and cannot take the mark off, the write goes
on waiting, and the page says that the device can keep nothing.

The other tabs have to hear of both. The line to the device says today what came and not what went, so it has to say
that too, and a tab then forgets the write. A second write of such a tab, made over the first before it heard, names the
first. Its keep answers `Lacks`, and it is taken back with the first.

- **No instant is stored.** The wait is a source of the page that shows the offer. A clock that jumps changes nothing.
- **Each page that is in view and knows of a waiting root runs a wait for it, and the first wait that ends sends it.** A
  page that opens and finds one offers to take it back too, until one of the waits ends. When a tab dies, another tab in
  view or the next page that comes into view ends the wait.
- **A page that goes out of view ends the waits that it runs, at once.** A tab that was out of view all the time runs
  none. On a phone there is nearly always such a tab, and if it sent what it hears of, the person in the other tab
  would have no time to take it back. The end is two steps, a transaction at the device and then a letter, and a phone
  may freeze the page between them. Then the root has no mark and nobody has the letter. The next page sends it and does
  not offer to take it back. That is acceptable, because the person had left the page.
- **With no page there is no sending.** If every page of the device dies during the wait, the write waits until one is
  opened again, as every kept write does.
- **A write that rests on a waiting one waits with it.** Taking back the first takes back both, because the second was
  said over something that was never said. The page offers this in one press. Taking back the later takes back the later
  alone. An object that the page writes to join many heads rests on no waiting write.
- **What is seen:** taking back shows at once. If another tab had sent the write in that instant, it comes back on the
  row. The page must not say that a payment was stopped when it was not.

### 5. One store read by several pages

In general: a program with no view holds the store, and its readings are sources of the pages. Today every page has its
own replica. Tabs hear of each other's writes through the device (`device.ts`, `hear`), so none of the laws needs this
piece. It is for an application with many pages in one tab, whose store lives in a web worker. `Live` is already a
machine with no view, no clock and no effects. So the first question is whether the piece is only a host for a `Live`
without a view, whose readings are sources of the pages. It comes after piece 4 and before piece 1.

## The laws

Each law that holds is a property over any schedule of the world. Each that fails is a test of one schedule, below.

| | law | today |
|---|---|---|
| 1 | the tap takes effect in the page at once | holds |
| 2 | no tap is lost: the server has it, or refused it and says why, or it was taken back, or the device has it | the first and the last hold; **the reason for a refusal does not come** |
| 3 | an answer is acted on at most once | holds, by the record of what was paid |
| 4 | the server acts on no answer over an amount that its writer did not see | holds, because the world judges over `deps` by hand |
| 5 | what was taken back in time never reaches the server, and what was not does | **the first half fails**; the second is law 2 |
| 6 | a server back from an old backup gets the lost writes again, except those whose refusal was read | holds; the world sends the refused ones again too, because no page reads a refusal |
| 7 | where a write stands never goes backwards for one holder | holds, for one open page; `Refused` is never reached |
| 8 | a page that opens with no network shows what it showed last, and the taps over it | holds, for what the device kept |
| 9 | after a refusal that the page has read, a new answer over the amount shown is taken | **fails** |
| 10 | what the person was told is refused is never acted on later, except in the two cases of piece 0 | **fails** |

Law 2 begins when the device says that it has the write. A page that closes before that loses the tap, and no
library can promise more.

### What fails today, with the shortest schedule

Every schedule begins where both devices are admitted, there is a request `rent` over 1, and all pages have read it.

| law | schedule | what happens |
|---|---|---|
| 2 | the phone says yes, the laptop says no | the laptop reads `Has`. The desk refused the answer, and nobody says so. The laptop shows "No" for good, though the phone's yes was paid. |
| 2 | the amount becomes 2, the phone says yes before it hears of that | the same, on the phone |
| 5 | the phone says yes, the phone takes it back | the desk has the yes and has paid. The undo wrote an inverse, which came after. |
| 9 | the amount becomes 2, the phone says yes before it hears of that | the page still shows the first yes, and takes no second one. |
| 9 | the same, and the phone takes the yes back and says yes again | the second yes rests on the first, and is refused with it. |
| 10 | a backup, the amount becomes 2, the phone says yes over 1, the desk goes back to the backup, the amount is 1 again | the phone offers the yes again, and it is paid. |

They are tests with `#[should_panic]`, so each goes red when its piece arrives, and then becomes a law of any schedule.

### What the world cannot play yet

- **A reload between a write and its signature.** The page has the secret today, so nothing is between them. It comes
  with piece 3.
- **Two different signatures of one write.** The library signs in the page, the same way each time. It comes with
  piece 3, where the world's device signs with a random part.
- **A page that is hidden during the wait,** and a page that is frozen between the device's transaction and the letter.
  The simulator has no move for either. They come with piece 4.
- **Two tabs open, the tap in one, and that one dies in the wait.** The other tab ends the wait. It comes with piece 4.
- **A page that knows a value and not its store.** Every page of the world holds the whole store. It comes with piece 1.

## Law 8 and the chat

I know the row `keepsalone` only by the brief's one sentence about it. For a signing shelf law 8 holds already, because
the device has the store and the page folds it. For a page that is told values it fails, because no value is kept. With
pieces 1 and 2 it holds for the entities that the page was told of. A value over many entities, such as a total, needs its
last value kept beside them. If `keepsalone` is about such values, it is that remainder and not this piece.

## Before a concept is added

**A judgment over what was seen** (piece 0). (1) A function of the event, the past of the write, and the store. (2)
`Office::judging` is it with two arguments missing. (3) Two servers with the same writes in the same order refuse
the same ones, and one run gives a write one answer. (4) The server computes `seen`, so no page can claim it. (5) The
older `judging`. (6) No new language.

**The part beneath a value** (piece 1). (1) The closure of the heads that the value read. (2) `Dag::closure` is it. (3) The
byte-identical change. (4) A part is always closed, so there is no write over an unknown name. (5) `Sends`. (6) None.

**The device of a judged store** (piece 2). (1) A holder of what the person wrote, one for each person. (2) It is
`Holder::Device`, which `signed.rs` has. (3) A page that opens reads what the last page of the person had kept, and
no page reads another person's. (4) The store's name has the person in it, so there is no write of Ada's in Bo's page
to send. (5) `device: Kept::NotYet` for ever in `shelf.rs`, and "Keep this page open until then" where the device
keeps. (6) None.

**Where the key is** (piece 3). (1) A function from a name to its signature, which answers now or later. (2) The letter to
the device and `join` carry it. (3) `join(signature)` in any order gives the same shelf. (4) Only a proven write has the
type that a letter takes. (5) `Writer::secret`, and the talk's secret in the page. (6) None.

**A waiting root** (piece 4). (1) A write that one holder has and that is offered to no other. (2) `Root::instead` moves
it on; only the mark and the refusal of a late keep are new. (3) Of "goes out" and "taken back" exactly one happens, in
any order of the tabs. (4) `letters` cannot reach a waiting write. (5) The inverse that an application would write for
something that has none, and `Says::Nothing` of the world. (6) None.

**A store without a view** (piece 5). (1) One replica whose readings are sources of several pages. (2) `Live`. (3) Two
pages of one store read the same value after the same step. (4) A page has no replica, so it cannot differ from
another's. (5) The replica of each page, and `hear` between pages of one tab. (6) None. This entry is a guess until the
question in the piece is answered.

**The settings of a shelf.** (1) A product of two choices. (2) The two shelves. (3) The laws of `signed.rs` and `shelf.rs`
in each setting they are about, and that forgetting the proofs commutes with `seal` and `join`. (4) `Session, People`
does not compile, which a `compile_fail` doc test keeps. (5) One of the two shelves. (6) None.

## What the person sees

| State | What they see |
|---|---|
| before | the request, its amount, Yes and No |
| just tapped, within 100 ms | the row reads "Yes", with no controls. At the foot: "Answered." and Undo, for ten seconds |
| on its way | nothing more |
| kept on the device, the server out of reach | the row as above. At the foot: "Offline. Your changes are kept on this device and go when the connection is back." |
| the device could not keep it | at the foot: "Offline. Your changes go when the connection is back. Keep this page open until then." |
| the server does not know the phone | at the foot, its words: "The desk does not know this device yet." The row still reads "Yes" |
| refused | the row shows the request as it is now, and on it the server's words: "The amount is 2 now." Yes and No are there again if it is open |
| done | nothing more |
| undone in time | the row as before the tap |
| undone too late | the row reads "Yes" again. The offer to undo is gone |
| answered on another device | the row reads that answer, with no controls |

The person learns one thing, that the tap took. They hear more only when the server says no, or when something is in
the way that they can act on. The waiting, the signature and the letters are not shown.

## Two simplicities

**Behaviour.** A page with a server stops asking the person to keep it open. An undo of a payment is a real one or is not
offered. A refusal is read where the answer was given. One thing becomes harder to explain: an answer goes out up to ten
seconds after the tap.

**Code.** One shelf in place of two, and one judgment that sees what the writer saw. An application of this kind has no
journal, no copy of the store, no table of names, no counter of tries and no lock, because a write has one name from the
tap on and the device's transactions order the tabs. The library gains: where the key is, the mark of what waits, a
keep that can come too late, a line that says what went, and a record of refusals at the server and at the device.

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
2. Piece 0, with the one shelf: a judge in the `Signed` setting is the setting that is missing. Users: the recipes,
   the example and the shared list, whose servers judge the event alone today. The one shelf grows by what comes, as
   `signed.rs` does. `Texts::of` in `shelf.rs` reads every text again at each write and each letter. The pull request
   gives the time of one `seal` and of one `join` over 2,000 objects, before and after. The desk becomes a page that a
   person can open, beside the other examples. The world then plays that page, and its own copy of the page goes.
3. Piece 3, with the device's key. Users: the desk, and the talk, whose secret leaves the page.
4. Piece 4. User: the desk. A chat in which each message waits ten seconds is worse than one that takes none back.
5. Piece 2. User: the recipes, which then keep unsent writes.
6. Piece 5. User: pages in one tab over one store.
7. Piece 1. User: the example, whose server then sends values in place of its history.

Each pull request corrects `docs/shelf-holders.md` and `docs/shared-parts-inside.md` where it makes a sentence untrue.

## What was chosen

1. **Objects beneath a value, not names** (piece 1). The Prodrome is not extended.
2. **The device decides between going out and being taken back** (piece 4), and no instant is stored.
3. **A page that opens during the wait offers to take back again.**
4. **A write over a waiting one is taken back with it.**
5. **Piece 5 waits until piece 4 is there.**
