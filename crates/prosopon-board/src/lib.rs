//! A board that two people hold. It has an event of its own, each person signs what they write, a copy shows only what
//! the board's root vouches for, and the Prodrome's exchange joins the copies. `nix run .#prosopon-board` serves it.
#![forbid(unsafe_code)]

use std::collections::BTreeSet;

use components::{
    Back, Field, Go, Heard, Keyed, Typed, button, button_unavailable, column, field, instant,
    label, page,
};
use prodrome::declared::{Datum, Declaration, Declared};
use prodrome::event::Actor;
use prodrome::fpl::instant_of;
use prodrome::genesis::mk_genesis;
use prodrome::literal::{Datetime, Value, print_literal};
use prodrome::schema::Schema;
use prodrome::sign::{PublicKey, Secret};
use prosopon_store::people::{People, meet};
use prosopon_store::proof::{Keys, Signed, Writer, added, signed_by};
use prosopon_store::run::Run;
use prosopon_store::shelf::{Recorded, Shelf};
use viewtree::node::{Handler, Never, Tag, el};
use viewtree::replica::{Over, Store as _};
use viewtree::state::{Part, Writers};
use viewtree::{Moment, Node, Program, When};

/// The type of the board's one event, `Written`, and of the one register it writes. Another program reads the board
/// with this text alone.
const SCHEMA: &str = "Schema(key='board', events=(\
    Event(name='Written', fields=(Field(name='board', type=Text()), Field(name='at', type=Instant()), \
    Field(name='actor', type=Text()), Field(name='words', type=Text()))),), registers=(\
    Register(name='words', order=Discrete(), inflationary=False, writes=(Write(event='Written', field='words'),)),))";

/// What one letter carries at most, in bytes of prints.
const LETTER: usize = 64 << 10;

/// What the board says.
struct Words;

impl Part for Words {
    type Value = String;
    type Event = String;
    type Key = ();
    const WRITERS: Writers = Writers::MultiValue;
    fn apply(value: &mut String, words: &String) {
        value.clone_from(words);
    }
    fn key(_: &String) {}
}

impl Recorded for Words {
    type Kind = Declared;
    fn print(words: &String, at: Datetime, actor: &str) -> Result<String, String> {
        let at = print_literal(&Value::Datetime(at));
        let words = print_literal(&Value::str(words.as_str()));
        Ok(format!(
            "Written(board='board', at={at}, actor='{actor}', words={words})"
        ))
    }
    fn event(written: &Declared) -> Option<String> {
        let [_, _, _, Datum::Text(words)] = written.data() else {
            return None;
        };
        Some(words.clone())
    }
}

/// Which of the two copies.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Who {
    Ada,
    Bo,
}

/// One person's copy, and what they are writing in it.
#[derive(Clone)]
pub struct Side {
    actor: &'static str,
    shelf: Shelf<Words, Signed, People>,
    /// The key of this person's device. This page plays both devices, so it signs for both.
    secret: Secret,
    draft: String,
}

/// The two copies, and what each of them trusts.
#[derive(Clone)]
pub struct Board {
    /// The one key each copy trusts to say whose a key is.
    root: PublicKey,
    copies: [Side; 2],
    /// What the last act gave, with the words of a refusal.
    last: Result<(), String>,
}

impl Board {
    /// Both copies start from the same three facts: the board exists, and the root says that one key is Ada's and
    /// another is Bo's.
    fn new([root, ada, bo]: &[String; 3], [here, there]: [Run; 2]) -> Result<Board, String> {
        let secret = |seed: &String| Secret::new(seed).map_err(words);
        let (root, ada, bo) = (secret(root)?, secret(ada)?, secret(bo)?);
        let start = mk_genesis("board", &root.public().as_str()[..32]).map_err(words)?;
        let actor = |name| Actor::new(name).map_err(words);
        let keys = [(actor("ada")?, ada.public()), (actor("bo")?, bo.public())];
        let vocabulary = Declaration::admit(SCHEMA).map_err(|refusal| refusal.detail)?;
        let copy = |name: &'static str, run: Run, mine: Secret, other: PublicKey| {
            let writer = Writer {
                run,
                actor: actor(name)?,
                key: Keys {
                    key: mine.public(),
                    root: root.public(),
                    roots: BTreeSet::new(),
                },
                // A press says its instant since 1970.
                epoch: 0,
            };
            let first = signed_by(&root, added(&start, &keys));
            Ok::<_, String>(Side {
                actor: name,
                shelf: Shelf::among(&vocabulary, writer, start.clone(), first, [other], LETTER),
                secret: mine,
                draft: String::new(),
            })
        };
        let (for_ada, for_bo) = (bo.public(), ada.public());
        Ok(Board {
            root: root.public(),
            copies: [
                copy("ada", here, ada, for_ada)?,
                copy("bo", there, bo, for_bo)?,
            ],
            last: Ok(()),
        })
    }

    /// A write is an event, a change that rests on the writes it replaces, and the writer's signature of the change,
    /// which the writer's device makes before the change goes to anybody.
    /// Its stamp says when the writer pressed. It orders nothing: ancestry says which write replaces which.
    fn write(&mut self, who: Who, pressed: Moment) -> Result<(), String> {
        let copy = &mut self.copies[who as usize];
        let at = u64::try_from(pressed.0).map_err(words)?;
        copy.shelf.seal(
            &copy.draft.trim().to_owned(),
            at,
            Over::Screen(&copy.shelf.heads()?),
        )?;
        copy.draft.clear();
        Ok(())
    }

    /// What a copy shows: each write that no later write replaced, and when. Two where two people wrote apart.
    /// A write of the other person counts only where their key, as the root gave it, signed it.
    fn read(&self, copy: &Side) -> Result<Vec<(String, Moment)>, String> {
        let latest = copy.shelf.read().latest(&self.root).map_err(words)?;
        let said = latest.into_iter().filter_map(|write| {
            let at = instant_of(write.event.at()).and_utc();
            Some((Words::event(write.event)?, Moment(at.timestamp_millis())))
        });
        Ok(said.collect())
    }

    /// A real connection to another person would carry the letters that this hands over.
    fn join(&mut self) -> Result<(), String> {
        let [ada, bo] = &mut self.copies;
        let (ada, bo) = ((&mut ada.shelf, &ada.secret), (&mut bo.shelf, &bo.secret));
        meet(ada, bo).map(|_| ())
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
            Err(error) => vec![label(error)],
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
            button(
                "Write",
                Go::Press(When::Release, Handler::new(who, Msg::Write)),
            )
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

fn words(error: impl std::fmt::Display) -> String {
    error.to_string()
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
    type Model = Result<Board, String>;
    type Msg = Msg;
    type Effect = Never;
    /// The seeds of the root's key, of Ada's and of Bo's, and the names of the runs of the two copies. The host draws
    /// them (`web/src/board/main.ts`), so the code holds no secret.
    type Flags = ([String; 3], [Run; 2]);
    type Slot = Never;
    type Sub = Never;

    fn init((seeds, runs): Self::Flags) -> (Self::Model, Vec<Never>) {
        (Board::new(&seeds, runs), Vec::new())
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
        board.last = done;
        Vec::new()
    }

    fn view(model: &Self::Model) -> Node<Msg> {
        let board = match model {
            Ok(board) => board,
            Err(error) => return label(error.clone()),
        };
        let refused = board.last.clone().err().map(label);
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
