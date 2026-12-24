//! A board that two people hold. It has an event of its own, each person signs what they write, a copy shows only what
//! the board's root vouches for, and the Prodrome's exchange joins the copies. `nix run .#prosopon-board` serves it.
#![forbid(unsafe_code)]

use chrono::DateTime;
use components::{
    Back, Field, Go, Heard, Keyed, Said, Typed, button, button_unavailable, column, field, instant,
    label, page,
};
use prodrome::change::mk_change;
use prodrome::dag::Dag;
use prodrome::declared::{Datum, Declaration, Declared};
use prodrome::event::{Actor, Envelope, Hash, canonical_envelope, parse_event, seal_hash};
use prodrome::exchange::{Letter, Peer, SignedReport};
use prodrome::fold::{Product, read};
use prodrome::fpl::{datetime_of, instant_of};
use prodrome::genesis::mk_genesis;
use prodrome::literal::{ProdromeError, Value, print_literal};
use prodrome::policy::{Proven, Untrusted};
use prodrome::registers::{deps_for, fold};
use prodrome::schema::Schema;
use prodrome::sign::{KeyAdded, PublicKey, Secret};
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

/// One person's copy: the objects it holds, the key it signs with, and what it knows of the other copy.
#[derive(Clone)]
pub struct Holder {
    actor: &'static str,
    secret: Secret,
    held: Dag<Declared>,
    peer: Peer,
    sent: String,
    draft: String,
}

/// Holds `object` under its name, the hash of its print.
fn hold(held: &mut Dag<Declared>, object: Envelope<Declared>) -> Hash {
    let name = seal_hash(&object);
    held.grow([(name, object)].into());
    name
}

/// The two copies, and what each of them trusts.
#[derive(Clone)]
pub struct Board {
    schema: Declaration,
    genesis: Hash,
    /// The one key each copy trusts to say whose a key is.
    root: PublicKey,
    copies: [Holder; 2],
    refused: Said,
}

impl Board {
    /// Both copies start from the same three facts: the board exists, and the root says that one key is Ada's and
    /// another is Bo's.
    fn new([root, ada, bo]: &[String; 3]) -> Result<Board, ProdromeError> {
        let (root, ada, bo) = (Secret::new(root)?, Secret::new(ada)?, Secret::new(bo)?);
        let schema =
            Declaration::admit(SCHEMA).map_err(|refusal| ProdromeError::invalid(refusal.detail))?;
        let start: Envelope<Declared> =
            Envelope::Genesis(mk_genesis("board", &root.public().as_str()[..32])?);
        let genesis = seal_hash(&start);
        let mut shared = Dag::from_texts(&schema, [canonical_envelope(&start)]);
        for (actor, key) in [("ada", ada.public()), ("bo", bo.public())] {
            let added = KeyAdded {
                genesis,
                actor: Actor::new(actor)?,
                key,
            };
            let added = hold(&mut shared, Envelope::KeyAdded(added));
            let signed = root.sign_whole(&shared, &added)?;
            hold(&mut shared, Envelope::Signed(signed));
        }
        let copy = |actor, secret| Holder {
            actor,
            secret,
            held: shared.clone(),
            peer: Peer::new([]),
            sent: String::new(),
            draft: String::new(),
        };
        Ok(Board {
            root: root.public(),
            copies: [copy("ada", ada), copy("bo", bo)],
            schema,
            genesis,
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
        let replaced = deps_for(
            &fold(&copy.held.nodes()?),
            &copy.held.key(&self.genesis),
            &event,
        )?;
        let change = hold(
            &mut copy.held,
            Envelope::Change(mk_change(self.genesis, replaced, event)?),
        );
        let signed = copy.secret.sign_whole(&copy.held, &change)?;
        hold(&mut copy.held, Envelope::Signed(signed));
        copy.draft.clear();
        Ok(())
    }

    /// What a copy shows: each write that no later write replaced, and when. Two where two people wrote apart.
    /// A write counts only where its writer's key, as the root gave it, signed it.
    fn read(&self, copy: &Holder) -> Result<Vec<(String, Moment)>, ProdromeError> {
        let policy = Proven::new(Untrusted::none(), [self.root.clone()], &copy.held);
        let nodes = copy.held.nodes()?;
        let state = fold(&nodes);
        let mut words = Vec::new();
        for (_, writes) in state.entities() {
            let registers = read(writes, None, &policy);
            for slot in self.schema.registers() {
                for write in registers.reading(slot) {
                    if let Some(Datum::Text(said)) = write.event.written(slot) {
                        let at = instant_of(write.event.at()).and_utc();
                        words.push((said.clone(), Moment(at.timestamp_millis())));
                    }
                }
            }
        }
        Ok(words)
    }

    /// Ada's copy speaks first, and each answers until neither owes the other anything.
    fn join(&mut self) -> Result<(), ProdromeError> {
        const LIMIT: usize = 64 << 10;
        let [mut from, mut to] = self.copies.each_mut();
        let first = from
            .peer
            .letter(&from.held, |name| from.held.print(name), LIMIT)?;
        from.sent = first.sign(&from.secret, &to.secret.public()).print();
        let mut carried = Some(from.sent.clone());
        while let Some(text) = carried {
            // A real connection to another person would start here: `text` is all that it carries.
            let letter = Letter::<SignedReport>::parse(&text)?;
            // A stranger's text has no name until it is read: this call reads each one and computes its name.
            let arrived = Dag::<Declared>::from_texts(&self.schema, letter.prints);
            to.held.grow(arrived.objects().clone());
            let (writer, report) = letter.report.open(&to.secret.public())?;
            if writer == from.secret.public() {
                to.peer.hear(report);
            }
            let owed = to.peer.tell(&to.held, |name| to.held.print(name), LIMIT)?;
            let owed = owed.map(|letter| letter.sign(&to.secret, &from.secret.public()).print());
            carried = owed.filter(|text| *text != to.sent);
            if let Some(text) = &carried {
                to.sent.clone_from(text);
            }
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
