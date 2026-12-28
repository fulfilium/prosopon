//! What the line to a holder of a page's store means, as `web/src/prosopon/line.ts` gives it in the browser. The page says
//! what a holder lacks, as one letter that it replaces. One letter is under way at a time. Once
//! it is done, or refused when the page says something newer, the newest one goes; after a refusal of what the page still
//! says, or no answer, nothing goes until the page speaks again. A line that opens again sends again, since nobody knows
//! what became of what went before. Another source for the same holder opens a line of its own.
//!
//! The device is one holder, and its line is the [`Store`](crate::store::Store). Where a letter to any other goes, and
//! where that holder's letters come from, is the [`Mail`](crate::Mail) that the application gives.

use prosopon::{Given, Input, Keeping, Name, Root, Thing, Unsigned};
use viewtree::gap::Unkept;
use viewtree::live::{Source, Syncing, Telling, Undo};
use viewtree::state::{Holder, Wait};
use viewtree::{Handle, Text, Whose};

use super::{
    Alarm, Asker, Coming, Link, Listener, Open, Ring, Shown, System, View, Waits, Wants, Word,
};
use crate::page::{OfHolder, Told};
use crate::store::{Known, Replace, Sight};
use crate::world::{Brought, Frame, From, Mail, Request, Way, World};

/// How long a page that waits for the network waits before it tries again, and one that heard a server of record before it
/// asks it again, in ms.
pub(super) const TRIES: i64 = 5_000;

/// The line of an open page to one holder. It outlives each letter, and closes when the page has nothing to say on it.
pub(super) struct Line<F> {
    carrier: Carrier<F>,
    told: Letter,
    stream: Stream,
    /// How many letters the page told it.
    letters: usize,
    /// How often it opened, which names the opening that a letter went out in.
    openings: usize,
}

enum Carrier<F> {
    /// What the page was told of its device.
    Device(Known),
    /// `after` follows the frames that came.
    Other(Mail<F>),
}

/// What the page tells the holder now.
enum Letter {
    None,
    Tells {
        ask: Handle,
        /// Which of the letters it is.
        nth: usize,
        letter: Vec<Given>,
    },
}

enum Stream {
    Closed,
    /// It listens for this source, and is not open yet or was lost.
    Silent(Handle),
    Open(Handle, Post),
}

enum Post {
    Idle,
    /// The letter is under way.
    Going {
        nth: usize,
        things: Vec<Thing>,
        /// How many of its requests nobody has word of.
        left: usize,
        /// The worst word of the others.
        word: Posted,
    },
}

/// What became of a letter, the best first. A letter of several requests has the worst word of any.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Posted {
    Done,
    Refused(String),
    Unkept(Unkept),
    Unreached,
}

impl Posted {
    /// The worse of this and what the device answered.
    pub(crate) fn and(self, keeping: Keeping) -> Self {
        self.max(match keeping {
            Keeping::Kept => Self::Done,
            Keeping::Unkept(why) => Self::Unkept(why),
        })
    }
}

/// What a line hears.
pub(crate) enum Hears {
    Opened,
    Came {
        things: Vec<Thing>,
        whose: Whose,
    },
    /// The device holds these no more.
    Went {
        names: Vec<Name>,
        whose: Whose,
    },
    Lost,
    /// The device signed what the page gave it to sign.
    Signed {
        things: Vec<Thing>,
    },
    /// Word of a request of the letter that went out in the opening of this number.
    Posted {
        opening: usize,
        word: Posted,
    },
}

/// A letter that there is word of.
struct Settled {
    nth: usize,
    things: Vec<Thing>,
    word: Posted,
}

impl<F> Line<F> {
    const fn new(carrier: Carrier<F>) -> Self {
        Self {
            carrier,
            told: Letter::None,
            stream: Stream::Closed,
            letters: 0,
            openings: 0,
        }
    }

    fn opens(&mut self) {
        match self.stream {
            Stream::Silent(ask) | Stream::Open(ask, _) => {
                self.openings += 1;
                self.stream = Stream::Open(ask, Post::Idle);
            }
            Stream::Closed => {}
        }
    }

    fn loses(&mut self) {
        match self.stream {
            Stream::Silent(ask) | Stream::Open(ask, _) => self.stream = Stream::Silent(ask),
            Stream::Closed => {}
        }
    }

    /// Whether it listens for another source than `ask`.
    fn listens_for_another(&self, ask: Handle) -> bool {
        match self.stream {
            Stream::Silent(of) | Stream::Open(of, _) => of != ask,
            Stream::Closed => false,
        }
    }

    /// The letter that goes next and which it is, if none is under way and the page says anything.
    fn next(&self) -> Option<(usize, Vec<Given>)> {
        match (&self.stream, &self.told) {
            (Stream::Open(_, Post::Idle), Letter::Tells { nth, letter, .. })
                if !letter.is_empty() =>
            {
                Some((*nth, letter.clone()))
            }
            (
                Stream::Open(_, Post::Idle | Post::Going { .. })
                | Stream::Closed
                | Stream::Silent(_),
                _,
            ) => None,
        }
    }

    /// The letter `nth` goes in so many requests, in the opening that it returns.
    fn goes(&mut self, nth: usize, things: Vec<Thing>, left: usize) -> usize {
        if let Stream::Open(_, post) = &mut self.stream {
            *post = Post::Going {
                nth,
                things,
                left,
                word: Posted::Done,
            };
        }
        self.openings
    }

    /// Hears word of one request of the letter that went out in `opening`. Word from an earlier opening says nothing.
    fn hears(&mut self, opening: usize, heard: Posted) -> Option<Settled> {
        let Stream::Open(_, post) = &mut self.stream else {
            return None;
        };
        let Post::Going {
            nth,
            things,
            left,
            word,
        } = post
        else {
            return None;
        };
        if opening != self.openings {
            return None;
        }
        *left -= 1;
        *word = heard.max(word.clone());
        if *left > 0 {
            return None;
        }
        let settled = Settled {
            nth: *nth,
            things: std::mem::take(things),
            word: word.clone(),
        };
        *post = Post::Idle;
        Some(settled)
    }

    /// Whether the page tells something else than its letter `nth`.
    fn moved_on(&self, nth: usize) -> bool {
        match self.told {
            Letter::Tells { nth: now, .. } => now != nth,
            Letter::None => false,
        }
    }

    /// The frames of `from` come down on it.
    pub(super) fn listens_to(&self, from: &F) -> bool
    where
        F: PartialEq,
    {
        match (&self.stream, &self.carrier) {
            (Stream::Silent(_) | Stream::Open(..), Carrier::Other(mail)) => mail.from == *from,
            (Stream::Closed, _) | (_, Carrier::Device(_)) => false,
        }
    }

    /// Whether it needs the network.
    pub(super) fn connects(&self) -> bool {
        match (&self.stream, &self.carrier) {
            (Stream::Silent(_) | Stream::Open(..), Carrier::Other(_)) => true,
            (Stream::Closed, _) | (_, Carrier::Device(_)) => false,
        }
    }

    /// What it told the page of its device, while it listens to it.
    pub(super) fn device(&mut self) -> Option<&mut Known> {
        match (&self.stream, &mut self.carrier) {
            (Stream::Silent(_) | Stream::Open(..), Carrier::Device(known)) => Some(known),
            (Stream::Closed, _) | (_, Carrier::Other(_)) => None,
        }
    }
}

impl<W: World> System<W> {
    fn line(&mut self, who: W::Who, holder: &Holder) -> Option<&mut Line<From<W>>> {
        let (open, _) = self.place(who).open()?;
        open.lines.get_mut(holder)
    }

    /// What each source of a page's store means.
    pub(super) fn source(
        &mut self,
        who: W::Who,
        ask: Handle,
        source: Source<Vec<Given>>,
        way: &Way<W>,
    ) {
        let listener = match source {
            // The words of the notice are in the line of the log that says that it started.
            Source::Undo(Undo { words: _ }) => Listener::Undo,
            Source::Waits(Wait { words: _, ms }) => {
                match self.place(who).open().map(|(open, _)| open.view) {
                    Some(View::Front) => self.waits(who, ask, ms),
                    Some(View::Hidden) | None => {}
                }
                Listener::Waits(ms)
            }
            Source::Store(Telling {
                holder: _,
                syncing: Syncing::Wait,
            }) => {
                let ring = Ring::Online;
                return self.alarm(self.now + TRIES, Alarm { who, ask, ring });
            }
            Source::Store(Telling {
                holder,
                // Only a server of record takes readings (`sources.store`).
                syncing:
                    Syncing::Send {
                        letter,
                        readings: _,
                    },
            }) => {
                self.tells(who, ask, &holder, letter, way);
                Listener::Line(holder)
            }
            Source::Store(Telling {
                holder,
                syncing: Syncing::Listen { letter: _ },
            }) => {
                self.tells(who, ask, &holder, Vec::new(), way);
                let ring = Ring::Online;
                self.alarm(self.now + TRIES, Alarm { who, ask, ring });
                Listener::Line(holder)
            }
        };
        if let Some((open, _)) = self.place(who).open() {
            open.listeners.insert(ask, listener);
        }
    }

    fn tells(
        &mut self,
        who: W::Who,
        ask: Handle,
        holder: &Holder,
        letter: Vec<Given>,
        way: &Way<W>,
    ) {
        if self
            .line(who, holder)
            .is_some_and(|line| line.listens_for_another(ask))
        {
            self.closes(who, holder);
        }
        let carrier = |world: &W| match holder {
            Holder::Device => Carrier::Device(Known::new()),
            Holder::Other(name) => Carrier::Other(world.mail(who, name, way)),
        };
        let place = self.places.get_mut(&who);
        let Some((open, _)) = place.and_then(super::Place::open) else {
            return;
        };
        let line = open
            .lines
            .entry(holder.clone())
            .or_insert_with(|| Line::new(carrier(&self.world)));
        line.letters += 1;
        line.told = Letter::Tells {
            ask,
            nth: line.letters,
            letter,
        };
        if let Stream::Closed = line.stream {
            line.stream = Stream::Silent(ask);
            match (&mut line.carrier, &open.device) {
                (Carrier::Other(_), _) => self.dial(who, holder),
                (Carrier::Device(known), sight) => {
                    if let Sight::Sees(at_first) = sight {
                        known.clone_from(at_first);
                    }
                    let things = open.held.clone();
                    line.opens();
                    self.tell(
                        who,
                        self.said(ask, &prosopon::Line::Opened { things }, Whose::Outside),
                    );
                }
            }
        }
        self.post(who, holder);
    }

    /// The page has nothing to say to `holder` for now.
    pub(super) fn hushes(&mut self, who: W::Who, holder: &Holder) {
        if let Some(line) = self.line(who, holder) {
            line.told = Letter::None;
        }
    }

    /// Closes each line on which the page says nothing after its listeners changed.
    pub(super) fn rests(&mut self, who: W::Who) {
        let Some((open, _)) = self.place(who).open() else {
            return;
        };
        let mut closed = Vec::new();
        for (holder, line) in &open.lines {
            if let (Letter::None, Stream::Silent(_) | Stream::Open(..)) = (&line.told, &line.stream)
            {
                closed.push(holder.clone());
            }
        }
        for holder in closed {
            self.closes(who, &holder);
        }
    }

    /// Closes the line to `holder`, and drops what was on its way on it.
    fn closes(&mut self, who: W::Who, holder: &Holder) {
        if let Some(line) = self.line(who, holder) {
            line.stream = Stream::Closed;
        }
        self.place(who).down.retain(|coming| match coming {
            Coming::Letter(from, _) => from != holder,
            Coming::Frame(..) | Coming::Reading(..) => true,
        });
        self.mail
            .retain(|(of, word)| *of != who || !matches!(word, Word::Line(on, _) if on == holder));
    }

    /// Makes the connection on which the letters of `holder` come.
    pub(super) fn dial(&mut self, who: W::Who, holder: &Holder) {
        let Some(place) = self.places.get_mut(&who) else {
            return;
        };
        let (link, Shown::Open(open)) = (place.link, &mut place.page) else {
            return;
        };
        let Some(Line {
            carrier: Carrier::Other(mail),
            ..
        }) = open.lines.get(holder)
        else {
            return;
        };
        let hears = match link {
            Link::Joined => {
                let missed = self.world.missed(who, &mail.from, &mail.after);
                let letter = |frame| Coming::Letter(holder.clone(), frame);
                place.down.extend(missed.into_iter().map(letter));
                Hears::Opened
            }
            Link::Cut => Hears::Lost,
        };
        self.tells_line(who, holder, hears);
    }

    pub(super) fn tells_line(&mut self, who: W::Who, holder: &Holder, hears: Hears) {
        let word = Word::Line(holder.clone(), hears);
        self.mail.push_back((who, word));
    }

    /// A frame came on the line of `holder`.
    pub(super) fn brings(&mut self, who: W::Who, holder: &Holder, frame: &Frame) {
        let (
            Holder::Other(name),
            Some(Line {
                carrier: Carrier::Other(mail),
                ..
            }),
        ) = (holder, self.line(who, holder))
        else {
            return;
        };
        if !frame.id.is_empty() {
            mail.after.clone_from(&frame.id);
        }
        let Brought { things, context } = self.world.brings(who, name, frame);
        let whose = Whose::Outside;
        self.tells_line(who, holder, Hears::Came { things, whose });
        if let Some(context) = context {
            self.tell(who, Told::Input(Input::Context(context)));
        }
    }

    /// Tells the page what its line to `holder` hears, and sends the letter that goes next.
    pub(super) fn hears(&mut self, who: W::Who, holder: &Holder, hears: Hears) {
        let Some(line) = self.line(who, holder) else {
            return;
        };
        match hears {
            Hears::Opened => {
                line.opens();
                let things = Vec::new();
                self.says(
                    who,
                    holder,
                    &prosopon::Line::Opened { things },
                    Whose::Outside,
                );
                self.post(who, holder);
            }
            Hears::Came { things, whose } => {
                self.says(who, holder, &prosopon::Line::Heard { things }, whose);
            }
            Hears::Went { names, whose } => {
                self.says(who, holder, &prosopon::Line::Gone { names }, whose);
            }
            Hears::Signed { things } => {
                let whose = Whose::Person;
                self.says(who, holder, &prosopon::Line::Signed { things }, whose);
            }
            Hears::Lost => {
                line.loses();
                self.fails(who, holder, |ask| OfHolder::Unreached { ask });
            }
            Hears::Posted { opening, word } => {
                let Some(Settled { nth, things, word }) = line.hears(opening, word) else {
                    return;
                };
                let newer = self
                    .line(who, holder)
                    .is_some_and(|line| line.moved_on(nth));
                match word {
                    Posted::Done => {
                        self.says(who, holder, &prosopon::Line::Took { things }, Whose::Person);
                        if newer {
                            self.post(who, holder);
                        }
                    }
                    Posted::Refused(_) | Posted::Unkept(_) if newer => self.post(who, holder),
                    Posted::Refused(words) => {
                        self.fails(who, holder, |ask| OfHolder::Refused { ask, words });
                    }
                    Posted::Unkept(why) => {
                        self.fails(who, holder, |ask| OfHolder::Unkept { ask, why });
                    }
                    Posted::Unreached => {
                        self.fails(who, holder, |ask| OfHolder::Unreached { ask });
                    }
                }
            }
        }
    }

    fn said(&self, ask: Handle, line: &prosopon::Line, whose: Whose) -> Told {
        let at = self.now;
        Told::Stored {
            ask,
            at,
            whose,
            body: Text::printed(line),
        }
    }

    /// The ask under which the page tells `holder` something now.
    fn asks(&mut self, who: W::Who, holder: &Holder) -> Option<Handle> {
        match self.line(who, holder)?.told {
            Letter::Tells { ask, .. } => Some(ask),
            Letter::None => None,
        }
    }

    fn says(&mut self, who: W::Who, holder: &Holder, line: &prosopon::Line, whose: Whose) {
        if let Some(ask) = self.asks(who, holder) {
            self.hand(who, self.said(ask, line, whose));
        }
    }

    fn fails(&mut self, who: W::Who, holder: &Holder, told: impl FnOnce(Handle) -> OfHolder) {
        if let Some(ask) = self.asks(who, holder) {
            self.hand(who, Told::Holder(told(ask)));
        }
    }

    fn post(&mut self, who: W::Who, holder: &Holder) {
        let Some(line) = self.line(who, holder) else {
            return;
        };
        let Some((nth, letter)) = line.next() else {
            return;
        };
        let to = match &line.carrier {
            Carrier::Device(_) => {
                let (roots, replaces, unsigned) = parted(letter);
                let things = roots.iter().map(|root| root.thing.clone()).collect();
                let opening = line.goes(nth, things, 1);
                let asker = Asker::Line {
                    opening,
                    replaces,
                    unsigned,
                };
                return self.keep(who, roots, asker);
            }
            Carrier::Other(mail) => mail.to.clone(),
        };
        let thing = |given| match given {
            Given::Root(root) => Some(root.thing),
            // Only the device has roots to replace.
            Given::Replace { .. } => None,
            Given::Unsigned(unsigned) => Some(self.world.signs(who, &unsigned)),
        };
        let letter: Vec<Thing> = letter.into_iter().filter_map(thing).collect();
        let requests = self.world.letters(&letter);
        let Some(line) = self.line(who, holder) else {
            return;
        };
        // One more than its requests, for that all of them were made: a letter of no request is done by that.
        let opening = line.goes(nth, letter, requests.len() + 1);
        for words in requests {
            let to = to.clone();
            let waits = Waits::Letter {
                holder: holder.clone(),
                opening,
            };
            self.send(who, waits, Wants::Serve(Request::Letter { to, words }));
        }
        let word = Posted::Done;
        self.tells_line(who, holder, Hears::Posted { opening, word });
    }
}

/// What of `letter` is to be kept, what is to end, and what is to be signed.
fn parted(letter: Vec<Given>) -> (Vec<Root>, Vec<Replace>, Vec<Unsigned>) {
    let (mut roots, mut replaces, mut unsigned) = (Vec::new(), Vec::new(), Vec::new());
    for given in letter {
        match given {
            Given::Root(root) => roots.push(root),
            Given::Replace { root, by } => replaces.push(Replace { root, by }),
            Given::Unsigned(one) => unsigned.push(one),
        }
    }
    (roots, replaces, unsigned)
}

/// The lines of `open` that `is` holds of.
pub(super) fn lines<W: World>(open: &Open<W>, is: impl Fn(&Line<From<W>>) -> bool) -> Vec<Holder> {
    open.lines
        .iter()
        .filter(|(_, line)| is(line))
        .map(|(holder, _)| holder.clone())
        .collect()
}
