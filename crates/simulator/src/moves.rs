use std::ops::Range;

use proptest::prelude::*;
use prosopon::{Keeping, Never};
use serde::Serialize;
use viewtree::Stroke;
use viewtree::gap::Unkept;

/// One thing that happens to a system. A move that names what is not there, as a parcel that arrived already or a page
/// that is closed, changes nothing, so every list of moves is a schedule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub enum Move<Who, Act, Event = Never> {
    /// The person does something on their page.
    Act(Who, Act),
    /// Something happens at the server that no page asked for.
    Happens(Event),
    Arrive(Parcel<Who>),
    /// The parcel arrives, and stays on its way. The page hears one answer to a request, that of the last arrival, so
    /// an answer that arrives again is an answer that arrives. So is a write to the device.
    Again(Parcel<Who>),
    /// The parcel never arrives. Who waits for the answer of a request is told that nobody was reached. A frame is lost
    /// only with its connection, so everything that comes down to that place is lost, and the browser connects again. A
    /// write to the device is lost only with the page that asked for it.
    Lose(Parcel<Who>),
    /// The place has no network from now on, and everything on its way to or from it is lost.
    Cut(Who),
    /// The place has a network again.
    Back(Who),
    /// So many milliseconds pass.
    Wait(u32),
    /// The page is opened, or opened again if it is open. The device lost what an earlier page of the place asked it to
    /// write, unless that arrived before.
    Open(Who),
    /// The page is closed. The requests it sent, and its writes to the device, stay on their way.
    Close(Who),
    /// The person puts the page away: they go to another tab, or turn the screen off. It runs on.
    Hide(Who),
    /// The person looks at the page again. A page is in view when it is opened.
    Show(Who),
    /// From now on, what the place's device answers when something is to be kept on it.
    Device(Who, Keeping),
    /// The rows in view of the person's page are those of this range, counted from the first row it draws; rows the
    /// range names beyond the last are not there. A range that starts after the first row is a page scrolled away
    /// from its start. A page that nobody looked at since it opened has no row in view.
    Look(Who, Range<usize>),
    /// The person presses what tells them of what is new: the page shows all that waits.
    Apply(Who),
}

/// A thing on its way between a place and the server, or from a page to its device. Requests, and answers, may overtake
/// each other, so each is named by how many of that place's are older; frames and writes may not, so only the oldest can
/// arrive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Parcel<Who> {
    Request(Who, usize),
    Answer(Who, usize),
    Frame(Who),
    /// What the page asked its device to keep in one write, or to forget. The device does it whole when it arrives.
    Keep(Who),
}

/// What an act of a person is to the program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Deed<Msg> {
    /// They used a control, whose handler makes this message.
    Tells(Msg),
    /// They pressed a key, which the page as it is drawn hears ([`El::strokes`](viewtree::El::strokes)).
    Presses(Stroke),
    /// They pressed Undo on the newest notice that offers it.
    Undoes,
    /// They went to this fragment, with a link, by going back or by typing.
    Goes(String),
}

/// Schedules of up to `most` moves: the application's `own`, which are what its people do and what happens at its
/// server, among all that can come to the pages, devices and connections of `whos`. Few parcels are on their way at
/// once, so a small number names one that is there most of the time.
pub fn schedules<
    Who: Copy + core::fmt::Debug + 'static,
    Act: core::fmt::Debug + Clone + 'static,
    Event: core::fmt::Debug + Clone + 'static,
>(
    whos: &'static [Who],
    own: impl Strategy<Value = Move<Who, Act, Event>> + 'static,
    most: usize,
) -> impl Strategy<Value = Vec<Move<Who, Act, Event>>> {
    let who = || prop::sample::select(whos);
    let parcel = || {
        prop_oneof![
            (who(), 0..3usize).prop_map(|(who, n)| Parcel::Request(who, n)),
            (who(), 0..3usize).prop_map(|(who, n)| Parcel::Answer(who, n)),
            who().prop_map(Parcel::Frame),
            who().prop_map(Parcel::Keep),
        ]
    };
    let keeping = prop::sample::select(&[
        Keeping::Kept,
        Keeping::Unkept(Unkept::NoRoom),
        Keeping::Unkept(Unkept::Barred),
    ] as &'static [_]);
    let one = prop_oneof![
        6 => own,
        12 => parcel().prop_map(Move::Arrive),
        2 => parcel().prop_map(Move::Again),
        2 => parcel().prop_map(Move::Lose),
        1 => who().prop_map(Move::Cut),
        1 => who().prop_map(Move::Back),
        2 => (0..10_000u32).prop_map(Move::Wait),
        2 => who().prop_map(Move::Open),
        1 => who().prop_map(Move::Close),
        1 => who().prop_map(Move::Hide),
        1 => who().prop_map(Move::Show),
        1 => (who(), keeping).prop_map(|(who, keeping)| Move::Device(who, keeping)),
        // Half of the looks are from the top of the page, where a row that arrives late has the most above it.
        4 => (who(), prop_oneof![Just(0usize), 1..4usize], 1..6usize)
            .prop_map(|(who, from, rows)| Move::Look(who, from..from + rows)),
        1 => who().prop_map(Move::Apply),
    ];
    prop::collection::vec(one, 0..most)
}
