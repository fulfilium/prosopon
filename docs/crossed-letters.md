# Two letters that cross

Design note. The exchange between two programs takes the order in which letters arrive for the order in which they were written, so a message can stay away until somebody opens the page again. This note says what a report means, what a reader can know about the order of two reports, and where the repair belongs.

The repair belongs in the Prodrome. It is written as a diff against the revision that this repository pins, `204835c29139afb3cd29beeb871690ad62fd21b8`, in [crossed-letters.diff](crossed-letters.diff). Nothing in this repository's code changes until that revision is replaced. The change that takes the new revision deletes the diff.

## 1. The fault

`crates/simulator/tests/letters.rs` keeps two orders of events that fail. Both tests are ignored, and `cargo test -p simulator --test letters -- --ignored` shows both failing.

1. `a_letter_that_crossed_the_opening_of_its_reader_is_sent_again`. Ada's message reaches the relay while nobody listens. Bo opens and says that he has nothing. Ada hears that first, and then the word that the relay took her message. `Exchange::carried` counts the message as told since Bo began. It was sent before.
2. `a_late_letter_does_not_hide_what_a_reload_lost`. Bo's page sends a letter, loses its store in a reload, and sends another. The first letter arrives last. It says that Bo has the message, and `Exchange::hear` hands it to `Peer::hear`, which takes it as what Bo has now.

## 2. What the words mean

**A run** is one life of a program, from its start until it ends or loses its store. While it lives it only gains objects, so what it once said that it holds stays true of it. A program that takes an object out of its store starts a new run. There is one exception: `Shelf` drops a write that the server refused, and it needs no new run, because its server keeps no account of what the page said.

**A place** is a point in the history of a run: the name of the run, and the number of one of its letters.

**A report** means: *run `w`, at its letter `n`, held these objects, and had heard these places of yours.* The first half stays true for as long as `w` lives. The second half is new. A report today says what its writer held, and not when.

**Reports of one run join.** What a run is known to hold is the union of what it reported, and the newest place of each. The union does not depend on the order of its parts, and a part that comes twice adds nothing. So a late report of one run needs no rule.

**What the other program holds** is a fact about the run that lives now. Where the reader does not know which of two runs that is, it can count on what *both* hold, and on no more. That sends too much and never too little.

**Carried** means: *of my letters that I wrote after the other program last began to me, the ones that the line took.* The order between my own letter and a report that I heard is an order of events in my own program, so I know it without asking anybody. The fault was to use the moment at which the relay's word arrived in place of the letter's own number.

## 3. Which order a reader can know

| Two reports | The reader knows the order from |
|---|---|
| of one run | their numbers |
| of two runs `w` and `v` | a letter of its own: if `w`'s report arrived, then I wrote `L`, and `v` says that it heard `L`, then `v` lived after all that `w` said to me |
| of two runs, with no such letter | nothing; there is no order that it could know, and it keeps both |

The second row is Lamport's "happened before". No wall clock takes part.

**A page that reloads, on a device that refused to keep, has forgotten that it ran before.** It cannot say "I am the second". Two facts replace that sentence:

- *It is another run.* The page makes a name of 32 random bytes when it loads, and does not keep it. This is the fact that a report must carry, because nothing that the exchange has already can stand for it. The count of my letters that the writer had heard does not serve alone: an old letter can have heard more of them than the first letter after the reload. A hash of the writer's last report does not serve: two runs that start empty have the same one. A counter on the device does not serve: the device is what refused.
- *It is the later run.* This the reader works out. My next letter goes to both runs. The one that lives answers and says that it heard it. The other is then left out.

Until that answer comes, the reader owes the new run what the new run lacks, whatever the old letter said. That is all that fault 2 needs.

**Left out does not mean dead.** Two tabs can live at once with one key, and then both runs live. If only one of them hears my letter and answers, I leave the other out: I owe it nothing until its next letter. It is in again when it begins, which it does when it connects, when it writes, and when its clock finds that it owes something. A tab that owes nothing and hears nothing lacks what I wrote until it begins. That is so today also, where one account stands for the whole key.

## 4. Where the repair belongs

In the Prodrome. At the pinned revision:

- `Peer::hear` lets every report that begins replace what was heard before. That is the fault, in the library.
- `Report` has no field that states an order, and it is signed as a whole. A place added in `signed.rs` would be a second report around the first.
- `SPEC.md` §3, law 272 and `docs/design-exchange.md` name the fault and accept it: "The next letter of either one that begins starts the exchange again."
- `Exchange::owed` in `signed.rs` asks `Peer` what is lacking. A filter in front of `Peer::hear` would keep a second account of what the other program said.

So the work here stops at the diff, as the brief asks. Fault 1 is in `signed.rs`, but its repair needs the number of a letter, which `Report` does not have until then.

## 5. The change in the Prodrome

```rust
/// The letter number `at` of the run `run`.
pub struct Place { pub run: Hash, pub at: u64 }

pub enum Report {
    /// `heard`: for each run of yours, the newest of its letters that I heard.
    Begin { place: Place, heard: BTreeMap<Hash, u64>, both: BTreeSet<Hash>, more: BTreeSet<Hash> },
    /// `heard`: the one letter that this answers.
    Answer { place: Place, heard: Place, both: BTreeSet<Hash>, more: BTreeSet<Hash> },
}

impl Peer {
    pub fn new(run: Hash, reached: impl IntoIterator<Item = Hash>) -> Peer;
    pub fn answer(&mut self, to: Hash, …) -> Result<Option<Letter>, _>;
    pub fn pass(&mut self) -> Place;
    // hear, begin, owes, names, reached: as before
}
```

- `Peer` keeps one joined account for each run of the other program. `hear` joins a report into the account of its run, whether it begins or answers.
- `both` in a report is a statement about me. It counts only where the report had heard my present run, because I can have lost my store too.
- A letter that begins goes to every run that is not left out, and `heard` has one number for each. An answer goes to the one run whose letter arrived, and `heard` is that one place. Two numbers for one run, or an answer to nobody, cannot be written.
- `pass` is for a program that computes its letters as a function of its state, as `Shelf` does. Without it, two different letters could have one number.
- There is one form on the wire. The old one is refused.

The laws, in the Prodrome's numbering:

| Law | What it says |
|---|---|
| 284, new | The order of arrival says nothing: letters that a holder hears one after another, with no letter of its own between, give the same knowledge in every order. They can be from any number of runs. |
| 272, stronger | A lost store is sent again, and an old letter hides no loss. Before, the test showed that an old letter *can* hide one. |
| 279, stronger | One that begins gets what is owed, now also where stores are lost on the way. |
| 280, as it was | The answers end, within the same number of letters. |

## 6. What then changes here

This is for the change that takes the new revision. A trial copy of this repository did it, and its diff is a comment on the pull request that adds this note.

- `crates/prosopon-store/src/signed.rs`: `Exchange` keeps the number of its own last letter when the other program last began, and `carried` counts a letter only if its number is higher. `Writer` holds the name of the run. A letter that follows one that was carried is an `Answer` to one run that was heard. A run that it does not answer is told more than it needs, and never less. While no run was heard there is nothing to answer, and the letter begins. The comments that say what a report counts as told change with it.
- `crates/prosopon-store/src/office.rs`: `Office::open` takes the name of its run, one for each start. An office that comes back from an old copy is then a new run, and the pages send it again what the copy lacks. The number of a place is the number of texts that the office holds. Two answers can have the same number and state different names. That does no harm, because an office keeps no `Peer`: it makes one for each request.
- `crates/prosopon-store/src/shelf.rs`: a page that would say the same letter again keeps the letter's number. `Shelf::new` names its run after its actor in the trial, so two tabs of one actor have one name. That does no harm for the same reason: the office forgets the account after each request. The change that takes the new revision gives it a name for each load, as the chat has.
- Who opens an office gives the name: `crates/prosopon-recipes/src/office.rs` and `src/lib.rs`, `crates/prosopon-example/src/office.rs`, `crates/components/examples/shared_list.rs`, and `web/src/recipes/main.ts`.
- `web/src/talk/main.ts` makes the name of the page's run at each load: 32 random bytes, which it does not keep.
- `docs/shelf-holders.md` says that the last report is not part of the join. It is part of it then, for each run.
- `crates/simulator/tests/letters.rs`: both `#[ignore]` lines go, and `answered_at_once` goes, and the line that keeps a page from being opened twice goes.
- `crates/prosopon-store/tests/shelf.rs` gains one test: an office that comes back from an old copy gets the write again. No law of `letters.rs` has an office in it.

**What the laws still leave out.** `all_read_the_same_once_everything_arrived`, with two tabs of Ada and one page of Bo, drops the moves in which a device refuses. That line is on master, and it stays. `all_read_the_same_also_on_a_device_that_refuses` has those moves, with one page each. With two tabs *and* a refusing device, a message can stay in one tab: the device did not keep it, Bo's page is closed, and no path leads from one tab to the other. That has another cause than the order of letters, and it is so before this change and after it.

## 7. What the person sees

A message that stayed away arrives. The page has no new state and no new word, and there is nothing new to tap.

## 8. The questions before a concept

The new concepts are the run and the place.

1. **Meaning.** A place is a point in one program's history. A report is what was true at that point.
2. **Already there.** The number of a letter is already there: the writer knows how many letters it wrote, and the report lost it. The name of the run is not there, and section 3 says why it must be made.
3. **Law.** Hearing is a join, so it does not depend on order: law 284.
4. **By construction.** A caller cannot tell the library in which order letters were written, and need not. It must give a fresh name for each run: a page at each load, an office at each start. The library cannot check that, because it has no memory from before and no source of chance.
5. **What goes.** The rule that a report that begins replaces the earlier ones, the special rule for the `both` of the first answer, the sentence in the specification that accepts a hidden loss, and here `answered_at_once`, the line about opening once and both `#[ignore]` lines.
6. **Language.** None is hidden here. The simulator has the language of the schedules already, and this change adds no term to it.

**Simple behavior.** One thing less to know: a message does not wait for somebody to open the page again. **Simple code.** One rule, join, stands where there were three rules about which report replaces what. `Peer` holds more: an account for each run, where it had one.

**What the abstraction is worth.** One law now says what the exchange knows from letters in any order. Nobody can write a reader that believes a late report over a newer one. The laws of the simulator take in the orders in which letters cross and in which a page opens again, which they left out. Section 6 says which moves they still leave out. The author of the next program must give a name for each run. A reader of `Peer` must hold in mind that the other program is a set of runs.

## 9. What was refused

- *The newest report of a run replaces the older ones.* An older answer can state names that a newer one leaves out. Law 269 found it.
- *One answer for all runs that may live.* With a limit on the size of a letter, that answer can equal the last one, is then not sent, and the dead run is never left out. Law 279 found it.
- *A timer that asks again, or an acknowledgement of each acknowledgement.* The first hides the fault, and the second does not end.
- *Forgetting a run that was left out.* A late letter of it would count as the first letter of a new run. Its entry stays while the program runs, so a page that has been open for months keeps one for each time that the other page was opened.

## 10. How the build differed from the first design

The first design had the newest report of a run replace the others, and one answer for all runs. The laws refused both, as section 9 says. `pass`, and the rule about my own letter's number, came later, when the trial met `Shelf`, whose letters are computed and not sent at once.

Two things came from a reader who had not written the change. `heard` was a set of places in both constructors, so a report could name two places of one run, and an answer could answer nobody. And the office was one run for ever, named after its first object, so an office that came back from an old copy was taken for the one that held more. A run for each *answer* was tried before that, and a test of `shelf.rs` refused it: a page at rest wrote a new letter at every answer. A run for each start passes both tests.
