//! Things cross the bridge as they are, and what does not say bytes is refused. Whose a kept thing
//! is says whether it moves a page that is scrolled up.

use proptest::prelude::*;
use prosopon::{Device, Effect, Input, Keeping, Name, Never, Nothing, Root, Thing};
use viewtree::gap::Unkept;
use viewtree::host::{Host, Hosted};
use viewtree::node::{el, text};
use viewtree::{Beside, Handle, News, Node, Program, Source, Subs, Tag, Whose};

type In = Input<Nothing, Never, u32, u32, Beside>;

fn read<T: prodrome_json::FromJson>(json: &serde_json::Value) -> Option<T> {
    prodrome_json::from_slice(json.to_string().as_bytes()).ok()
}

proptest! {
    #[test]
    fn a_thing_is_read_as_it_was_written(bytes: Vec<u8>) {
        let thing = Thing::from(bytes);
        let told = serde_json::json!({
            "type": "Changed", "ask": 3, "whose": "Outside", "things": [thing], "gone": [thing.name()]
        });
        let Some(Input::Changed { ask: 3, whose: Whose::Outside, things, gone }) = read::<In>(&told) else {
            return Err(TestCaseError::fail("read as another input"));
        };
        prop_assert_eq!(&things, std::slice::from_ref(&thing));
        prop_assert_eq!(gone, [thing.name()]);
    }
}

#[test]
fn what_the_host_says_is_read_once_and_nothing_else_is() {
    let device = |json| read::<Device>(&json);
    let held = vec![Thing::from("oats".to_owned())];
    assert_eq!(
        device(serde_json::json!({ "type": "Clearable", "things": ["b2F0cw=="] })),
        Some(Device::Clearable { things: held })
    );
    assert_eq!(
        device(serde_json::json!({ "type": "Barred" })),
        Some(Device::Barred)
    );
    assert_eq!(
        device(serde_json::json!({ "type": "Lasting", "things": ["not base64"] })),
        None
    );
    assert_eq!(device(serde_json::json!({ "type": "Lasting" })), None);
    assert_eq!(read::<Name>(&serde_json::json!("b2F0cw==")), None);
    let kept = serde_json::json!({ "type": "Kept", "ask": 7, "keeping": "NoRoom" });
    assert!(matches!(
        read::<In>(&kept),
        Some(Input::Kept {
            ask: 7,
            keeping: Keeping::Unkept(Unkept::NoRoom)
        })
    ));
}

/// The host stores a thing under this name, so what is already on a device is found by it.
#[test]
fn a_thing_goes_to_the_host_under_its_sha_256() {
    assert_eq!(
        serde_json::json!(Effect::<u32, serde_json::Value, Never>::Keep {
            ask: 7,
            roots: vec![Root {
                thing: Thing::from("abc".to_owned()),
                whose: Whose::Person,
                rests: vec![Thing::from(String::new())],
                instead: vec![Thing::from("abc".to_owned()).name()],
            }],
        }),
        serde_json::json!({
            "type": "Keep", "ask": 7,
            "roots": [{
                "thing": { "name": "ungWv48Bz+pBQUDeXa4iI7ADYaOWF3qctBD/YfIAFa0=", "thing": "YWJj" },
                "whose": "Person",
                "rests": [{ "name": "47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU=", "thing": "" }],
                "instead": ["ungWv48Bz+pBQUDeXa4iI7ADYaOWF3qctBD/YfIAFa0="]
            }]
        })
    );
}

/// A page that lists what its device keeps.
struct Shelf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Slot {
    Kept,
}

viewtree::kinded!(Slot: Kept);

#[derive(Clone)]
struct Changed(Vec<Thing>);

impl Program for Shelf {
    type Model = Vec<Thing>;
    type Msg = Changed;
    type Effect = Never;
    type Flags = ();
    type Slot = Slot;
    type Sub = ();

    fn init((): ()) -> (Vec<Thing>, Vec<Never>) {
        (Vec::new(), Vec::new())
    }

    fn update(things: &mut Vec<Thing>, Changed(more): Changed) -> Vec<Never> {
        things.extend(more);
        Vec::new()
    }

    fn view(things: &Vec<Thing>) -> Node<Changed> {
        // A row stands above the things and one below, so that whatever comes moves a row in view.
        let row = |key: String| (key.clone(), el(Tag::Li).child(text(key)).node());
        let [top, end] = ["top", "end"].map(|key| row(key.to_owned()));
        let things = things
            .iter()
            .map(|thing| row(serde_json::json!(thing).to_string()));
        el(Tag::Ul)
            .rows([top].into_iter().chain(things).chain([end]))
            .node()
    }

    fn holds(_: &Changed) -> Option<Source<Slot>> {
        Some(Source::Slot(Slot::Kept))
    }

    fn subscriptions(_: &Vec<Thing>) -> Subs<Slot, ()> {
        Subs::new().with(Slot::Kept, ())
    }
}

type Told = prosopon::Input<Never, Handle, Handle, Handle, Beside>;

impl Hosted for Shelf {
    type Told = Never;
    fn told(never: Never, _: impl FnMut(Slot) -> Handle) -> Never {
        match never {}
    }
    type Input = Told;
    fn input(input: Told, ask: impl FnOnce(Handle) -> Option<Slot>) -> Option<Changed> {
        match input {
            Told::Changed {
                ask: handle,
                things,
                ..
            } => ask(handle).map(|Slot::Kept| Changed(things)),
            Told::Context(never) => match never {},
            Told::Moved { .. }
            | Told::Held { .. }
            | Told::Answered { .. }
            | Told::Kept { .. }
            | Told::Heard { .. }
            | Told::Opened { .. }
            | Told::Lost { .. } => None,
        }
    }
    type Reply = Told;
    fn reply(reply: Told, _: Vec<u8>, ask: impl FnOnce(Handle) -> Option<Slot>) -> Option<Changed> {
        Self::input(reply, ask)
    }
}

/// A page that is scrolled up, so that what waits for its reader does not move it.
fn scrolled_up() -> Host<Shelf> {
    let (mut host, _) = Host::<Shelf>::start("null").expect("it starts");
    host.look(None, &(0..100).collect::<Vec<_>>());
    host
}

fn keeps(host: &mut Host<Shelf>, whose: Whose, thing: &str) {
    let thing = Thing::from(thing.to_owned());
    let told = serde_json::json!({ "type": "Changed", "ask": 0, "whose": whose, "things": [thing], "gone": [] });
    host.input(&told.to_string())
        .expect("an input")
        .expect("a live ask");
}

/// What the reader is told when `rows` rows are new.
fn told(rows: u32) -> String {
    let news = if rows == 0 {
        News::None
    } else {
        News::New { rows }
    };
    serde_json::to_string(&news).expect("news is written")
}

/// The same when the thing is the first word of its source, as when a page keeps what it was sent.
#[test]
fn a_page_that_is_scrolled_up_keeps_a_thing_from_outside_and_nothing_moves() {
    let mut host = scrolled_up();
    keeps(&mut host, Whose::Outside, "a letter");
    assert_eq!(host.news(), Ok(told(1)));
}

proptest! {
    /// A thing of the person's is shown as it comes, and lets in nothing else.
    #[test]
    fn what_waits_is_what_came_from_outside(theirs: Vec<bool>) {
        let mut host = scrolled_up();
        let mut outside = 0;
        for (n, theirs) in theirs.into_iter().take(8).enumerate() {
            let whose = if theirs { Whose::Person } else { Whose::Outside };
            outside += u32::from(!theirs);
            keeps(&mut host, whose, &n.to_string());
            prop_assert_eq!(host.news(), Ok(told(outside)));
        }
    }
}
