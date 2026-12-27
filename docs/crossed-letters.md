# Two letters that cross

Design note. The exchange between two programs took the order in which letters arrive for the order in which they were written, so a message could stay away until somebody opened the page again. This note says what a report means, what a reader can know about the order of two reports, and where the repair is.

The repair is in the Prodrome, from revision `7228b7a21179b530ed0c3ec4302b356f19797dcb`, which this repository pins (entry 30 of its `docs/UPGRADING.md`). "Before" in this note is revision `204835c29139afb3cd29beeb871690ad62fd21b8` and the code here that stood on it.

## 1. The fault

The simulator found two orders of events in which a message stayed away. Both are tests in `crates/simulator/tests/letters.rs`.

1. `a_letter_that_crossed_the_opening_of_its_reader_is_sent_again`. Ada's message reaches the relay while nobody listens. Bo opens and says that he has nothing. Ada hears that first, and then the word that the relay took her message. `Exchange::carried` counted the message as told since Bo began. It was sent before.
2. `a_late_letter_does_not_hide_what_a_reload_lost`. Bo's page sends a letter, loses its store in a reload, and sends another. The first letter arrives last. It says that Bo has the message, and `Peer::hear` took it as what Bo has now.

## 2. What the words mean

**A run** is one life of a program, from its start until it ends or loses its store. While it lives it only gains objects, so what it once said that it holds stays true of it. A program that takes an object out of its store starts a new run. There is one exception: `Shelf` drops a write that the server refused, and it needs no new run, because its server keeps no account of what the page said.

**A place** is a point in the history of a run: the name of the run, and the number of one of its letters.

**A report** means: *run `w`, at its letter `n`, held these objects, and had heard these places of yours.* The first half stays true for as long as `w` lives. The second half is new. Before, a report said what its writer held, and not when.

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

**Left out does not mean dead.** Two tabs can live at once with one key, and then both runs live. If only one of them hears my letter and answers, I leave the other out: I owe it nothing until its next letter. It is in again when it begins, which it does when it connects, when it writes, and when its clock finds that it owes something. A tab that owes nothing and hears nothing lacks what I wrote until it begins. Before, it was so too, when one account stood for the whole key.

## 4. Why the repair is in the Prodrome

Before:

- `Peer::hear` let every report that begins replace what was heard before. That is the fault, in the library.
- `Report` had no field that states an order, and it is signed as a whole. A place added in `prosopon-store` would have been a second report around the first.
- `SPEC.md` §3, law 272 and `docs/design-exchange.md` named the fault and accepted it: "The next letter of either one that begins starts the exchange again."
- `Exchange::owed` in `prosopon-store` asks `Peer` what is lacking. A filter in front of `Peer::hear` would have kept a second account of what the other program said.

Fault 1 was in `prosopon-store`, but its repair needs the number of a letter, which `Report` did not have.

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
| 285, new | The order of arrival says nothing: letters that a holder hears one after another, with no letter of its own between, give the same knowledge in every order. They can be from any number of runs. |
| 272, stronger | A lost store is sent again, and an old letter hides no loss. Before, the test showed that an old letter *can* hide one. |
| 279, with stores that are lost on the way | One that begins gets what is owed. One case needs one more letter: an object can arrive in a letter from before the loss of a store. That is like a write by its reader, who then owes it, and the other gets it when that reader begins again. |
| 280, for each run | The answers end. After the last letter that begins has arrived, a holder of a history of `n` objects sends at most `2n + 1` answers to each run that it hears, and at most `n + 1` after the last new object. |

**The laws of the simulator hold with that case in 279.** They say that every open page has everything in the end, also what a late letter brought. `System::settle` opens every line again first, and then the letters of each place arrive in the order in which they were sent. So a letter from before a loss arrives before the one that begins from the same place, and the answer to that one brings back what the place lost.

## 6. What changed here

- `crates/prosopon-store/src/run.rs`: `Run` is the name of a run. A program parses it once, from the flags of the page or from the first argument of the office.
- `crates/prosopon-store/src/people.rs`: `Exchange` keeps the number of its own last letter when the other program last began, and `carried` counts a letter only if its number is higher. `Writer` holds the run. A letter that follows one that was carried is an `Answer` to one run that was heard. A run that it does not answer is told more than it needs, and never less. While no run was heard there is nothing to answer, and the letter begins. A program that is not in the shelf's list is forgotten when its line opens again, and the numbers of the letters to it start again, so each such meeting is a run with a name of its own. A program that the shelf does not list is met like any other: the first letter to it begins. Before, the shelf only answered it, so what was lost to it while its line was closed stayed away. `a_write_to_a_stranger_that_was_lost_goes_with_the_next` in `tests/signed.rs` shows that order, because the simulator has no program that is not listed.
- `crates/prosopon-store/src/office.rs`: `Office::open` takes its run. An office that comes back from an old copy is a new run, and the pages send it again what the copy lacks. The number of a place is the number of texts that the office holds. Two answers can have the same number and state different names. That does no harm, because an office keeps no `Peer`: it makes one for each request.
- `crates/prosopon-store/src/shelf.rs`: a shelf's `Writer` has its run. A page that would say the same letter again keeps the letter's number.
- `web/src/prosopon/seed.ts`: `seed.drawn` gives 32 random bytes. Each page draws its run there at each load and does not keep it, and the talk and the board draw the seeds of their keys there too, where each had its own copy.
- `crates/simulator`: `World::flags` hears which page of the schedule it opens, so the simulated page has a new run at each load, and one schedule is still one run of the test.
- `crates/prosopon-store/tests/shelf.rs` has one new test: an office that comes back from an old copy gets the write again. No law of `letters.rs` has an office in it.

**What the laws still leave out.** `all_read_the_same_once_everything_arrived`, with two tabs of Ada and one page of Bo, drops the moves in which a device refuses. It did so before this change too. `all_read_the_same_also_on_a_device_that_refuses` has those moves, with one page each. With two tabs *and* a refusing device, a message can stay in one tab: the device did not keep it, Bo's page is closed, and no path leads from one tab to the other. That has another cause than the order of letters, and it was so before this change.

## 7. What the person sees

A message that stayed away arrives. The page has no new state and no new word, and there is nothing new to tap.

## 8. The questions before a concept

The new concepts are the run and the place.

1. **Meaning.** A place is a point in one program's history. A report is what was true at that point.
2. **Already there.** The number of a letter is already there: the writer knows how many letters it wrote, and the report lost it. The name of the run is not there, and section 3 says why it must be made.
3. **Law.** Hearing is a join, so it does not depend on order: law 285.
4. **By construction.** A caller cannot tell the library in which order letters were written, and need not. It must give a fresh name for each run: a page at each load, an office at each start. The type `Run` keeps an actor's name or an empty text from standing there. The library cannot check that the name is fresh, because it has no memory from before and no source of chance.
5. **What goes.** The rule that a report that begins replaces the earlier ones, the special rule for the `both` of the first answer, the sentence in the specification that accepted a hidden loss, and here `answered_at_once`, the line about opening once and both `#[ignore]` lines.
6. **Language.** None is hidden here. The simulator has the language of the schedules already, and this change adds no term to it.

**Simple behavior.** One thing less to know: a message does not wait for somebody to open the page again. **Simple code.** One rule, join, stands where there were three rules about which report replaces what. `Peer` holds more: an account for each run, where it had one.

**What the abstraction is worth.** One law now says what the exchange knows from letters in any order. Nobody can write a reader that believes a late report over a newer one. The laws of the simulator take in the orders in which letters cross and in which a page opens again, which they left out. Section 6 says which moves they still leave out. The author of the next program must give a name for each run. A reader of `Peer` must hold in mind that the other program is a set of runs.

## 9. What was refused

- *The newest report of a run replaces the older ones.* An older answer can state names that a newer one leaves out. Law 269 found it.
- *One answer for all runs that may live.* With a limit on the size of a letter, that answer can equal the last one, is then not sent, and the dead run is never left out. Law 279 found it.
- *A timer that asks again, or an acknowledgement of each acknowledgement.* The first hides the fault, and the second does not end.
- *Forgetting a run that was left out.* A late letter of it would count as the first letter of a new run. Its entry stays while the program runs, so a page that has been open for months keeps one for each time that the other page was opened.

## 10. How the build differed from the first design

The first design had the newest report of a run replace the others, and one answer for all runs. The laws refused both, as section 9 says. `pass`, and the rule about my own letter's number, came later, when a trial met `Shelf`, whose letters are computed and not sent at once.

Two things came from a reader who had not written the change. `heard` was a set of places in both constructors, so a report could name two places of one run, and an answer could answer nobody. And the office was one run for ever, named after its first object, so an office that came back from an old copy was taken for the one that held more. A run for each *answer* was tried before that, and a test of `shelf.rs` refused it: a page at rest wrote a new letter at every answer. A run for each start passes both tests.
