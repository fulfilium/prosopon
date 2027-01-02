//! A program as a host page drives it: flags and inputs as JSON, events by id, patches as bytes,
//! effects as JSON. The host names each ask by a [`Handle`] and never reads one. [`export_element!`](crate::export_element) makes it a wasm-bindgen class,
//! and [`export_application!`](crate::export_application) one that also hears the address.

use prodrome_json::FromJson;
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::collections::{BTreeMap, BTreeSet};

use crate::application::{Application, Requested};
use crate::asks::{Answerable, Answerer, Arrival, Asks, Handle, Kinded};
use crate::at::{At, Frontier, ReadAt};
use crate::node::{Never, On};
use crate::patch;
use crate::program::{Covered, Frame, Hearing, Program, Runtime, Source, Whose};
use crate::state::ObjectKey;
use crate::still::{News, Path};
use crate::subpatch::SubPatch;

/// `value` as the JSON that crosses to the host page; `what` names it in a failure.
#[doc(hidden)]
pub fn printed(what: &str, value: &impl Serialize) -> Result<String, String> {
    serde_json::to_string(value).map_err(|e| format!("{what}: {e}"))
}

/// The host holds each ask a program wrote, by the program's own `Slot`, and the program gets back
/// the ask a handle names. An ask is the program's: an effect's asks, a source's slot.
pub trait Hosted: Program<Model: Clone, Flags: FromJson, Slot: Kinded, Sub: Serialize> {
    /// An effect as the host reads it, each ask as a handle.
    type Told: Serialize + Answerable;
    /// `ask` gives each ask of the effect a handle, once.
    fn told(effect: Self::Effect, ask: impl FnMut(Self::Slot) -> Handle) -> Self::Told;

    /// An input as the host prints it, each ask as a handle.
    type Input: FromJson + Frontier;
    /// `ask` gives the ask its handle names, and none for a handle that names no ask of this case;
    /// the input then steps nothing.
    fn input(
        input: Self::Input,
        ask: impl FnOnce(Handle) -> Option<Self::Slot>,
    ) -> Option<Self::Msg>;
    /// An input whose answer the host hands over beside it as text, in UTF-8: the program parses
    /// that text once, into the type that reads it, and no answer is printed inside an input's JSON.
    type Reply: FromJson + Frontier;
    fn reply(
        reply: Self::Reply,
        text: Vec<u8>,
        ask: impl FnOnce(Handle) -> Option<Self::Slot>,
    ) -> Option<Self::Msg>;

    /// `{"flags": …, "inputs": […]}` that a worker hands the page's class on the same module
    /// (`web/src/pages/rehearse.ts`), so the code a page's first readings run, its class's
    /// exports included, is compiled before the page needs it.
    #[must_use]
    fn rehearsal() -> Option<&'static str> {
        None
    }
}

/// A program that asks its host nothing and listens to nothing. No effect leaves it and no answer comes back, so its
/// boundary with the host is settled by its types: `impl Silent for Counter {}` is all it takes to be [`Hosted`].
pub trait Silent:
    Program<Model: Clone, Flags: FromJson, Effect = Never, Slot = Never, Sub = Never>
{
}

impl<P: Silent> Hosted for P {
    type Told = Never;
    fn told(effect: Never, _: impl FnMut(Never) -> Handle) -> Never {
        match effect {}
    }

    type Input = Never;
    fn input(input: Never, _: impl FnOnce(Handle) -> Option<Never>) -> Option<P::Msg> {
        match input {}
    }

    type Reply = Never;
    fn reply(reply: Never, _: Vec<u8>, _: impl FnOnce(Handle) -> Option<Never>) -> Option<P::Msg> {
        match reply {}
    }
}

/// The handle a message came through, if it came through one, and how it is to be heard.
struct Named {
    handle: Option<Handle>,
    hearing: Hearing,
}

impl Named {
    /// A message that came through no handle is a reading, unless the state it was read at says that it is the
    /// person's ([`ReadAt::Own`]).
    const fn outside() -> Self {
        Self {
            handle: None,
            hearing: Hearing::Reading,
        }
    }
}

/// Whose the asks of a frame are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Asker {
    /// The person's, whose step on this page made the frame.
    Step,
    /// The person's, whose opening of the page or whose ask led to the frame, save a timer's: no step of theirs
    /// began it, and a page that begins it again at each answer never ends it.
    Led,
    /// Nobody's here.
    Outside,
}

/// How the host tells what the state a message was read at holds of the person's writes.
pub type Cover = Box<dyn Fn(&At, &BTreeSet<ObjectKey>) -> Covered>;

pub struct Host<P: Hosted> {
    /// Reads the state a message names. By default the state is the objects it lists; a host that keeps a replica of
    /// the box installs one that follows its history.
    cover: Cover,
    runtime: Runtime<P>,
    asks: Asks<P::Slot>,
    effects: Vec<P::Told>,
    /// The last state each source was read at, which a write named later is judged by.
    last: BTreeMap<Option<Source<P::Slot>>, At>,
    subs: Vec<SubPatch<Handle, P::Sub>>,
    /// The element each press came from, drawn busy, and the asks it waits for that are not yet
    /// answered: the keeps of its step that are the person's, or every ask of a step that has none.
    /// The element is drawn as the view says when its last one is answered.
    pressed: BTreeMap<u32, BTreeSet<Handle>>,
    /// The asks that are the person's and are not yet answered, those of the opening and of their own steps among
    /// them: the answer to one is the person's, not a reading.
    theirs: BTreeSet<Handle>,
}

impl<P: Hosted> Host<P> {
    pub fn start(flags: &str) -> Result<(Self, Vec<u8>), String> {
        let flags = prodrome_json::from_str(flags).map_err(|e| format!("flags: {e}"))?;
        let (runtime, frame) = Runtime::start(flags);
        let mut host = Self {
            cover: Box::new(At::named),
            runtime,
            asks: Asks::default(),
            effects: Vec::new(),
            last: BTreeMap::new(),
            subs: Vec::new(),
            pressed: BTreeMap::new(),
            theirs: BTreeSet::new(),
        };
        let patches = host.took(frame, Asker::Led).0;
        Ok((host, patches))
    }

    /// A bad input steps nothing, and neither does one that names an ask this host holds no more:
    /// that is `None`, as an event no handler took.
    /// What the state the input names holds of the person's writes is the host's to tell, from the state
    /// alone: the program never sees it.
    pub fn input(&mut self, input: &str) -> Result<Option<Vec<u8>>, String> {
        let input: P::Input = prodrome_json::from_str(input).map_err(|e| format!("input: {e}"))?;
        let read = input.at();
        let mut named = Named::outside();
        let msg = P::input(input, |handle| self.name(handle, &mut named));
        let patches = msg.map(|msg| self.heard(msg, &named, read));
        Ok(self.settled(patches))
    }

    /// Reads states by `cover` from now on: a host that keeps a replica of the box tells what a state holds by the
    /// history it keeps.
    pub fn cover_with(&mut self, cover: Cover) {
        self.cover = cover;
    }

    /// The person wrote `object`, on this page or another: it is pending until a state that holds it is heard. The
    /// patches of what waited for it, when a state already heard holds it.
    pub fn wrote(&mut self, object: String) -> Option<Vec<u8>> {
        let name = ObjectKey(object);
        let one = BTreeSet::from([name.clone()]);
        let read: Vec<_> = self
            .last
            .iter()
            .map(|(source, at)| (source.clone(), (self.cover)(at, &one)))
            .collect();
        let patches = self.runtime.pend(name, read);
        self.settled((!patches.is_empty()).then_some(patches))
    }

    /// As [`Host::input`]; the reply's text is the program's to parse.
    pub fn reply(&mut self, reply: &str, text: Vec<u8>) -> Result<Option<Vec<u8>>, String> {
        let reply: P::Reply = prodrome_json::from_str(reply).map_err(|e| format!("reply: {e}"))?;
        let read = reply.at();
        let mut named = Named::outside();
        let msg = P::reply(reply, text, |handle| self.name(handle, &mut named));
        let patches = msg.map(|msg| self.heard(msg, &named, read));
        Ok(self.settled(patches))
    }

    /// The painted elements in view, and the one among them that the browser keeps in its place, which decide what a
    /// reading may move. The patches of what this lets the page show.
    pub fn look(&mut self, anchor: Option<u32>, ids: &[u32]) -> Option<Vec<u8>> {
        let patches = self.runtime.look(anchor, ids);
        self.settled((!patches.is_empty()).then_some(patches))
    }

    /// Nobody looks at the page until [`Host::show`]: a reading builds no view.
    pub fn hide(&mut self) {
        self.runtime.hide();
    }

    /// Shows the model now, whatever that moves. Nothing when the page shows it already.
    pub fn show(&mut self) -> Option<Vec<u8>> {
        let patches = self.runtime.apply();
        self.settled((!patches.is_empty()).then_some(patches))
    }

    /// As [`Runtime::news`].
    #[must_use]
    pub fn news(&self) -> News {
        self.runtime.news()
    }

    /// As [`Runtime::seen`].
    pub fn seen(&self) -> &P::Model {
        self.runtime.seen()
    }

    /// As [`Runtime::rows`].
    #[must_use]
    pub fn rows(&self) -> Vec<(u32, Path)> {
        self.runtime.rows()
    }

    /// As [`Runtime::model_rows`].
    #[must_use]
    pub fn model_rows(&self) -> Vec<Path> {
        self.runtime.model_rows()
    }

    /// The asks of the person's own that wait for their answer. What that answer does to the page is shown at once.
    #[must_use]
    pub fn awaited(&self) -> &BTreeSet<Handle> {
        &self.theirs
    }

    /// As [`Runtime::next_new`].
    pub fn next_new(&mut self) -> Option<u32> {
        self.runtime.next_new()
    }

    /// An event the handler of element `id` took. `at` is what the person touched, as the host
    /// found it: the painted element that carries the intent, the one that holds the focus under
    /// a key handler, the one that submitted a form; none when there is none. `None` when no
    /// handler took it, so the painter leaves it to the browser; also when the control it
    /// presses is busy.
    pub fn event(&mut self, id: u32, on: u8, words: String, at: Option<u32>) -> Option<Vec<u8>> {
        let on = On::of(on)?;
        let pressed = pressed(on, id, at);
        if pressed.is_some_and(|control| self.runtime.is_busy(control)) {
            return None;
        }
        let frame = self.runtime.event(id, on, words)?;
        let (mut patches, waits) = self.took(frame, Asker::Step);
        if !waits.is_empty()
            && let Some(control) = pressed
            && let Some(mark) = self.runtime.mark_busy(control)
        {
            patches.extend(patch::encode(&[mark]));
            self.pressed.insert(control, waits);
        }
        Some(patches)
    }

    #[must_use]
    pub fn fresh(&self) -> Vec<u8> {
        self.runtime.fresh()
    }

    /// The effects since the host last took them, as a JSON array.
    pub fn effects(&mut self) -> Result<String, String> {
        printed("effects", &self.told())
    }

    /// The effects since the host last took them, for a host that is Rust itself.
    pub fn told(&mut self) -> Vec<P::Told> {
        std::mem::take(&mut self.effects)
    }

    /// The changes to the listeners since the host last took them, as a JSON array, to be applied before the effects.
    pub fn subs(&mut self) -> Result<String, String> {
        printed("subs", &self.listeners())
    }

    /// The changes to the listeners since the host last took them, for a host that is Rust itself.
    pub fn listeners(&mut self) -> Vec<SubPatch<Handle, P::Sub>> {
        std::mem::take(&mut self.subs)
    }

    /// What the program knows, with every message it heard.
    #[must_use]
    pub fn model(&self) -> &P::Model {
        self.runtime.model()
    }

    /// The name of the ask `handle` stands for, for a log line; none if it stands for nothing.
    #[must_use]
    pub fn asked(&self, handle: Handle) -> Option<&'static str> {
        self.asks.kind(handle)
    }

    /// The host will not answer the effect that carries `handle`. The patches that take the mark off a control
    /// that waited for this ask alone, empty if there are none.
    pub fn let_go(&mut self, handle: Handle) -> Vec<u8> {
        self.asks.let_go(handle);
        self.theirs.remove(&handle);
        self.settled(None).unwrap_or_default()
    }

    /// How many handles stand for an ask now.
    #[must_use]
    pub fn held(&self) -> usize {
        self.asks.live()
    }

    /// The person did what the program calls `msg`, for a host that has no elements to press. The patches of the step.
    pub fn sent(&mut self, msg: P::Msg) -> Vec<u8> {
        let frame = self.runtime.own(msg);
        self.took(frame, Asker::Step).0
    }

    /// The ask `handle` names, and how the message that comes through it is to be heard.
    fn name(&mut self, handle: Handle, named: &mut Named) -> Option<P::Slot> {
        let (slot, arrival) = self.asks.resolve(handle)?;
        let hearing = match arrival {
            Arrival::Once if self.theirs.remove(&handle) => Hearing::Asked,
            Arrival::First => Hearing::Load,
            Arrival::Once | Arrival::Later => Hearing::Reading,
        };
        *named = Named {
            handle: Some(handle),
            hearing,
        };
        Some(slot)
    }

    /// A message from outside: the answer to the person's own ask, a source's first message and a
    /// state that only the person's own steps changed, such as a move of the address or what their device says of the
    /// page, are shown at once, what was read at a state that includes a pending write is shown with all that waited, and
    /// any other is a reading, as is news even when it is a source's first. The asks a message of the
    /// person's makes are the person's too, but for a timer's, which nobody waits for.
    fn heard(&mut self, msg: P::Msg, named: &Named, read: ReadAt) -> Vec<u8> {
        // A source that has read nothing has not loaded, so its next message is still its first.
        if let Some(handle) = named.handle
            && read != ReadAt::Unread
        {
            self.asks.took(handle);
        }
        let own = match named.hearing {
            Hearing::Asked => Hearing::Asked,
            Hearing::Own | Hearing::Reading | Hearing::Load => Hearing::Own,
        };
        let (hearing, covered) = match read {
            ReadAt::State { at, whose } => {
                let covered = (self.cover)(&at, &self.runtime.writes());
                self.last.insert(P::holds(&msg), at);
                let hearing = match whose {
                    Whose::Person => own,
                    Whose::Outside => named.hearing,
                };
                (hearing, covered)
            }
            ReadAt::Unread | ReadAt::Unsaid => (named.hearing, Covered::default()),
            ReadAt::Own => (own, Covered::default()),
            ReadAt::News => (Hearing::Reading, Covered::default()),
        };
        let (frame, whose) = self.runtime.hear(msg, hearing, &covered);
        let whose = match (whose, named.handle) {
            // It came through no ask, as a move of the address does.
            (Whose::Person, None) => Asker::Step,
            (Whose::Person, Some(_)) => Asker::Led,
            (Whose::Outside, _) => Asker::Outside,
        };
        self.took(frame, whose).0
    }

    /// `patches` of a step, if there was one, and the patches that take the mark off each
    /// pressed element whose step no longer waits for any ask. `None` when neither is.
    fn settled(&mut self, patches: Option<Vec<u8>>) -> Option<Vec<u8>> {
        let asks = &self.asks;
        let mut cleared = Vec::new();
        self.pressed.retain(|&id, waiting| {
            waiting.retain(|&handle| asks.holds(handle));
            let done = waiting.is_empty();
            if done {
                cleared.extend(self.runtime.clear_busy(id));
            }
            !done
        });
        match (patches, cleared.is_empty()) {
            (None, true) => None,
            (patches, _) => {
                let mut bytes = patches.unwrap_or_default();
                bytes.extend(patch::encode(&cleared));
                Some(bytes)
            }
        }
    }

    /// The frame's listeners and effects as the host reads them, which names each ask by a handle;
    /// its patches, and the handles a press that made the frame waits for. `whose` says which of them are the person's, and an ask of the
    /// same kind as one of theirs that waits is theirs too: it is that one, made again.
    fn took(
        &mut self,
        frame: Frame<P::Effect, P::Slot, P::Sub>,
        whose: Asker,
    ) -> (Vec<u8>, BTreeSet<Handle>) {
        let asks = &mut self.asks;
        self.subs
            .extend(frame.subs.into_iter().filter_map(|patch| match patch {
                SubPatch::Start { slot, source } => Some(SubPatch::Start {
                    slot: asks.subscribe(slot),
                    source,
                }),
                SubPatch::Stop { slot } => asks.stop(&slot).map(|slot| SubPatch::Stop { slot }),
            }));
        let mut asked = BTreeSet::new();
        let told: Vec<_> = frame
            .effects
            .into_iter()
            .map(|effect| {
                P::told(effect, |ask| {
                    let handle = asks.once(ask);
                    asked.insert(handle);
                    handle
                })
            })
            .collect();
        let (mut clocks, mut keeps) = (BTreeSet::new(), BTreeSet::new());
        for answerer in told.iter().filter_map(Answerable::answerer) {
            match answerer {
                Answerer::Clock(handle) => clocks.insert(handle),
                Answerer::Keeping(handle) => keeps.insert(handle),
            };
        }
        let own = match whose {
            Asker::Step => asked.clone(),
            Asker::Led => &asked - &clocks,
            Asker::Outside => BTreeSet::new(),
        };
        let waited: BTreeSet<_> = self
            .theirs
            .iter()
            .filter_map(|&handle| self.asks.kind(handle))
            .collect();
        let again = asked.iter().copied().filter(|&handle| {
            self.asks
                .kind(handle)
                .is_some_and(|kind| waited.contains(kind))
        });
        self.theirs.extend(again.chain(own));
        self.effects.extend(told);
        (frame.patches, if keeps.is_empty() { asked } else { keeps })
    }
}

/// The control an event presses, the one that is busy while its step waits: a click, the
/// element that took it; an intent, a key, a submit, the element the host found; never a field's
/// own event, which a person goes on typing into, and never a stroke, which presses nothing that is drawn. A key handler's own element is not the control
/// pressed: it holds other controls.
fn pressed(on: On, taken_by: u32, at: Option<u32>) -> Option<u32> {
    match on {
        On::Click | On::Press | On::Down => Some(taken_by),
        On::Keydown => at.filter(|&control| control != taken_by),
        On::Intent | On::Submit => at,
        On::Input | On::Toggle | On::Files | On::Stroke | On::Fingers | On::Slide => None,
    }
}

impl<P: Hosted + Application<Url: DeserializeOwned, Origin: DeserializeOwned>> Host<P> {
    /// The address moved, by any cause; a bad address steps nothing.
    pub fn changed(&mut self, url: &str) -> Result<Vec<u8>, String> {
        let url = serde_json::from_str(url).map_err(|e| format!("url: {e}"))?;
        Ok(self.sent(P::url_changed(url)))
    }

    /// A link followed or an open asked; a bad request steps nothing.
    pub fn requested(&mut self, request: &str) -> Result<Vec<u8>, String> {
        let request: Requested<P::Url, P::Origin> =
            serde_json::from_str(request).map_err(|e| format!("request: {e}"))?;
        Ok(self.sent(P::url_requested(request)))
    }
}

/// The class of [`export_element!`](crate::export_element) over the application `$program`,
/// with `changed(url)` and `requested(json)`.
#[macro_export]
macro_rules! export_application {
    ($class:ident = $program:ty) => {
        $crate::export_element!($class = $program);

        #[wasm_bindgen::prelude::wasm_bindgen]
        impl $class {
            /// JSON of the application's `Url`.
            pub fn changed(&mut self, url: &str) -> Result<Vec<u8>, wasm_bindgen::JsError> {
                self.host
                    .changed(url)
                    .map_err(|e| wasm_bindgen::JsError::new(&e))
            }

            /// JSON of a `Requested`.
            pub fn requested(&mut self, request: &str) -> Result<Vec<u8>, wasm_bindgen::JsError> {
                self.host
                    .requested(request)
                    .map_err(|e| wasm_bindgen::JsError::new(&e))
            }
        }
    };
}

/// A wasm-bindgen class `$class` over the element `$program`: `new(flags)`, `first()` (the first
/// paint), `input(json)`, `reply(json, text)`, `event(id, on, words, at)`, `look(ids)`, `hide()`, `show()`, `news()`, `next_new()`, `fresh()`, `effects()`,
/// `subs()`, `asked(handle)`, `let_go(handle)`, and the static `rehearsal()`. Needs `wasm-bindgen`.
#[macro_export]
macro_rules! export_element {
    ($class:ident = $program:ty) => {
        #[wasm_bindgen::prelude::wasm_bindgen]
        pub struct $class {
            host: $crate::host::Host<$program>,
            first: Vec<u8>,
        }

        #[wasm_bindgen::prelude::wasm_bindgen]
        impl $class {
            #[wasm_bindgen::prelude::wasm_bindgen(constructor)]
            pub fn new(flags: &str) -> Result<$class, wasm_bindgen::JsError> {
                let (host, first) =
                    $crate::host::Host::start(flags).map_err(|e| wasm_bindgen::JsError::new(&e))?;
                Ok($class { host, first })
            }

            pub fn first(&mut self) -> Vec<u8> {
                std::mem::take(&mut self.first)
            }

            /// `undefined` when the input names an ask the page no longer holds.
            pub fn input(&mut self, input: &str) -> Result<Option<Vec<u8>>, wasm_bindgen::JsError> {
                self.host
                    .input(input)
                    .map_err(|e| wasm_bindgen::JsError::new(&e))
            }

            pub fn reply(
                &mut self,
                reply: &str,
                text: Vec<u8>,
            ) -> Result<Option<Vec<u8>>, wasm_bindgen::JsError> {
                self.host
                    .reply(reply, text)
                    .map_err(|e| wasm_bindgen::JsError::new(&e))
            }

            pub fn event(
                &mut self,
                id: u32,
                on: u8,
                words: String,
                at: Option<u32>,
            ) -> Option<Vec<u8>> {
                self.host.event(id, on, words, at)
            }

            pub fn fresh(&self) -> Vec<u8> {
                self.host.fresh()
            }

            /// The painted elements in view, and the one that the browser keeps in its place; the patches of what this lets the page show.
            pub fn look(&mut self, anchor: Option<u32>, ids: &[u32]) -> Option<Vec<u8>> {
                self.host.look(anchor, ids)
            }

            /// Nobody looks at the page until `show`.
            pub fn hide(&mut self) {
                self.host.hide();
            }

            /// Shows the model now, whatever that moves.
            pub fn show(&mut self) -> Option<Vec<u8>> {
                self.host.show()
            }

            /// What the reader is told of what they cannot see, as JSON.
            pub fn news(&self) -> Result<String, wasm_bindgen::JsError> {
                $crate::host::printed("news", &self.host.news())
                    .map_err(|e| wasm_bindgen::JsError::new(&e))
            }

            /// The element of the first new row out of view, told from then on.
            pub fn next_new(&mut self) -> Option<u32> {
                self.host.next_new()
            }

            pub fn effects(&mut self) -> Result<String, wasm_bindgen::JsError> {
                self.host
                    .effects()
                    .map_err(|e| wasm_bindgen::JsError::new(&e))
            }

            pub fn subs(&mut self) -> Result<String, wasm_bindgen::JsError> {
                self.host.subs().map_err(|e| wasm_bindgen::JsError::new(&e))
            }

            /// The name of the ask `handle` stands for, `undefined` if it stands for none.
            pub fn asked(&self, handle: u32) -> Option<String> {
                self.host
                    .asked($crate::asks::Handle(handle))
                    .map(str::to_owned)
            }

            /// The host will not answer the effect that carries `handle`; the patches, if the
            /// control it was pressed from is now drawn as the view says.
            pub fn let_go(&mut self, handle: u32) -> Vec<u8> {
                self.host.let_go($crate::asks::Handle(handle))
            }

            /// The person wrote `object`, on this page or another; the patches of what waited for it.
            pub fn wrote(&mut self, object: String) -> Option<Vec<u8>> {
                self.host.wrote(object)
            }

            pub fn rehearsal() -> Option<String> {
                <$program as $crate::host::Hosted>::rehearsal().map(str::to_owned)
            }
        }
    };
}
