//! The Films page: two short films, and a page for each of them. A person who goes to one and comes back finds the films
//! where they left them, and nothing here says so: it is what a film is (`components::film`).

use components::{Back, Go, Shape, Title, film, item, page as shell, rows};
use prodrome_json::FromJson;
use prosopon::{Never, Reply};
use viewtree::gap::Mark;
use viewtree::host::Hosted;
use viewtree::{Beside, Handle, Node, Program};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Film {
    Tide,
    Lantern,
}

impl Film {
    const ALL: [Film; 2] = [Film::Tide, Film::Lantern];

    fn name(self) -> &'static str {
        match self {
            Film::Tide => "tide",
            Film::Lantern => "lantern",
        }
    }

    fn title(self) -> &'static str {
        match self {
            Film::Tide => "The tide comes in",
            Film::Lantern => "A lantern crosses the yard",
        }
    }

    /// The film, from the file of its name in `web/example/`.
    fn drawn(self) -> Option<Node<Place>> {
        let shape = match self {
            Film::Tide => Shape::of(16, 9),
            Film::Lantern => Shape::of(4, 5),
        }?;
        Some(film(&format!("{}.mp4", self.name()), self.title(), shape))
    }

    fn row(self) -> Node<Place> {
        item(Title::new(self.title()))
            .opens(Go::Link(Place::Of(self).href()))
            .draw(Mark::Quiet)
    }
}

/// Which page of the program the address names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Both,
    Of(Film),
}

impl Place {
    /// `#tide` names a film's own page; a fragment that names no film names the page of both.
    fn read(hash: &str) -> Self {
        Film::ALL
            .into_iter()
            .find(|film| hash.strip_prefix('#') == Some(film.name()))
            .map_or(Place::Both, Place::Of)
    }

    fn href(self) -> String {
        match self {
            Place::Both => "#".to_owned(),
            Place::Of(film) => format!("#{}", film.name()),
        }
    }
}

/// Where the page opens.
#[derive(Debug, Clone, FromJson)]
pub struct Opening {
    hash: String,
}

type Effect = prosopon::Effect<Never, Never, Never>;
type Slot = prosopon::Slot<Never, Never, Never>;

pub struct Films;

impl Program for Films {
    type Model = Place;
    type Msg = Place;
    type Effect = Effect;
    type Flags = Opening;
    type Slot = Slot;
    type Sub = Never;

    fn init(Opening { hash }: Opening) -> (Place, Vec<Effect>) {
        (Place::read(&hash), Vec::new())
    }

    fn update(place: &mut Place, to: Place) -> Vec<Effect> {
        *place = to;
        Vec::new()
    }

    fn view(place: &Place) -> Node<Place> {
        match *place {
            Place::Both => shell(
                "Films",
                Back::Nowhere,
                rows(Film::ALL.into_iter().flat_map(|film| {
                    let row = (film.title(), film.row());
                    film.drawn()
                        .map(|drawn| (film.name(), drawn))
                        .into_iter()
                        .chain([row])
                })),
            ),
            Place::Of(film) => shell(
                film.title(),
                Back::To("Films".into(), Go::Link(Place::Both.href())),
                rows(film.drawn().map(|drawn| (film.name(), drawn))),
            ),
        }
    }
}

fn heard(input: prosopon::Input<Never, Never, Never, Never>) -> Option<Place> {
    match input {
        prosopon::Input::Moved { hash } => Some(Place::read(&hash)),
        prosopon::Input::Kept { .. } => None,
        prosopon::Input::Context(never)
        | prosopon::Input::Answered { ask: never, .. }
        | prosopon::Input::Held { ask: never, .. }
        | prosopon::Input::Changed { ask: never, .. }
        | prosopon::Input::Heard { ask: never, .. }
        | prosopon::Input::Opened { ask: never }
        | prosopon::Input::Lost { ask: never } => match never {},
    }
}

impl Hosted for Films {
    type Told = prosopon::Effect<Handle, Never, Never>;
    fn told(effect: Effect, ask: impl FnMut(Slot) -> Handle) -> Self::Told {
        prosopon::told(effect, ask)
    }

    type Input = prosopon::Input<Never, Handle, Handle, Handle, Beside>;
    fn input(input: Self::Input, ask: impl FnOnce(Handle) -> Option<Slot>) -> Option<Place> {
        input.resolve(ask).and_then(|i| heard(i.bare()))
    }

    type Reply = Reply<Handle, Handle>;
    fn reply(
        reply: Self::Reply,
        text: Vec<u8>,
        ask: impl FnOnce(Handle) -> Option<Slot>,
    ) -> Option<Place> {
        reply.resolve(ask).and_then(|r| heard(r.with(text)))
    }
}
