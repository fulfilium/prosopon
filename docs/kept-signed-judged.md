# A write that the phone keeps and signs, and that a server judges

The desk of this note is a page of the example, `crates/prosopon-example/src/desk.rs`. The simulator plays it in
`crates/simulator/tests/worlds/desk.rs`, with its laws in `crates/simulator/tests/desk.rs`. The one shelf and
the pieces 0 to 5 are written. Every law below holds today, but law 8 for a page that is told values: see "Law 8 and values".

## The application, as it should read

A desk collects requests, each with an amount. Ada answers each on a phone or a laptop. A yes pays the amount out, and
nothing takes a payment back.

```rust
#[derive(Parts)]
#[store(Shelf<Desk, Signed, Server>)]
struct State {
    #[place(shared = "desk")]
    asked: Desk,
}

// The page: one line for a press. The row reads `asked`, and `asked.mark(&id, now)` has the words of a refusal.
Msg::Answers(id, says) => page.write(Update::held(format!("Answered: {id}"), WAIT, [Event::Answers(id, says)])),

// The desk: `seen` is what the writer had read, and `now` is what the desk has taken.
impl Judges<Desk, Signed> for Till {
    fn judge(&mut self, case: &Case<'_, Desk, Signed>) -> Result<Verdict, String> {
        …
        let seen = amount(case.seen::<Desk>()?);
        let Some(now) = amount(case.now::<Desk>()?) else {
            return refuses("There is no such request.");
        };
        if seen != Some(now) {
            return refuses(format!("The amount is {now} now."));
        }
        …
    }
}
```

```ts
// The browser: the device has the key, and keeps and signs what the page writes.
const kept = await device.open(`desk-${person}`)
const signer = await kept.signer()
if (signer.type === "Cannot") plain.instead(signer.words)
else line.signed(kept, signer)
```

What an application of this kind still writes itself:

- its events, its page, and its server's judgment;
- how a person admits a device, which it knows by `signer.key`;
- the record of what the server did outside its store: which request was paid, and by which write. A server that begins
  from a backup reads this record before it judges. A write that is in the record is taken without a judgment, and every
  other answer to that request finds it closed. The name of the write alone would not do. After a backup from before the
  phone's yes, a yes of the laptop could come first, and the request would be paid twice.

No library can do the last one, because the record has to be where the payment is.

## What it means

A write is what was said, by whom, when, and over what the person saw. In the Prodrome that is
`Change(genesis, deps, event)`, and its name is a function of these. A proof is a signature of the name, so it covers
`deps`. The rest follows from two questions about names:

```text
has       :  Holder -> Set Name                     it only grows, for one run of the holder
standing  :  Name -> Holder -> Said                 Said = Waits < NotYet < Has < Refused words
```

A write that can still be taken back is the one thing that a page and its device can lose from `has`.

**A write is sealed at the tap, once.** Its signature is another object, and a
write gains it at any time without another name. So nothing waits to become an object, and two tabs which see the same
write see the same name.

**Names are not enough to send.** A page could be given only the *names* of the heads of the thing it answers. They are
enough to seal: `mk_change` takes any names, and the change has the same bytes as one made from the whole store. They
are not enough to hold it or to send it. A history is a set of objects closed under `deps`. An object whose parent is not
held waits outside it (`Dag::grow`), so it is in no reading, and `Peer::begin` offers only what is in the history. A
husk does not help, because a husk with absent parents waits too. Piece 1 says what to do about it.

**A backup shows the same.** The amount changes from 1 to 2, Ada says yes to 2, and the desk goes back to a backup from
before both. With names alone, Ada's page can send only a write over an object that nobody has. With the objects
beneath, the page sends the change of the amount too, and the desk can judge.

### Where a write stands

One word is new, `Waits`: the other holder was not told, on purpose.

| what a person would say | in the library's terms | in the world |
|---|---|---|
| it is not told yet, on purpose: I can still take it back | `others[desk]: Waits` | holds |
| it is on my phone, it hasn't gone out | `device: Kept::Has`, `others[desk]: NotYet`, and `other(desk)` is `Reach::Failed(Fault::Away)` | holds |
| it's on its way | the same, and `other(desk)` is `Reach::Here` | holds |
| the server doesn't know this phone yet | `other(desk)` is `Reach::Failed(Fault::Refused(words))`, and the write stays `NotYet` | holds |
| the server is too busy | the same for a status below 500, such as 429. From 500 on it is `Fault::Away` | not played |
| the server said no | `Said::Refused { words }` | holds |
| the server has it | `Said::Has` | holds |

The lines that hold are the test `what_a_person_says_of_an_answer_is_read_off_its_standing`. `Said::Has` means that a run
of the server had the write. A server that went back to a backup may lack it until the page's next letter, and the page
goes on saying `Has`.

## One shelf with choices

A shelf is a product of two choices, and each is a type:

```rust
/// Who proves a write: `Session` (the server believes who is signed in) or `Signed`.
pub trait Proves { /* the key, the proof, who brings a letter, and which writes are the holder's own */ }
/// Who is at the other end: `Server`, which judges, or `People`, who hold and do not judge.
pub struct Shelf<R: Recorded, P: Proves, O: Believes<P>> { /* the objects, and what the other end has */ }

impl<P: Proves> Believes<P> for Server {}
impl Believes<Signed> for People {}
```

| setting | user |
|---|---|
| `Session, Server` | the recipes, the example, the shared list |
| `Signed, People` | the talk, the board |
| `Signed, Server` | the desk |
| `Session, People` | does not compile: a name in a letter from another person's program proves nothing |

- **What the page holds is no third choice.** A page that holds a part has a shelf with fewer objects. The set is closed
  under `deps`, so every law of a shelf is true of it.
- **The device is no choice either.** It is a holder of every store (piece 2). What it keeps is one person's, so
  another person who signs in on the same browser has another store there.
- **The map from `Signed` to `Session`** forgets the signatures. The names stay, because a signature is an object beside
  the change. So the writes and where they stand go over unchanged. A letter loses the signatures, and a report loses
  the tips that are signatures. An application that starts to sign keeps its store, and its page believes the server
  about the older writes (piece 1). The law is `a_shelf_without_its_proofs_has_the_same_changes`.
- **Each end has its own answer type.** A server answers with a report, refusals and values, and a person's program
  with a line. One type for both would have parts that one setting must always leave empty, so `Believes` names the
  letter and the answer of its setting. `seal`, `own`, `letters` and `join` are written once over them.

## The pieces

### 0. A holder that judges what is signed

A judgment is a function of three things:

```text
judge : event -> what its writer saw -> what the server has taken -> Result<(), Words>
```

*What the server has taken* depends on the order in which writes arrive, so the server records what it refused, with its
words, beside what it took. Without the record this goes wrong: the amount goes from 1 to 2 and back to 1. A yes over 1
is refused at 2, and one tab reads that. A tab that has not read it offers the same write again, and it is paid. With
the record a write has one answer for each run of the server. `Office` keeps this
record, and `Office::verdict` reads it.

*What its writer saw* is the fold of the closure of the write's `deps`. The server computes it, so the event does not
repeat the amount, and no page can say that it saw something else than what it signed. `Case` has
both as readings, `seen` and `now`, beside the event and who signed it.

**A server gets its own writes back.** After a restore a page hands the server a write that the server itself made. In
the setting `Signed` its own key proves that, so the write is taken before the judge is asked, and so is what it rests
on: the server writes over what it took, so its write shows that it took that before. In `Session` nothing proves it,
and the judge is asked as for any other write.

One order is left. The server took an answer, asked again over it, and lost both. The answer comes back alone, and the
new run refuses it. Then the server's own write comes back, and it rests on a refused one. It is refused in the same
words, by the server and by every page, because a refusal is final. The server can ask again.

A refusal goes back beside the report, as `refused` does today. The device keeps it as it keeps a report, so its words
are there after a reload too. A write over a refused one is refused in the same words, which is `covers::refusals`.

**After a refusal a new answer counts.** The shelf seals over the history without what was refused and what rests on it,
in every setting. If it sealed over everything, a second yes would rest on
the refused one, and would be refused with it for good. `deps` are the heads of the history that the page showed: what its values were computed from, and its own
writes.

**A refusal is final.** A device that has read a refusal of a write never offers that write again, to any run of the
server. So a server from an old backup, which has lost its record too, is not handed what the person was told is
refused. The order `NotYet < Has < Refused` is then safe as the join: a holder that has read a no keeps it, whatever a
later run says. The server also gives a refused write to no other device, so nobody else can offer it.

Two cases are left, both only when the server goes back to a backup from before its no. The new run then judges the
write afresh and may take it:

- a second tab has not read the no, and its letter is under way in that moment;
- the device could not keep the no, and the page that had read it is gone. Another page of that device that is still
  open and read the no goes on saying it, until it is opened again.

A server that takes nothing from a device it does not know refuses the *letter*. That is a fault of the holder, and no
write is judged. When somebody admits the device, the server writes `KeyAdded` and says so to every page that listens.

**The page trusts its own device's key before the server does.** Otherwise the answers of a new phone would not show on
that phone, and law 1 would fail. `Keys` has this device's root for that. A write is the person's own when this device's
key signed it, or when the page wrote it or its device brought it and it is not signed yet.

### 1. A write over a value

Done. A write rests on the heads that the value on the screen names, and on the person's own writes that nobody refused.
An own write brings what it rests on, which the person saw when they made it. A row that was drawn elsewhere names its own heads
instead (`Update::made_over`). A page may hold the value and not the store
that it was computed from, so the holder that gives the value has to give those objects too.

> A holder that tells a page of a thing gives the whole stream of that thing, with its proofs, less what the page has.
> It tells of the things that a value shows, and of the things that came up since the page last heard.

`Part::shows(value, key)` says which things a value shows. A count shows none, so it brings no object. A list of the open
requests brings the streams of the open ones. A list of everything brings everything, and then the page only saves the fold.
`tells::tell` is this rule, and the server and the thread share it.

- **What a page says it needs.** `Needs` has the names of the values that it lacks, and whether it holds what is shown or
  everything. It is computed from the parts: a page with a part that it folds (`Computes::tab()`) needs everything. The
  server is not built for one kind of page.
- **What came since** is what the holder took after the place that the page last heard, in the order it took it. A holder
  numbers what it says, so no letter grows. A page without a place starts at now, and not at the beginning.
- **`before`.** Of the things that an answer without a value tells, it names the last objects at the page's place. The page
  counts these to what its value stands on. It could not know them: the heads of a signed store can be a snapshot, which
  hides the last event of a thing that the page does not hold.
- **Keys.** Who signs for whom is always told. That a key was taken back is told when it came since the page's place, and
  not to a page that starts later, because it rests on every write of that key.
- **Law:** a page that was told a value writes the byte-identical change that a holder of the whole store writes, about each
  thing that the value shows. There is one exception, and it is the instant and not `deps`. A person's new write is
  never earlier than their last one. A page whose clock is behind a write of the same person that it was not told of
  writes the earlier instant.
- **Law:** a page that reads shows what a page that folds shows, when both heard the same. Both laws are in
  `crates/prosopon-store/tests/reads.rs`, for a server and for a thread, for `Session` and for `Signed`.
- **A device with a part.** What a page that reads keeps on the device can be only a part of the store. The device's note
  then lists those names under `part`, and not under `has`. A page that folds shows what the names under `has` give, with
  the person's own writes: what the server had at a moment when the device had it whole. Where there was no such moment it
  shows the own writes alone, and that it does not know the rest. When the missing objects come, it shows everything again.
- **What a copy lost and a page was only told of.** A server that comes back from an old copy gets the lost writes from
  whoever holds them. A page that shows only a count was not told of the objects under it, so it cannot give them back.
  Its count then stays as it was told, until the device that wrote them meets the server.
- **A write of another tab, for one round trip.** A page that is told values can hear from the device of a write that
  another tab made. The value that the page has can count that write already, and the page does not know it. Then the page
  applies the write to a value that has it, until the next answer of the server or the thread. The same happens where another
  tab gave the server a write of this page before this page had the signature: it ends with the first answer after that.
- **Why the proofs travel with the objects:** a page does not need them to read. It believes its server about what the
  server took, and the server gives it its code as well. They are needed on the way back. A server from an old backup is
  handed its own lost change of the amount by a phone, and only its own signature lets it believe that. So a page reads
  an object of its server that has no proof, and it keeps the proofs that come.
- **What it costs:** about 300 bytes for each object where a name is 64. An entity with a long stream is expensive, and a
  page gets the text of each object beneath, also one that the person may not read.

**Which page reads and which folds.** A page that has the device to itself folds what it lists, so it opens with no network
and shows what it showed last. A page over a thread reads: the thread has what the device kept, and answers without a network.
A count, or another value that shows few things of many, is read in both. The example does all three.

**What the Prodrome would have to say, for names alone.** This is an extension, and nothing here works around it:

1. A letter may carry an object whose parents its writer does not hold, if the other holder reported those parents.
2. A report has a second set, `waits`: the names it holds without all their ancestors. Its `tips` still claim everything
   beneath them, so a name in `waits` is never a tip.
3. A holder that is told a name in `waits` and has its parents answers with the name in `both`.

With these a page could hold names in place of long streams. It would give up law 6 for a parent that the server lost.

### 2. The device is a holder of a judged store too

This reopens choice 1 of `docs/shelf-holders.md`. The reason was that the next person to sign in would send the last
person's unsent writes.

- **What the device holds.** Every object that the page holds, the server's reports, and its refusals with their words. It
  holds no value that the server computed (piece 1).
- **The device's store is one person's** in both settings. The host names it when it opens it (`device.open`). A page
  opened for Bo does not open Ada's store, so it has none of Ada's writes to send. They go when Ada signs in again.
- **With a key**, nobody without this device's key can send a write as Ada's. Whoever can write to the browser's storage
  can still put an unsigned write there, and the next page has it signed (piece 3).
- **With no key**, the server believes who is signed in when the letter comes, and not who tapped. Whoever can write to
  the browser's storage can put words in Ada's mouth. That is as true today of whoever can use Ada's session.
- **What another program kept comes in as a `Record`**, the texts and refusals that an office keeps itself in.
  `Shelf::comes_in` turns it into the roots that the shelf would have its device keep, and the host keeps them in one
  transaction. The answer is `CameIn::All(roots)` or `CameIn::Part { roots, left }`, and `left` are the texts that did
  not come in. So a host cannot reach the roots and miss that something was left, before it deletes the other store.
- **A history that began again is another store**, named by its genesis. A page reads from the device only the objects
  of the genesis it opened with, so its letters carry no others. A page that opens with no network names the genesis
  itself, so a store that begins again needs another name.

What goes: the sentence "Keep this page open until then", except where the device cannot keep, and the disk that the
recipes' office had of its own.

### 3. The proof comes from outside the program

The key is at the device, so the device is asked. A thing that needs a signature is a text with a hole:

```rust
pub struct Unsigned { says: String, before: String, after: String }
```

The device signs `says` and puts the signature between `before` and `after`, so it knows no format of the store. Two
things are signed this way. The first is the name of a write, once. The letter to the device brings the write to be kept
and asks for its signature, and `Line::Signed` answers. The signature is then an object like any other, and the next letter
to the device keeps it. The second is the report of each letter to a person, so that nobody can say in another's
name what they hold. `line.of` has the device sign it as the letter goes, and it is kept nowhere. A letter to a server
needs none, because the session says whose it is.

A page's `Keys` has the public key and no secret. A store of record has `Keys<Secret>` and signs in the step that seals.
`Office::admit` exists only there. A program that plays a device in Rust, as the board does, calls
`Shelf::sign` with the secret, and the simulator fills what the page asks with `proof::signed`.

The write shows in the page at once, before its signature comes. The device signs also what it has no room to keep, so
a full device does not stop a write from going out. The page says "Not kept" when the signature could not be kept either.

- **A write with no signature is offered to nobody.** `Shelf` leaves it, and what rests on it, out of each letter to the
  other end, as objects and under the tips of the report.
- **A crash between the two costs nothing.** The device keeps a write before it signs it. The next page finds the write
  there with no signature, and its letter asks for one.
- **Two proofs of one write are harmless.** Two tabs may both ask, and some platforms put randomness into a signature,
  so the two can differ. A write is proven when one of them is held.
- **An unsigned write at the device is the person's own.** The device is believed about this, because it has the key.
  An object with no signature beside it is taken from nobody else. Otherwise a server could send a write in Ada's name,
  and Ada's device would sign it. Only the presence of the signature is asked for here. A false one proves nothing, so
  the write that it names is nobody's. Whose a key is, a person says when they open the store, and never because the
  device had it.

**What the key's storage protects.** The browser makes the key (Ed25519), stores it in the site's IndexedDB, and
gives its secret half to no script. So a script cannot send the key away or use it after the visit. It can ask for a signature of
anything while it runs. Whoever uses the unlocked browser can sign too, and whoever can write to the site's storage can put
a write there that the next page has signed. Whether the browser keeps the key in hardware is not known to the page.

**When there is no key.** `kept.signer()` gives `Cannot`, with words, in a browser that makes no such key and for a page
that came over neither https nor localhost. It does so too where the device keeps things and has no room for the key,
because the person's writes would not be theirs in the next page. A device that can keep nothing has a key that lasts as
long as the page. A desk then does not know it. The talk of two people does not start there, because the other person
could not know the key. When the site's data is cleared, the key and what was kept go together, and the next page is a
new device.

### 4. Taking back what has no inverse

`Update::held(words, wait, writes)` stands beside `Update::undoable`. The page offers to take the writes back until the
wait is over, and until then they are in no letter to `Other`, neither as objects nor under a tip of the report, and the
device's key does not sign them. So long as the offer
can be taken back, each of its writes names it (`Written::wait`), so that a row of the page can take it back too, with
`Msg::End(wait, End::Back)`.

Two tabs share the device, so the device decides between them. What it holds for one offer is one root, the **mark**. The
mark says how long to wait and with which words, and it rests on the writes of the offer. The writes are no roots
themselves, so an offer of three writes has one decision. A mark ends in one of two ways:

- **It goes out:** the writes become roots in its place.
- **It is taken back:** nothing takes its place, and the writes go with it.

Both are one operation of the device, `Given::Replace { root, by }`: if `root` is still a root, `by` takes its place, in
one transaction, and otherwise nothing happens. So the first of two that end one mark wins, whichever tab it is in. (An
earlier text of this note tried to do it with `Root::instead` and the answer `Lacks`. That needs a rule for each of the two
endings, and `instead` keeps the new root also when the old one is gone.)

Every tab learns the end in the same way, also the tab that asked for it: `Line::Gone` names what the device no longer
holds. When a mark is gone and its writes are there, they went out. When the writes are gone with it, they were taken
back. So a tab that took an offer back a moment after another tab sent it shows the write again.

A write is in a letter to the server only after the device said that its mark is gone. If the device can keep nothing,
the page alone has the write, and the page decides. If the device kept the mark and refuses to end it, the write goes on
waiting, and the page says why the device refuses. A device that is only full still ends it: the writes are there, and
only their roots are new.

- **The length belongs to the write.** The page's author gives it, and the mark carries it, so the next page waits as
  long. No instant is stored, and a clock that jumps changes nothing.
- **Each page that is in view and knows of a mark runs a wait for it, and the first wait that ends sends it.** A page that
  opens and finds one offers to take it back too, until one of the waits ends. When a tab dies, another tab in view or the
  next page that comes into view ends the wait.
- **A page that goes out of view ends the waits that it runs, at once.** A tab that was out of view all the time runs
  none. On a phone there is nearly always such a tab, and if it sent what it hears of, the person in the other tab
  would have no time to take it back. The end is two steps, a transaction at the device and then a letter, and a phone
  may freeze the page between them. Then the device has no mark and nobody has the letter. The next page sends it and
  does not offer to take it back. That is acceptable, because the person had left the page.
- **With no page there is no sending.** If every page of the device dies during the wait, the write waits until one is
  opened again, as every kept write does.
- **A write that rests on a waiting one waits with it.** Taking back the first takes back both, because the second was
  said over something that was never said. Taking back the later takes back the later alone. A write whose rests the
  device does not have was made in a tab that closed before it heard that they were taken back, so it is never shown, signed or sent.
  An object that the page writes to join many heads rests on no waiting write.
- **`Said::Waits` is the lowest word of a standing.** It says that the other holder was not told on purpose. So a page can
  count what is not sent yet without what can still be taken back.
- **What is seen:** taking back shows at once. If another tab had sent the write in that instant, it comes back on the
  row. The page must not say that a payment was stopped when it was not.

### 5. One store read by several pages

**The question.** Is this only a host for a `Live` without a view, whose readings are sources of the pages? Almost. The
thread does run a `Live` with no view, over the whole store, with the lines to the device and to the server. For a page it is
one more holder: a `Holds` in the place of `store(path)`. But a page is not only a view. It keeps the objects that its next
write will rest on, what the person wrote and no server has yet, and a value with the heads it was computed at. It must seal a tap
itself, over what it showed, at the tap. If it sent the tap to the thread to be sealed there, the tap would have no name for a while, and a
thread that ended after it kept the tap and before it answered would be told again and seal a second write.

**What the thread means.** What a page knows is the join of what each holder said, and what a holder said may be carried by
another. The device does this today: it keeps notes of what the server has. The thread carries what the server said,
with values that it computed itself at what the server has. It never says that the server has what only the thread has.

- **The page's program does not change.** A part that the thread computes is `Computes::server("tasks")` there. The page cannot tell a
  thread from a server.
- **The page keeps its own line to the device.** So a tap is kept when the thread is gone, and the pages of one tab hear of each other's
  writes in the way that two tabs do. What the device gives a page at opening is all it holds, as before.
- **The objects cross as they do from a server**, by the rule of piece 1. A page that reads gets those of the things that it is
  shown, and a page that folds gets all of them when it opens. After that each new one comes once.
- **A value crosses once.** After that the page applies the objects that came since to the value it has.
  It may do so when the part's writers commute, or when the new events rest on everything the value was computed from.
  Otherwise the value is behind and the page asks for it whole, as today. This happens for a write made at the same time as another
  in a part whose writers do not commute, and for a write that is no longer there because it was refused or taken back.
  It also asks for the value whole while the value's heads do not cover a write of its own that a holder has. A tab that holds
  a part of the store cannot tell whether such a value counts the write: another tab may have sent it first. Until the
  answer comes, and while the server is out of reach, the page applies the write to the value it has.
- **The thread answers when it has news.** It keeps the page's letter until what the server has, or what it refused, differs from what the
  letter says the page heard. A page that writes or asks sends a new letter in its place. So the thread has no list of pages and no
  list of what each one shows. A page that is closed is a letter that nobody waits for.
- **The thread speaks for itself.** Its answers carry its own run and a number that only grows: the objects that the server was ever
  known to have, also from what the device kept, and one more each time that the server is reached again. So a page that was told
  "not reached" hears when the network is back, also when nobody wrote. Until the server has spoken once, to this thread or to one
  before it that the device kept from, the thread gives no value, and a page shows that it knows none. So a page that opens with no network is told what the server had, and nothing goes backwards when the
  server comes back from an old backup: the thread gives it the lost writes. A new thread is a new run, and the pages tell it their
  writes again.

**The bound.** It is about the readings: neither a write nor a report from the server gives a reading the whole store again. A reading
is computed from the whole store when a page opens, and in the two cases above. A test counts the events that the readings are given,
in a small store and in a larger one (`crates/prosopon-store/tests/thread.rs`).
The names are another matter. A step still goes through the names of all that the store holds, to see what is new and what each
holder lacks. In a store of 2,000 writes, all by the person at the page, a page took 16 to 18 ms to take a report from the server, on a
desktop processor and outside a browser. That was 25 to 34 ms before two costs went that no reader needs: the letter to the server
was computed about seven times in a step, and each name was spelled out by a slow function. What is left is many small walks.
To walk only from the new names down to the old ones would save one of them, for a second way to compare two histories.
An answer costs more than names: the server, or the thread, reads the event of each object that it holds, to find which
objects are about the things that the page is told of.

**The user.** The example, at `?page=tally`. A count and the page of tasks are two programs in one tab, over one store in a web worker.
The thread computes the count. The page of tasks reads its list from the thread too, and folds nothing. Over a
server the same page folds its list.

**What goes.** The rule that an answer without a value makes a value old. The line to the server, and its poll, in each page
of that tab. The fold of the whole store in the page, for each part that the thread computes. A page that only reads holds
no copy of the store. The
sketch of `Reader`, `wants` and `Closed` in `docs/threads.md`, which this does not need.

**What the person sees.** Nothing new. Each state has the words it has over a server.

| State | On the screen |
| --- | --- |
| the thread has not opened the store yet | the person's own writes, and "Loading…" for the rest. If there is no network either, a thread that finds the store on the device answers |
| there is no network | what was shown last, the person's writes over it, and "not sent yet" |
| the server refuses a write | the server's words, in each page that shows the write |
| the thread ended | the same as no network; the host starts a new one, and the page sends its letter again |
| the device keeps nothing | the page says so at once, as today |

**Two simplicities.** Behavior: the same for the person, and a page folds nothing whole for a part that the thread computes. Code: one rule more in
`replica.rs` (how a value moves on), and one function that the server and the thread share (what a holder tells). The next author writes
one line in the worker and one in the page.

**A simpler form that was considered.** The thread could send each value again whenever it moves. Then no page needs to apply
another's events. It costs the whole value for each write, which for a list is about the whole store, so it breaks the bound.

## The laws

Each is a property over any schedule of the world.

| | law | today |
|---|---|---|
| 1 | the tap takes effect in the page at once | holds |
| 2 | no tap is lost: the server has it, or refused it and says why, or it was taken back, or the device has it | holds |
| 3 | an answer is acted on at most once | holds, by the record of what was paid |
| 4 | the server acts on no answer over an amount that its writer did not see | holds, because the judge reads `seen` |
| 5 | what was taken back in time never reaches the server, and what was not does | holds; the second half is law 2. "In time" means that the device heard of it before anything else ended the wait |
| 6 | a server back from an old backup gets the lost writes again, except those whose refusal was read | holds, for the desk's own requests too, except in the one order of piece 0. Where pages only read, a lost write by somebody else about a thing that no open page shows comes back only from its writer's device |
| 7 | where a write stands never goes backwards for one holder | holds, for one open page |
| 8 | a page that opens with no network shows what it showed last, and the taps over it | holds, for what the device kept |
| 9 | after a refusal that the page has read, a new answer over the amount shown is taken | holds |
| 10 | what the person was told is refused is never acted on later, except in the two cases of piece 0 | holds |

Law 2 begins when the device says that it has the write. A page that closes before that loses the tap, and no
library can promise more.

Two orders bring back an answer that the page showed as taken back. Another tab had sent it first. Or the page closed
before the device heard of the undo. In both the row shows the answer again, and the next page offers to take it back
if it still waits.

### What the world cannot play yet

- **Two different signatures of one write.** The world's device signs in Rust, the same way each time.
- **A thread between pages and the server.** Its laws are played in a smaller world of their own,
  `crates/prosopon-store/tests/thread.rs`: two pages, a thread that stops, a network, and a server that comes back from a
  copy. The browser's scenes play the worker itself.
- **A page that knows a value and not its store.** Every page of the world holds the whole store. Its laws are played in
  `crates/prosopon-store/tests/reads.rs`.

## Law 8 and values

For a signing shelf law 8 holds, because the device has the store and the page folds it. For a page that is told values
it fails, because no value is kept: with no network such a page shows the person's own writes and "Loading…". So a page that
must open with no network folds its list, or stands over a thread that keeps the store.

## Before a concept is added

**A judgment over what was seen** (piece 0). (1) A function of the event, the past of the write, and the store. (2)
The older `Office::judging` was it with two arguments missing. (3) Two servers with the same writes in the same order refuse
the same ones, and one run gives a write one answer. (4) The server computes `seen`, so no page can claim it. (5) The
older `judging`. (6) No new language.

**The part beneath a value** (piece 1). (1) The closure of the heads that the value read. (2) `Dag::closure` is it. (3) The
byte-identical change. (4) A part is always closed, so there is no write over an unknown name. (5) `Sends`. (6) None.

**The device of a judged store** (piece 2). (1) A holder of what the person wrote, one for each person. (2) It is
`Holder::Device`, which the setting `Signed` has. (3) A page that opens reads what the last page of the person had kept, and
no page reads another person's. (4) The store's name has the person in it, so there is no write of Ada's in Bo's page
to send. (5) `device: Kept::NotYet` for ever in the setting `Session`, and "Keep this page open until then" where the device
keeps. (6) None.

**Where the key is** (piece 3). (1) A text with a hole for a signature, which the holder of the key fills now or later. (2)
The letter to the device and `join` carry it. (3) A signature that joins in any order gives the same shelf. (4) A page
has no secret, so it signs nothing, and `Office::admit` cannot be written in it. That an unsigned write is in no letter to others
is one rule of the shelf and not a type. (5) `Writer::secret`, and the talk's secret in the page. (6) None.

**A waiting root** (piece 4). (1) A write that one holder has and that is offered to no other. (2) A root
of the device is it. The mark and `Given::Replace` are new. (3) Of "goes out" and "taken back" exactly one happens, in
any order of the tabs. (4) `letters` cannot reach a waiting write. (5) The inverse that an application would write for
something that has none. (6) One word, `Said::Waits`.

**A store without a view** (piece 5). (1) A holder that carries what the server said, with values. (2) `Live`, `Holds`, and
what an office tells a page. (3) A value that moved on by the new events is the value computed from the whole store at the new
heads. Two pages of one store that heard the same show the same. (4) A thread cannot say "the server has it" of a write that only it
has, because it answers from the part of the store that the server has. (5) A line to the server and a whole fold in each page. (6) None.

**The settings of a shelf.** (1) A product of two choices. (2) The two shelves there were. (3) The laws of `tests/signed.rs`
and `tests/shelf.rs`, each in the settings it is about, and that forgetting the proofs commutes with `seal` and `join`. (4) `Session, People`
does not compile, which a `compile_fail` doc test keeps. (5) Both of the older shelves. (6) None.

## What the person sees

| State | What they see |
|---|---|
| before | the request, its amount, Yes and No |
| just tapped, within 100 ms | the row reads "You said yes", with no controls. At the foot: "Answered: Rent for May" and Undo, for ten seconds |
| on its way | nothing more |
| kept on the device, the server out of reach | the row as above. At the foot: "Offline. Your changes are kept on this device and go when the connection is back." |
| the device could not keep it | at the foot: "Not kept: this device has no room left." |
| the server does not know the phone | at the foot, its words: "The desk does not know this device yet." The row still reads "You said yes" |
| refused | the row shows the request as it is now, and on it the server's words: "The amount is 2 now." Yes and No are there again if it is open |
| done | nothing more |
| two requests answered within ten seconds | the notice of the second, and after it that of the first for the time that is left |
| undone in time | the row as before the tap |
| undone too late | the offer is gone when the wait is over. If another tab sent the answer in the same instant, the row reads "You said yes" again |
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
root that is replaced once, a line that says what went, and a record of refusals at the server and at the device.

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

1. This note and the world. Done.
2. Piece 0, with the one shelf. Done. Users: the recipes, the example, the shared list, the talk, the board, and the desk.
3. The first half of piece 1. Done. A write over a value that was computed elsewhere and is older than the store. The value
   names the heads it was computed from. The write rests on those, joined with the person's own writes which are
   not refused. No object travels. The law: the past of a write is the past of what was on the screen.
4. Piece 3, with the device's key. Done. Users: the desk, the talk and the board.
5. Piece 4. Done. User: the desk. How long a write waits belongs to the write. A page can count what is not sent yet without
   what still waits. A chat in which each message waits ten seconds is worse than one that takes none back.
6. Piece 2. Done. Users: the recipes, the example and the shared list, which keep their unsent writes. The user of
   `Shelf::comes_in` is the desk's world, on whose phone an earlier program kept a journal.
7. Piece 5. Done. User: the example, with two pages in one tab over one store. Neither a write nor a report gives a reading the
   whole store again. The thread computes the count.
8. The rest of piece 1. Done. User: the example, at `?page=tally`. The thread computes the list too, and neither page holds the store
   for it.

Each pull request corrects `docs/shelf-holders.md` and `docs/shared-parts-inside.md` where it makes a sentence untrue.

## What was chosen

1. **Objects beneath a value, not names** (piece 1). The Prodrome is not extended.
2. **The device decides between going out and being taken back** (piece 4), and no instant is stored.
3. **A page that opens during the wait offers to take back again.**
4. **A write over a waiting one is taken back with it.**
5. **Piece 5 waits until pieces 4 and 2 are there.**
