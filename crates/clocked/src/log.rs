//! The state of a set of events that still come in at any place: `docs/late-values.md` says what it means.

use std::collections::VecDeque;

/// The left fold of `step` over a set of events in the order of their keys. An event may come at any place, and
/// [`advance`](Log::advance) corrects the states after it, at most so many steps at a time.
///
/// The state depends on the events and not on the order in which they came, as long as none of them was refused.
pub struct Log<K, E, S> {
    step: fn(S, &E) -> S,
    room: usize,
    /// The fold of the events that are forgotten. Each of them was before `open`.
    settled: S,
    /// The key of the last of them.
    forgotten: Option<K>,
    open: K,
    /// The events held, by ascending key.
    events: VecDeque<(K, E)>,
    /// A state for each place in `events`. The first `right` are the fold of all events up to theirs. Those from there to
    /// `front` were folded before some event came late or moved. Those from `front` on say nothing yet.
    states: VecDeque<S>,
    right: usize,
    front: usize,
    /// How many steps it took since it was last right at every place.
    taken: usize,
}

/// The state at a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Now<S> {
    /// The fold of every event up to the key.
    Whole(S),
    Behind(Behind<S>),
}

/// What a [`Log`] knows at a key when it has not yet folded every event up to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Behind<S> {
    /// The fold of the events as they were when it was made: without those that came late since then, and with those that
    /// moved since then where they stood. It is that of the newest state when nothing after it is folded yet.
    pub was: S,
    /// So many steps were taken since the log was last whole. If nothing more came, twice its room would be enough. If
    /// it goes on growing above that, the steps are too few for what comes in.
    pub taken: usize,
}

/// Why an event is not in a [`Log`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// Its place is settled.
    Settled,
    /// An event with its key is there.
    Twice,
    /// The log holds as many events as it can. It forgets those that are settled once they are folded.
    Full,
}

impl<K: Ord + Copy, E: PartialEq, S: Copy> Log<K, E, S> {
    /// The log with no event, which hears those from `open` on and holds at most `room` of them. It allocates here and never
    /// again.
    #[must_use]
    pub fn new(start: S, open: K, room: usize, step: fn(S, &E) -> S) -> Self {
        Self {
            step,
            room,
            settled: start,
            forgotten: None,
            open,
            events: VecDeque::with_capacity(room),
            states: VecDeque::with_capacity(room),
            right: 0,
            front: 0,
            taken: 0,
        }
    }

    /// The state after the first `count` of the events held.
    fn after(&self, count: usize) -> S {
        count
            .checked_sub(1)
            .map_or(self.settled, |last| self.states[last])
    }

    /// Put an event at its place. It takes no step, and moves the events on the shorter side of the place.
    pub fn insert(&mut self, key: K, event: E) -> Result<(), Refused> {
        if key < self.open {
            return Err(Refused::Settled);
        }
        let Err(at) = self.events.binary_search_by_key(&key, |&(key, _)| key) else {
            return Err(Refused::Twice);
        };
        if self.events.len() == self.room {
            return Err(Refused::Full);
        }
        self.states.insert(at, self.after(at.min(self.front)));
        self.events.insert(at, (key, event));
        if at < self.front {
            self.front += 1;
        }
        self.right = self.right.min(at);
        Ok(())
    }

    /// Replace each event that is not settled by `place(event)`, and answer how many of them it refused: those that are now
    /// not after every settled event, and all but one of those that are now at one key. They are no longer in the log. One that
    /// is now before the point of [`settle`](Log::settle), but after every settled event, stays and is settled.
    ///
    /// It takes no step, but it looks at every event held and sorts them. The states that are not right any more stay as they
    /// were folded, at their places: if it refused none, then where `m` of the events held are up to a key, `was` is the state
    /// that stood at the `m`th place before. If it refused some, `was` is one of those states or what is settled.
    #[must_use = "the events that it refused are gone"]
    pub fn moved(&mut self, place: impl Fn(&E) -> (K, E)) -> usize {
        let held = self.events.len();
        let newest = self.after(self.front);
        self.states
            .range_mut(self.front..)
            .for_each(|state| *state = newest);

        let open = self.open;
        let settled = self.events.partition_point(|&(key, _)| key < open);
        let sealed = settled
            .checked_sub(1)
            .map_or(self.forgotten, |last| Some(self.events[last].0));
        // The first place whose event changes, the least key that one changes to, and the last key that is folded.
        let mut first = held;
        let mut least = None;
        let mut folded = None;
        let events = self.events.make_contiguous();
        for (at, event) in events.iter_mut().enumerate() {
            if at >= settled {
                let new = place(&event.1);
                if new != *event {
                    first = first.min(at);
                    least = Some(least.map_or(new.0, |least: K| least.min(new.0)));
                    *event = new;
                }
            }
            if at < self.front {
                folded = folded.max(Some(event.0));
            }
        }
        let open_events = &mut events[settled..];
        open_events.sort_unstable_by_key(|&(key, _)| key);
        let early = open_events.partition_point(|&(key, _)| Some(key) <= sealed);
        self.events.drain(settled..settled + early);
        let mut stays = None;
        self.events
            .retain(|&(key, _)| stays.replace(key) != Some(key));

        let up_to = |key| self.events.partition_point(|&(other, _)| other < key);
        let changed = least.map_or(held, |least| up_to(least).max(settled));
        self.right = self.right.min(first).min(changed);
        self.front = self.events.partition_point(|&(key, _)| Some(key) <= folded);
        let refused = held - self.events.len();
        self.states.drain(self.right..self.right + refused);
        self.mark_whole();
        refused
    }

    /// Take at most `n` steps: first to the newest event, then from the first state that is not right. `advance(a)` and then
    /// `advance(b)` is `advance(a + b)`.
    pub fn advance(&mut self, n: usize) {
        for _ in 0..n {
            let held = self.events.len();
            if self.right == held {
                return;
            }
            let at = if self.front < held {
                self.front
            } else {
                self.right
            };
            self.states[at] = (self.step)(self.after(at), &self.events[at].1);
            self.front = self.front.max(at + 1);
            if at == self.right {
                self.right += 1;
            }
            self.taken += 1;
            self.mark_whole();
        }
    }

    fn mark_whole(&mut self) {
        if self.right == self.events.len() {
            self.taken = 0;
        }
    }

    /// Refuse what comes from before `open` from now on, and forget the events before it that have the right state. Those that
    /// have not are forgotten by a later call. No state at `open` or after it changes.
    pub fn settle(&mut self, open: K) {
        self.open = self.open.max(open);
        while self.right > 0 && self.events[0].0 < self.open {
            self.settled = self.states[0];
            self.forgotten = self.events.pop_front().map(|(key, _)| key);
            self.states.pop_front();
            self.right -= 1;
            self.front -= 1;
        }
    }

    /// The state at `key`. What is forgotten counts at every key, so ask at none before what is settled.
    #[must_use]
    pub fn at(&self, key: &K) -> Now<S> {
        let count = self.events.partition_point(|(other, _)| other <= key);
        if count <= self.right {
            Now::Whole(self.after(count))
        } else {
            Now::Behind(Behind {
                was: self.after(count.min(self.front)),
                taken: self.taken,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::collections::BTreeMap;
    use std::collections::btree_map::Entry;

    use proptest::prelude::*;

    use super::{Behind, Log, Now, Refused};
    use crate::laws::allocations;

    const ROOM: usize = 24;
    const LAST: u16 = 90;

    /// An event as these tests write it: its key and its number.
    type Event = (u16, u16);

    /// The events that were folded, each as it was then.
    #[derive(Clone, Copy, Debug, PartialEq)]
    struct List {
        count: usize,
        events: [Event; ROOM],
    }

    const NONE: List = List {
        count: 0,
        events: [(0, 0); ROOM],
    };

    impl List {
        fn of(events: impl IntoIterator<Item = Event>) -> Self {
            events
                .into_iter()
                .fold(NONE, |list, event| append(list, &event))
        }

        fn events(&self) -> &[Event] {
            &self.events[..self.count]
        }
    }

    thread_local! {
        static STEPS: Cell<usize> = const { Cell::new(0) };
    }

    /// The one step of these tests. It forgets nothing.
    #[expect(clippy::trivially_copy_pass_by_ref, reason = "a log lends the event")]
    fn append(mut list: List, event: &Event) -> List {
        STEPS.set(STEPS.get() + 1);
        list.events[list.count] = *event;
        list.count += 1;
        list
    }

    fn log(room: usize) -> Log<u16, Event, List> {
        Log::new(NONE, 0, room, append)
    }

    fn state(now: Now<List>) -> List {
        match now {
            Now::Whole(state) | Now::Behind(Behind { was: state, .. }) => state,
        }
    }

    /// Three clocks, each set forward by so much. Events of two clocks never meet on a key.
    type Clocks = [u16; 3];

    fn key(clocks: Clocks, event: u16) -> u16 {
        event + 3 * clocks[usize::from(event % 3)]
    }

    #[derive(Clone, Copy, Debug)]
    enum Act {
        Come(u16),
        Advance(usize, usize),
        Settle(u16),
        Move(Clocks),
    }

    fn come() -> impl Strategy<Value = Act> {
        (0..60_u16).prop_map(Act::Come)
    }

    fn advance() -> impl Strategy<Value = Act> {
        (0..6_usize, 0..6_usize).prop_map(|(a, b)| Act::Advance(a, b))
    }

    fn act() -> impl Strategy<Value = Act> {
        prop_oneof![
            4 => come(),
            3 => advance(),
            1 => (0..50_u16).prop_map(Act::Settle),
            2 => prop::array::uniform3(0..8_u16).prop_map(Act::Move),
        ]
    }

    proptest! {
            #![proptest_config(ProptestConfig::with_cases(1000))]

            /// Order, settling and bound: whatever happened, a whole state is the fold of the plain sorted set, what is refused
            /// depends on that set and on `settle` alone, and `advance(a)` then `advance(b)` is `advance(a + b)`. After a move that
            /// refused none, a state that is behind is the one that stood at its place before.
            #[test]
            fn the_log_is_the_fold_of_its_set(acts in prop::collection::vec(act(), 0..ROOM)) {
                let (mut one, mut two) = (log(ROOM), log(ROOM));
                let mut set = BTreeMap::new();
                let (mut open, mut clocks, mut taken) = (0, [0; 3], 0);
                for act in acts {
                    STEPS.set(0);
                    match act {
                        Act::Come(event) => {
                            let key = key(clocks, event);
                            let expected = if key < open {
                                Err(Refused::Settled)
                            } else if let Entry::Vacant(place) = set.entry(key) {
                                place.insert(event);
                                Ok(())
                            } else {
                                Err(Refused::Twice)
                            };
                            prop_assert_eq!(one.insert(key, (key, event)), expected);
                            prop_assert_eq!(two.insert(key, (key, event)), expected);
                        }
                        Act::Advance(a, b) => {
                            one.advance(a + b);
                            prop_assert!(STEPS.get() <= a + b);
                            taken += STEPS.get();
                            two.advance(a);
                            two.advance(b);
                        }
                        Act::Settle(to) => {
                            open = open.max(to);
                            one.settle(to);
                            two.settle(to);
                        }
                        Act::Move(to) => {
                            clocks = to;
                            let before: Vec<List> = set.keys().map(|key| state(one.at(key))).collect();
                            let settled: BTreeMap<_, _> = set.range(..open).map(|(&key, &event)| (key, event)).collect();
                            let moved = set.range(open..).map(|(_, &event)| (key(clocks, event), event));
                            let mut next = settled.clone();
                            let last = settled.keys().next_back();
                            next.extend(moved.filter(|(key, _)| Some(key) > last));
                            let place = |&(_, event): &Event| {
     let key = key(clocks, event);
     (key, (key, event))
    };
                            let refused = set.len() - next.len();
                            prop_assert_eq!(one.moved(place), refused);
                            prop_assert_eq!(two.moved(place), refused);
                            set = next;
                            for key in open..LAST {
                                if let Now::Behind(Behind { was, .. }) = one.at(&key) {
                                    if refused == 0 {
                                        prop_assert_eq!(was, before[set.range(..=key).count() - 1]);
                                    } else {
                                        prop_assert!(was == one.settled || before.contains(&was));
                                    }
                                }
                            }
                        }
                    }
                    match one.at(&LAST) {
                        Now::Whole(_) => taken = 0,
                        Now::Behind(behind) => prop_assert_eq!(behind.taken, taken),
                    }
                    for key in open..LAST {
                        prop_assert_eq!(one.at(&key), two.at(&key));
                        if let Now::Whole(state) = one.at(&key) {
                            prop_assert_eq!(state, List::of(set.range(..=key).map(|(&k, &e)| (k, e))));
                        }
                    }
                }
                one.advance(usize::MAX);
                let whole = List::of(set);
                prop_assert_eq!(one.at(&LAST), Now::Whole(whole));
            }

            /// Behind: the state lacks some events, all of them came since the log was last whole, and the others are in order.
            #[test]
            fn a_state_that_is_behind_is_the_fold_of_fewer_events(
                acts in prop::collection::vec(prop_oneof![come(), advance()], 0..ROOM)
            ) {
                let mut log = log(ROOM);
                let (mut set, mut since) = (BTreeMap::new(), Vec::new());
                for act in acts {
                    match act {
                        Act::Come(event) => {
                            if log.insert(event, (event, event)).is_ok() {
                                set.insert(event, event);
                                since.push(event);
                            }
                        }
                        Act::Advance(a, b) => log.advance(a + b),
                        Act::Settle(_) | Act::Move(_) => unreachable!("not drawn"),
                    }
                    if let Now::Whole(_) = log.at(&LAST) {
                        since.clear();
                    }
                    for key in 0..LAST {
                        if let Now::Behind(Behind { was, .. }) = log.at(&key) {
                            let mut part = set.clone();
                            part.retain(|_, event| *event <= key && was.events().contains(&(*event, *event)));
                            prop_assert_eq!(was, List::of(part.clone()));
                            let mut lacks = set.range(..=key).filter(|(key, _)| !part.contains_key(key)).peekable();
                            prop_assert!(lacks.peek().is_some());
                            prop_assert!(lacks.all(|(_, event)| since.contains(event)));
                        }
                    }
                }
            }
        }

    fn lists(keys: &[u16]) -> List {
        List::of(keys.iter().map(|&key| (key, key)))
    }

    #[test]
    fn what_a_state_lacks_depends_on_its_key() {
        let mut log = log(ROOM);
        for key in [10, 20, 30, 40] {
            assert_eq!(log.insert(key, (key, key)), Ok(()));
        }
        log.advance(4);
        assert_eq!(log.insert(15, (15, 15)), Ok(()));
        log.advance(2);
        assert_eq!(log.insert(12, (12, 12)), Ok(()));
        let behind = |keys| {
            Now::Behind(Behind {
                was: lists(keys),
                taken: 2,
            })
        };
        assert_eq!(log.at(&10), Now::Whole(lists(&[10])));
        assert_eq!(log.at(&20), behind(&[10, 15, 20]));
        assert_eq!(log.at(&40), behind(&[10, 20, 30, 40]));
        // The newest event comes before the late ones.
        assert_eq!(log.insert(50, (50, 50)), Ok(()));
        log.advance(1);
        assert_eq!(state(log.at(&50)), lists(&[10, 20, 30, 40, 50]));
    }

    #[test]
    fn of_two_events_that_a_move_puts_at_one_key_one_stays() {
        let mut log = log(ROOM);
        for key in [10, 11, 20] {
            assert_eq!(log.insert(key, (key, key)), Ok(()));
        }
        log.advance(3);
        assert_eq!(log.moved(|&(_, event)| (event / 10, (event / 10, 0))), 1);
        log.advance(2);
        assert_eq!(log.at(&LAST), Now::Whole(List::of([(1, 0), (2, 0)])));
    }

    #[test]
    fn a_move_to_before_what_is_open_stays_if_it_is_after_what_is_settled() {
        let mut log = log(ROOM);
        for key in [10, 20, 30] {
            assert_eq!(log.insert(key, (key, key)), Ok(()));
        }
        log.advance(3);
        log.settle(20);
        let back = |to| {
            move |&event: &Event| {
                if event.0 < 30 {
                    (to, (to, to))
                } else {
                    (event.0, event)
                }
            }
        };
        assert_eq!(log.moved(back(19)), 0);
        log.advance(2);
        assert_eq!(log.at(&LAST), Now::Whole(lists(&[10, 19, 30])));
        assert_eq!(
            log.moved(|&(_, event)| (event - 21, (event - 21, event))),
            1
        );
        log.advance(2);
        assert_eq!(log.at(&LAST), Now::Whole(lists(&[10, 19])));
    }

    #[test]
    fn a_full_log_refuses_until_it_has_folded_what_is_settled() {
        let mut log = log(2);
        assert_eq!(log.insert(1, (1, 1)), Ok(()));
        assert_eq!(log.insert(2, (2, 2)), Ok(()));
        log.settle(2);
        assert_eq!(log.insert(3, (3, 3)), Err(Refused::Full));
        log.advance(1);
        log.settle(2);
        assert_eq!(log.insert(3, (3, 3)), Ok(()));
    }

    #[test]
    fn nothing_is_allocated_after_the_start() {
        let mut log = log(ROOM);
        let ((), taken) = allocations(|| {
            for n in 0..24 {
                // Every third event comes late, and every fifth time the events of one clock move past the others.
                let _ = log.insert(if n % 3 == 0 { n } else { n + 9 }, (n, n));
                if n % 5 == 0 {
                    let _ = log.moved(|&(_, event)| (event + 9 * (event % 2), (event, event)));
                }
                log.advance(3);
                log.settle(n / 2);
            }
        });
        assert_eq!(taken, 0);
    }
}
