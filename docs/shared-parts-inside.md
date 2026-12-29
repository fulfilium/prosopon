# A page's shared parts inside a program that has more cases

The design of `viewtree::live`, written before its code and corrected with it. It answers three requests: a page inside one case of a sum, what a page knows of each holder, and three faults of the line. It also says where the 18 ms of "device took" go.

## The application first

This is what the author of the talk writes, with `…` for what does not concern the shared part. A person's stage is a sum, and one case has a talk.

```rust
#[derive(Parts)]
#[store(Shelf<Said, Signed, People>)]
pub struct Talk {
    #[place(shared = "talk")]
    said: Said,
}

pub struct Room { seat: Seat, talk: Live<Talk>, typed: String }
pub enum Stage { Nobody(Fresh), Seated(Box<Room>), /* … */ }

pub enum Msg { Talk(live::Msg<Talk>), Send(Moment), TryNow, /* … */ }
pub enum Slot { Own(OwnSlot), Talk(MailId, live::Slot) }
pub enum Sub { Own(OwnSub), Talk(Mail, live::Source<Vec<Root>>) }

impl Room {
    fn enter(seat: Seat, things: Vec<Thing>) -> Self {
        let talk = Live::start(TalkReplica { store: shelf(&seat), said: Computes::tab() });
        // The seat says what the store begins with; then the device's things are heard as at any other time.
        …
    }
}

// update
Msg::Talk(msg) => if let Some(room) = stage.room_mut() { room.talk.step(msg) },
Msg::Send(at) => room.talk.step(live::Msg::Write(Update::over::<TalkSaid>([Says::Said { text }]), at)),
Msg::TryNow => room.talk.step(live::Msg::Try),

// subscriptions
let talk = room.talk.sources().map(|slot| Slot::Talk(room.seat.id(), slot), |source| Sub::Talk(room.seat.mail(), source));
own.iter().chain(talk.iter()).map(|(slot, sub)| (slot.clone(), sub.clone())).collect()

// unanswered
room.talk.unanswered()

// view
match room.talk.known() { Ok(known) => messages(known), Err(words) => stopped(words) }
match room.talk.other(&room.them()) {
    Ok(Reach::Here) | Err(_) => None,
    Ok(Reach::Trying(_)) => Some(line("Trying…", [])),
    Ok(Reach::Failed(Fault::Away | Fault::Garbled)) => Some(line(AWAY, [try_now()])),
    Ok(Reach::Failed(Fault::Refused(words))) => Some(line(words, [try_now()])),
}
```

What the talk no longer has, compared with the application at the head of its draft: a view that draws nothing, a `now` part, an act that carries the instant into that part, an `init` with nothing in it, a `Network` with its own `after`, a guess at why a keep was refused, and its own reading of five input shapes.

## 1. What an inner page means

**Meaning.** The shared parts of a state, while they run, are a circuit:

    start : Replica → Live
    step  : Live → Msg → Live            Msg = Write(event, instant) + Undo(instant) + End(wait, out or back) + Try + Heard(what a holder said)
    known, sources, unanswered, device, other : Live → …     readings

`Live<S>` depends on the state `S: Shared` alone. It has no act, view, effects or clock, because none of them are shared. A write is given with its instant, since the program that holds the clock is the one that writes.

`Paged<G>` is `Live<G::State>` together with what `G` adds: the page's own parts, `init`, `act`, `view`, and the instant that `now` reads. So there is one structure, and the page that fills the whole program is built from it. **No declaration of a page changes**: `Page`, `Writes`, `Writing` and `Expresses` stay as they are. The example and the recipes changed in three other places: a store begins with its vocabulary (3c), a kept root says whose it is (3b), and a refused keep is an `Unkept`. The formatter breaks some of those longer lines, so their code is a few lines longer.

**The law.** Let `i` put a talk into a case of the outer state, and let `j`, `k` and `l` put its messages, slots and sources into the outer ones. The outer program is right when

    step (i t) (j m)  = i (step t m)
    sources (i t)     = map k l (sources t)
    unanswered (i t)  = unanswered t

and when a message `j m` changes nothing in a state that has no talk. In words: the talk inside the case does what it does alone. The property test runs one random list of messages through `Live` alone and through a two-case program, and compares every reading after each message. The laws of `Paged` in `crates/viewtree/tests/page.rs` are the ones that it had before `Live`.

**Another talk in the same case.** A person leaves a talk and takes another, and an answer that the first one asked for comes while the second runs. It cannot arrive, when the slot names the talk: `Slot::Talk(id, live::Slot)`. Then the two sources have different slots, so `Subs::diff` stops the first one, `Asks::stop` forgets its handle, and `Asks::resolve` finds nothing for that handle from then on, because a number is never given twice. If the slot names only the holder, both talks have one slot and one handle, and the answer would arrive; so the name of the talk belongs in the slot, and the documentation of `viewtree::live` says it. `what_was_asked_for_one_talk_is_not_heard_by_the_next` in `crates/viewtree/tests/live.rs` holds it. The browser's line to a holder can serve both talks with one object, so `line.ts` opens a new stream for a source with another handle, and drops the answer to what was posted before: "the next source has a stream of its own" in `web/test/line.test.ts`.

**What the maps must be.** `Subs::map(slot, source)` keeps identity and composition, and `diff (map a) (map b) = map (diff a b)`, so putting a talk into a case never restarts a source. That holds when `slot` and `source` are injective and `slot` keeps the order, as the constructor of a case does. Effects are a `Vec` and need no map, and `Node::map` exists.

**Why not `clocked::Circuit`: a page has no tick to give.** It is the same idea, so I tried it: `impl Circuit` and `impl Readout for Live<S>` with `Clock = Events` and `Out = ()`. `replay_is_exact`, `reading_is_pure`, and `locality` on a derived sum all passed on the toy store of `tests/live.rs`. But only a `Runner` makes a tick, and a page cannot own one: `Hosted` asks that a model is `Clone`, and a `Runner` is not, because two copies would both make tick `n`. The trial made a new runner for each step, so every tick was tick 0, and that is not true. The honest place for the tick is `Runtime`, which would hand it to the `update` of every program; that is work of its own. So `Live` keeps the shape (`start`, `step`, readings) and not the trait. What the trial cost beside that:

- **Lines.** `live.rs` and `page.rs` grow by 66 and lose 10. `Circuit` alone is 10 of the 56 more. The rest is `Readout`: it answers with one owned value, so it needs a struct of the five readings with `Debug` and `PartialEq` by hand, and it copies what `known` lends.
- **An application** writes `runner.step(&mut talk, msg)` for `talk.step(msg)`, depends on `clocked`, and has the same trouble with its model.
- **`Paged`** cannot take every step through the trait. A page whose clock is one of its parts reads the instant before each change of one write, and `live::Msg::Write` holds one instant.
- **The derive.** `#[derive(Part)]` on an enum does not fit here. Each variant must hold one part, so the case with nobody needs a circuit that hears nothing (21 lines), and the talk needs a wrapper (25 lines) because a `Part` is lent a store. A `Part` is also a `Reset`, which goes back to rest without an allocation. The rest of a `Live` is the replica it began with, so its reset allocates and `reset_is_fresh` fails. The sum does not have the program's slots, so `locality` does not see the second line of the law, `sources (i t) = map k l (sources t)`, and the test written by hand has to stay.

**A sum, not pages in sequence.** In a sequence, each page ends with the value that starts the next. The application goes back as well as on: a person who leaves can be returned to the talk when the device does not forget it, a link that leads astray keeps the stage below it, and the offer to take someone stands over the same room. Three cases hold the same running talk, so the talk is a value inside cases and no step in a chain. `Parts` on a sum is not needed either. `Live<Talk>` is an ordinary field, and a case that has none cannot name one.

**A talk with no seat.** `Room` has the seat and the talk in one struct, and the one function that makes a `Room` takes a seat. This is a guarantee of the application's module. The library adds that a `Live` cannot be made without its store.

**Reading the host's inputs.** `page::Input::heard` and `page::Reply::stored` are public. Each gives the handle and what was heard, or hands back the outer program's own input. `live::Slot::hears` turns the slot and what was heard into a message, or gives nothing for the slot of an Undo. The outer `Hosted` is then one `match` with two arms for inputs and one for replies.

## 2. What is known of each holder

**Meaning.** For each holder there is one value, which is what its line last said, and whether the person asked for a try after that:

```rust
/// What was wrong with a holder. `W` is why it takes nothing.
pub enum Fault<W> { Away, Garbled, Refused(W) }

/// Where a holder is, as a page reads it.
pub enum Reach<W> { Here, Failed(Fault<W>), Trying(Fault<W>) }
```

`Here` is a holder of which nothing has failed since it last answered. `Trying` is one that the person asked to try again after a fault (`live::Msg::Try`, a press on "Try now"), and it keeps the fault. `W` differs between the device and the others, because they cannot refuse for the same reasons. The device has `Unkept { NoRoom, Barred }`; another holder has its own words. `Live::device` reads as a `Reach<Unkept>` and `Live::other(name)` as a `Reach<String>`. What a holder says is a `Spoken`: `Device(Heard<A, Unkept>)` or `Other(name, Heard<A, String>)`. So a device that answers with a server's words, or a server that is `Barred`, cannot be written, and no program guesses the kind from the words. A host speaks before anybody knows which holder a source is for, so `live::Slot::hears` is the one place where its reason becomes the holder's own, or nothing.

**Who asked for a try.** The page tries again by itself every five seconds, and the person can ask with a press. The two post the same letter, but only the press is something that the person waits for. So a try that nobody asked for reads as `Failed` with its fault, and no page has to know that it runs. The law: *from a fault to the answer that ends it, what is read of it changes only by a press.* `what_is_wrong_with_a_holder_stands_until_it_answers` in `crates/viewtree/tests/live.rs` holds it, for the device and for another holder. `Trying` does not carry a `viewtree::Whose`: then each page would have to draw `Trying(Outside, fault)` as `Failed(fault)`, and could forget to. A press asks every holder that failed, since the person knows of no holder by name.

**Things of the device that do not read.** They are heard like any answer, and the page goes on. The foot says "This device kept something that this page cannot read, so it may be missing here.", which is not the line for a lost connection. A message written then is not shown as kept until the device took it. `a_device_whose_things_do_not_read_is_told_as_that` in `crates/viewtree/tests/page.rs` holds both. `Garbled` comes from an answer whose JSON does not read, and from things that a judged shelf cannot take. A shelf still leaves out, one by one, each thing that is no object of its store, because a device holds the application's own things as well.

This replaces the set `away` and the `Option` `unkept`. Everything that was read from those two is derived:

- `KnownPart::network`, which rows use, is offline from when another holder did not answer, or answered with what does not read, until it answers. A try is not an answer, so "Offline" does not leave and come back at each try.
- When a server refuses the whole letter, the foot says the server's own words while a write waits, and not "Offline": the connection works, and only the server knows the reason.
- The foot's line about a refused keep stands while the device's fault is `Refused`, also while it is asked again, and one of the person's writes has no holder. The line of a device that does not read stands through a try in the same way. So neither line blinks every five seconds.

`Unkept` lives in `viewtree`, and `prosopon::Keeping` is `Kept` or `Unkept(Unkept)`. The words of a refused keep are in `gap`, next to the other words of the foot, and no longer in TypeScript.

**The foot.** `Live` has no view, so it draws none. `Paged` draws the foot. A program that holds a `Live` draws its own, with `gap::pinned` and `gap::line`, and `Live::waits` gives it the words that a page would say. There is no switch to turn the foot off.

## 3. Three faults, and their repairs

**(a) A refused letter closed the stream.** A holder that refused was told `Wait`, and `line.of` closed the stream when no letter followed. The phone then heard nothing until `sources.online` spoke.

`Syncing` has three cases. `Send` posts, `Wait` is for a holder that is `Away`, and `Listen` is for one that refused: the stream stands, nothing is posted, and `sources.online` runs beside it, so a try comes as often as for one that is away. The rule: *a letter that was refused is not posted again until the person or the network asks for a try, and a letter that differs from it is posted at once.* To know that a letter differs, `Listen` holds the letter that was refused, on the Rust side only. A refusal is of one letter, so when the letter becomes another one it is sent at once. A server that judges brings nothing until it is asked, so its source treats `Listen` as `Wait`; a write made after its refusal is sent at once there too.

*It does not post in a circle.* The number of posts is at most the number of tries and of changes of the letter, also when each answer is a refusal and the stream brings things meanwhile. Two tests hold it: `a_letter_is_sent_once_for_each_change_and_each_try` in `crates/viewtree/tests/live.rs`, for what the program tells the line, and "a refused letter is posted again only for a try" in `web/test/line.test.ts`, for what the line posts, in every order of five steps. A refusal of a letter that the program no longer sends is not told: the line posts the letter that there is now.

*What ends a refusal.* The holder takes a letter, or nothing is left to give it. What the holder brings meanwhile, such as the other person's message, ends an `Away` or a `Garbled`, because it shows that somebody is there and can be read, but it does not end a refusal. That holds while the letter rests, while the page asks again, and while the person's press waits. The store knows which kind of answer came, so `Store::join` returns `Joined::Took` or `Joined::Brought`. Whether anything is left to give is `Store::gives` of the letter: for a person or a device a letter that names no thing gives nothing, and for a server one with no write. Another holder can bring that about, such as this device when another tab gave the same writes, so it is read from the letter and not from the answer. Without it a refusal could stand for ever, because an empty letter is not posted and gets no answer. A later fault takes the place of a refusal, as it does of any fault: when the connection then drops, the holder is `Away`, and the refusal is read again when the holder refuses again. `what_is_wrong_with_a_holder_stands_until_it_answers` holds all of this.

A holder whose answer does not read is told `Wait`, because only a new stream brings all of its things again.

**(b) `line.kept` kept everything as `Outside`.** One call of `device.keep` took one `whose` for all its roots, and a letter to the device holds both persons' writes. Two calls would not be one transaction. So `prosopon::Root` says whose it is, `Shelf` fills it in, and neither `Effect::Keep` nor `device.keep` takes a `whose`. The person's are the writes that `Shelf` counts as their own, with the signatures of those, and another tab shows them as theirs. `what_the_device_is_to_keep_says_whose_it_is` in `crates/prosopon-store/tests/signed.rs` holds it. A letter to another person is signed by this program, so it says `Person`; a `Carrier` chooses what it posts, and `whose` is for the device alone.

**(c) A shelf among people cannot fail to open.** The vocabulary is parsed once, where the program starts, and `Shelf::among` takes the admitted value, so it returns a `Shelf`. A page with a declared schema admits it when it reads its flags, which can already fail; the application passes `Constructors::default()`. `Shelf::open`, for a page with a server, and `Office` take it in the same way.

## 4. "Device took": 18 ms against 3.4

The two figures measure different things. The 3.4 ms are of `Paged::update` alone. The application's 18 ms is the whole step of the runtime. Most of the difference **is in the library**.

The parts of one step were timed in the application's own test, at 1,000 messages, native and in a release build. That machine is slower than the one that measured 18, so read the shares and not the sums. "Shared" is the same run with the parts of the signed shelf behind an `Rc`, tried in a scratch copy. Each figure is from two runs.

| part of the step | now, ms | shared, ms | whose |
|---|---|---|---|
| the model is copied before the update | 6.2–6.9 | 0.8–1.0 | library |
| update: letters, own writes, fold | 6.3–6.6 | 8.1–8.4 | both |
| view | 2.8–3.3 | 2.6–2.7 | application |
| the rows of the new view are built | 4.8–5.0 | 4.4–5.2 | application, mostly |
| paint and tell | 1.6–1.8 | 1.7–1.8 | library |
| the older model is dropped | 5.6–6.3 | 2.2 | library |
| whole step, as the test reports it | 29–33 | 25.2–25.6 | |

- **The copy and its drop are about 40 % of the step.** `Runtime::heard` keeps the model from before the update, in case the new picture has to wait. Nearly all of the model is the shelf, and a clone of the shelf copies every object and proof.
- **Repair 1: share what does not change.** The objects and proofs go behind an `Rc`, and a part is copied when it changes. "Device took" leaves the held objects as they were and changes the device's part only, so that one part is still copied. This moves some of the copy into the update, which is why the update grows. In the trial the whole step fell by about a fifth, and the tests of `prosopon-store` pass. To remove the last copy, Prodrome's `Dag` would have to share its structure, which is a change to another repository.
- **Repair 2: make a letter only for the holder it concerns.** `Store::letters` makes and signs the letter of every holder on each answer. In a profile of 200 messages this was about a sixth of the step. An answer of the device changes no letter to the other person. This repair was not tried: it needs a statement from the store of which holders an answer touched, and a cache is not wanted.
- **The application's own share.** Its row names, made as hexadecimal text for each row on each view, were about a sixth of the step in the same profile.

Neither repair is built. Repair 1 is measured; repair 2 is an estimate. Neither is known to bring the step down to 5 ms, which is what the build before the page took.

## What went

`Life`, the set `away` and the `Option` `unkept`, the public `Model::known` on a page (now `Live::known`), `Recorded::vocabulary`, `whose` on a keep, `device.NOT_KEPT`. In the application: the empty view, `now`, `Write`, `Network` and `after`, the guess at `NoRoom`, and the arms that read the host's inputs.

What hid the device's line until the seat was kept goes as well, since the seat and the talk are now one letter.

## A page's own facts

Some things belong to one page and are not shared: whose seat it is in a talk, and how far it has read its mailbox. All of them together are one value with a join and a least value (`prosopon::Facts`). A device holds a set of things, and `Facts::of` reads the value from it: the value of two sets together is the join of their values. So a device with an earlier seat and a later one reads as the later one, and removing the earlier one only frees space.

`prosopon_store::Alongside` is the product of a store and such a value. The second half has one holder, the device. The device's letter holds what the store says that it lacks, and all the roots of the value if it is not known to have every one. `Live` handles it like any letter, so there is one write, one refusal and one word about it. `Live::facts` reads the value, and `Live::learn` joins more in. What another tab kept is joined in when the device says it, and nobody is told separately: a program that must act on it compares the value with what it was built from.

The page that opens again is as it was after one of its updates. `crates/simulator/tests/room.rs` closes such a page at any point of a schedule and checks this. A delivery can reach a page as two updates, its letters and then its place in the mailbox, and the device may keep the state between them. The place is then the earlier one, and the letter comes again.

What a full phone refuses, it refuses whole. A small seat used to be kept also when the talk was refused. A program that puts one talk in the place of another begins the second with `Live::on_the_device_of` the first: the device is the same one, so its refusal stands until it takes something of the second, and the person is told once.

## The six questions

1. **Meaning.** `Live` is a circuit from messages to what is known; `Reach` is the last word of one line.
2. **Already there.** `Paged` had this circuit inside it, private. The kind of a refused keep was known in the browser, and turning it into words lost it.
3. **Law.** The case is a homomorphism, above. `Subs::map` commutes with `diff`.
4. **By construction.** A device cannot refuse in a server's words. A case without a `Live` has no sources of one.
5. **What goes.** The list above.
6. **Language.** `live::Msg` is the one language of the shared parts, and `step` its one interpreter. `Paged` and the outer program both use it.

## What the person sees

An ordinary page: "Offline" stands until the server answers, where it left and came back at each try, and a server that refuses the whole letter is told in its own words at the foot, where the page said "Offline". The rest is as before. In the talk:

| state | what the person sees |
|---|---|
| before | the box and "Send" |
| just tapped | the message in the list, and the box empty |
| on its way | the same |
| kept, and the relay out of reach | "away", in the application's words, with "Try now" |
| tried again by the page itself | the same words, which stand still |
| "Try now", tapped | "Trying…", until the relay answers or fails |
| the relay refuses the letter | "Not sent." with "Try now"; **new:** the other person's messages still come in, and "Not sent." stands until the relay takes the letter |
| the device keeps nothing | that there is no room, or that the browser does not let it, never the wrong one of the two |
| done | "Arrived" |
| undone | a message has no undo |
| the same talk in a second tab | **new:** my message is mine there too |

## Two simplicities

*Behavior:* simpler. A refusal no longer makes the phone deaf without saying so, and a message is mine in each tab. The one new line is that of a device whose things do not read. *Code:* the application gets shorter and the library has one structure where it had a private one. `Syncing` gets one case, and `Root` one field.

## Not in it

- An act that is refused and leaves the page as it was. A seal that fails still ends the page, and the documentation of `Page::act` says so.
- A line that posts what is new while a letter is on its way, and a time limit for a post. The application asks for both. A `Carrier` already promises to settle in limited time, so the limit belongs to it.
