//! A board that two people hold. It has an event of its own, each person signs what they write, a copy shows only what
//! the board's root vouches for, and the Prodrome's exchange joins the copies. `nix run .#prosopon-board` serves it.
#![forbid(unsafe_code)]

use chrono::DateTime;
use components::{
    Back, Field, Go, Heard, Keyed, Said, Typed, button, button_unavailable, column, field, instant,
    label, page,
};
use prodrome::declared::{Datum, Declaration, Declared};
use prodrome::event::{Actor, Envelope, parse_event, seal_hash};
use prodrome::exchange::Letter;
use prodrome::fpl::{datetime_of, instant_of};
use prodrome::genesis::mk_genesis;
use prodrome::literal::{ProdromeError, Value, print_literal};
use prodrome::schema::Schema;
use prodrome::sign::{KeyAdded, PublicKey, Secret};
use prosopon_store::signed::Shelf;
use viewtree::node::{Never, Tag, el};
use viewtree::{Moment, Node, Program, When};

/// The type of the board's one event, `Written`, and of the one register it writes. Another program reads the board
/// with this text alone.
const SCHEMA: &str = "Schema(key='board', events=(\
    Event(name='Written', fields=(Field(name='board', type=Text()), Field(name='at', type=Instant()), \
    Field(name='actor', type=Text()), Field(name='words', type=Text()))),), registers=(\
    Register(name='words', order=Discrete(), inflationary=False, writes=(Write(event='Written', field='words'),)),))";

/// Which of the two copies.
#[derive(Clone, Copy)]
pub enum Who {
    Ada,
    Bo,
}

/// One person's copy, and what they are writing in it.
#[derive(Clone)]
pub struct Side {
    actor: &'static str,
    shelf: Shelf<Declared>,
    draft: String,
}

/// The two copies, and what each of them trusts.
#[derive(Clone)]
pub struct Board {
    schema: Declaration,
    /// The one key each copy trusts to say whose a key is.
    root: PublicKey,
    copies: [Side; 2],
    refused: Said,
}

impl Board {
    /// Both copies start from the same three facts: the board exists, and the root says that one key is Ada's and
    /// another is Bo's.
    fn new([root, ada, bo]: &[String; 3]) -> Result<Board, ProdromeError> {
        let (root, ada, bo) = (Secret::new(root)?, Secret::new(ada)?, Secret::new(bo)?);
        let schema =
            Declaration::admit(SCHEMA).map_err(|refusal| ProdromeError::invalid(refusal.detail))?;
        let start = mk_genesis("board", &root.public().as_str()[..32])?;
        let genesis = seal_hash(&Envelope::<Declared>::Genesis(start.clone()));
        let mut first = Vec::new();
        for (actor, key) in [("ada", ada.public()), ("bo", bo.public())] {
            let actor = Actor::new(actor)?;
            let added = Envelope::KeyAdded(KeyAdded {
                genesis,
                actor,
                key,
            });
            let signed = Envelope::Signed(root.sign(&seal_hash(&added)));
            first.extend([added, signed]);
        }
        let copy = |actor, mine: &Secret, other: &Secret| Side {
            actor,
            shelf: Shelf::new(
                schema.clone(),
                start.clone(),
                mine.clone(),
                first.clone(),
                [other.public()],
            ),
            draft: String::new(),
        };
        Ok(Board {
            root: root.public(),
            copies: [copy("ada", &ada, &bo), copy("bo", &bo, &ada)],
            schema,
            refused: Said::Quiet,
        })
    }

    /// A write is an event, a change that rests on the writes it replaces, and the writer's signature of the change.
    fn write(&mut self, who: Who, pressed: Moment) -> Result<(), ProdromeError> {
        let copy = &mut self.copies[who as usize];
        let words = print_literal(&Value::str(copy.draft.trim()));
        // The stamp says when the writer pressed. It orders nothing: ancestry says which write replaces which.
        let at = DateTime::from_timestamp_millis(pressed.0)
            .ok_or_else(|| ProdromeError::invalid("the clock is past the calendar"))?;
        let at = print_literal(&Value::Datetime(datetime_of(at.naive_utc())?));
        let event = format!(
            "Written(board='board', at={at}, actor='{}', words={words})",
            copy.actor
        );
        let event = parse_event::<Declared>(&self.schema, &event)?;
        copy.shelf.seal(event)?;
        copy.draft.clear();
        Ok(())
    }

    /// What a copy shows: each write that no later write replaced, and when. Two where two people wrote apart.
    /// A write counts only where its writer's key, as the root gave it, signed it.
    fn read(&self, copy: &Side) -> Result<Vec<(String, Moment)>, ProdromeError> {
        let mut words = Vec::new();
        for write in copy.shelf.latest(&self.root)? {
            for slot in self.schema.registers() {
                if let Some(Datum::Text(said)) = write.event.written(slot) {
                    let at = instant_of(write.event.at()).and_utc();
                    words.push((said.clone(), Moment(at.timestamp_millis())));
                }
            }
        }
        Ok(words)
    }

    /// Ada's copy speaks first, and each answers until neither owes the other anything.
    fn join(&mut self) -> Result<(), ProdromeError> {
        const LIMIT: usize = 64 << 10;
        let [mut from, mut to] = self.copies.each_mut();
        let mut carried = from.shelf.greet(LIMIT)?;
        while let Some(letter) = carried.into_values().next() {
            // A real connection to another person would start here: the text is all that it carries.
            let letter = Letter::parse(&letter.print())?;
            carried = to.shelf.exchange([letter], LIMIT)?;
            std::mem::swap(&mut from, &mut to);
        }
        Ok(())
    }

    fn section(&self, who: Who) -> Node<Msg> {
        let copy = &self.copies[who as usize];
        let title = match who {
            Who::Ada => "Ada’s copy",
            Who::Bo => "Bo’s copy",
        };
        let said = match self.read(copy) {
            Ok(writes) if writes.is_empty() => vec![label("Nothing written yet.")],
            Ok(writes) => writes
                .into_iter()
                .flat_map(|(words, at)| [label(words), instant(at)])
                .collect(),
            Err(error) => vec![label(error.to_string())],
        };
        let draft = Field::new(
            copy.actor,
            "Write on the board",
            Keyed::Line { most: None },
            &copy.draft,
        );
        let write = if copy.draft.trim().is_empty() {
            button_unavailable("Write", "Write something first")
        } else {
            // A press tells the page its instant; a function cannot capture `who`, so each copy has its own.
            let go: fn(Moment) -> Msg = match who {
                Who::Ada => |at| Msg::Write(Who::Ada, at),
                Who::Bo => |at| Msg::Write(Who::Bo, at),
            };
            button("Write", Go::Press(When::Release, go))
        };
        el(Tag::Section)
            .child(el(Tag::H2).child(label(title)).node())
            .child(said)
            .child(column([
                ("draft", field(&draft, move |heard| Msg::Field(who, heard))),
                ("write", write),
            ]))
            .node()
    }
}

/// The program.
pub struct OneBoard;

/// What happens: something in the field of a copy, its button, or the join.
#[derive(Clone)]
pub enum Msg {
    Field(Who, Heard),
    Write(Who, Moment),
    Join,
}

impl Program for OneBoard {
    type Model = Result<Board, ProdromeError>;
    type Msg = Msg;
    type Effect = Never;
    /// The seeds of the root's key, of Ada's and of Bo's. The host draws them (`web/src/board/main.ts`), so the code
    /// holds no secret.
    type Flags = [String; 3];
    type Slot = Never;
    type Sub = Never;

    fn init(seeds: [String; 3]) -> (Self::Model, Vec<Never>) {
        (Board::new(&seeds), Vec::new())
    }

    fn update(model: &mut Self::Model, msg: Msg) -> Vec<Never> {
        let Ok(board) = model else { return Vec::new() };
        let done = match msg {
            Msg::Field(who, Heard::Typed(Typed(words))) => {
                board.copies[who as usize].draft = words;
                Ok(())
            }
            // Only the button writes: the Enter key of a field tells no instant.
            Msg::Field(_, Heard::Enter | Heard::Escape) => Ok(()),
            Msg::Write(who, at) => board.write(who, at),
            Msg::Join => board.join(),
        };
        board.refused =
            done.map_or_else(|error| Said::Refused(error.to_string()), |()| Said::Quiet);
        Vec::new()
    }

    fn view(model: &Self::Model) -> Node<Msg> {
        let board = match model {
            Ok(board) => board,
            Err(error) => return label(error.to_string()),
        };
        let refused = match &board.refused {
            Said::Refused(words) => Some(label(words.clone())),
            Said::Quiet => None,
        };
        let body = column(
            [
                ("ada", board.section(Who::Ada)),
                ("bo", board.section(Who::Bo)),
                ("join", button("Join the two copies", Go::Act(Msg::Join))),
            ]
            .into_iter()
            .chain(refused.map(|words| ("refused", words))),
        );
        page("One board, two copies", Back::Nowhere, body)
    }
}

impl viewtree::host::Silent for OneBoard {}

#[cfg(target_arch = "wasm32")]
viewtree::export_element!(BoardPage = OneBoard);
