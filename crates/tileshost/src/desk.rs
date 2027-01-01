//! A desk: what an application adds to a [`Stage`], and the questions a host asks of the two.

use std::fmt::Debug;

use components::{Application, Listed, Offers, Opened};
use prosopon::Never;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use tiles::{Address, Px, Size, application};
use ts_rs::TS;

use crate::bar::{Beside, Homes};
use crate::{Dressed, Front, HomeStands, Press, Stage, Step, Touch};

/// A desktop and the data of the application whose pages stand on it. What is a function here is one of the data as it
/// is now, so a page or a line that is told late misses nothing.
pub trait Desk: Sized {
    type Page: Dressed;
    /// What the program of a page is told.
    type Told: Serialize;
    /// What the application itself can do from the line at the bottom. [`Never`] where it offers nothing.
    type Act: Offered;
    /// What a page posts. [`Never`] where no page posts.
    type Posted: DeserializeOwned;

    /// The desk that `kept` holds, as [`Desk::kept`] answered it on this device, else as it begins. `address` is the
    /// desktop's address that the document opens at, which the host then arrives at: it is read here only for what the
    /// data hangs on, such as the store to read.
    fn open(kept: Option<&str>, address: &str) -> Self;
    fn stage(&self) -> &Stage<Self::Page>;
    fn stage_mut(&mut self) -> &mut Stage<Self::Page>;
    /// What `page` is called over its window.
    fn name(&self, page: &Self::Page) -> String;
    /// What the page of `address` is called; "Not there" where it names none.
    fn called(&self, address: &str) -> String {
        Self::Page::parse(address).map_or_else(|| "Not there".into(), |page| self.name(&page))
    }
    fn told(&self, page: &Self::Page) -> Self::Told;
    fn does(&mut self, act: Self::Act) -> Option<Step>;
    fn posted(&mut self, posted: Self::Posted);

    /// What the device keeps; `None` where the address holds all of it.
    fn kept(&self) -> Option<String> {
        None
    }

    /// The things of a list, in the order it shows them, which ↑ and ↓ turn; none of a page that is no list.
    fn things(&self, _list: &Self::Page) -> Vec<Self::Page> {
        Vec::new()
    }

    /// What the line offers for the page in focus.
    fn acts(&self) -> Vec<Self::Act> {
        Vec::new()
    }

    /// The applications of Home, in the order of the bar. Where there are none, no Home stands.
    fn applications(&self) -> Vec<Application> {
        Vec::new()
    }
}

/// An action of an application on the line at the bottom, as data, which the desk performs ([`Desk::does`]).
pub trait Offered: Clone + Debug + Serialize + DeserializeOwned {
    /// Its words and keys, in [`components::offers!`], and `does` as what a press does.
    fn offer<M: Clone + 'static>(&self, does: M) -> Offers<M>;
}

impl Offered for Never {
    fn offer<M: Clone + 'static>(&self, _: M) -> Offers<M> {
        match *self {}
    }
}

/// What a host asks of a desk. `A` is [`Desk::Act`] and `P` is [`Desk::Posted`].
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(tag = "type")]
pub enum Question<A, P> {
    /// [`Stage::arrives`]; the address the entry takes.
    Arrives {
        address: String,
        before: Option<String>,
        front: Front,
    },
    /// [`Stage::room`]; nothing. `home` is where the style sheet places Home.
    Room { w: u32, h: u32, home: HomeStands },
    /// [`Stage::pressed`]; a `Step | null`.
    Pressed { press: Press },
    /// [`Stage::followed`]; a `Followed`.
    Followed { from: String, written: String },
    /// [`Stage::touched`]; an `Answer`.
    Touched { touch: Touch },
    /// [`Stage::drawing`]; a `Drawing<Leaf>`.
    Drawing,
    /// [`Desk::name`]; the words.
    Name { address: String },
    /// [`Desk::told`].
    Told { address: String },
    /// What the line and Home are told ([`Beside`]).
    Beside,
    /// [`Desk::kept`]; the words, or null.
    Kept,
    /// [`Desk::does`]; a `Step | null`.
    Does { act: A },
    /// [`Desk::posted`]; nothing.
    Posted { posted: P },
}

/// The handle on a desk that a browser holds ([`door!`](crate::door!)): each question and its answer in JSON.
pub struct Door<D>(D);

impl<D: Desk> Door<D> {
    #[must_use]
    pub fn open(kept: Option<&str>, address: &str) -> Door<D> {
        Door(D::open(kept, address))
    }

    /// For what an application asks of its own desk beside these questions.
    pub fn desk_mut(&mut self) -> &mut D {
        &mut self.0
    }

    /// The answer to the [`Question`] `question`.
    ///
    /// # Errors
    /// Where `question` is no question of this desk, or asks what an address of no page is told.
    pub fn ask(&mut self, question: &str) -> Result<String, String> {
        let question: Question<D::Act, D::Posted> =
            serde_json::from_str(question).map_err(|e| e.to_string())?;
        let desk = &mut self.0;
        match question {
            Question::Arrives {
                address,
                before,
                front,
            } => written(&desk.stage_mut().arrives(&address, before.as_deref(), front)),
            Question::Room { w, h, home } => {
                let home = if desk.applications().is_empty() {
                    HomeStands::Nowhere
                } else {
                    home
                };
                desk.stage_mut().room(Size { w: Px(w), h: Px(h) }, home);
                written(&())
            }
            Question::Pressed { press } => written(&desk.stage_mut().pressed(&press)),
            Question::Followed {
                from,
                written: link,
            } => written(&desk.stage().followed(&from, &link)),
            Question::Touched { touch } => written(&desk.stage_mut().touched(&touch)),
            Question::Drawing => written(&desk.stage().drawing()),
            Question::Name { address } => written(&desk.called(&address)),
            Question::Told { address } => {
                let page =
                    D::Page::parse(&address).ok_or_else(|| format!("{address:?} names no page"))?;
                written(&desk.told(&page))
            }
            Question::Beside => written(&Beside::of(desk)),
            Question::Kept => written(&desk.kept()),
            Question::Does { act } => written(&desk.does(act)),
            Question::Posted { posted } => {
                desk.posted(posted);
                written(&())
            }
        }
    }
}

fn written(value: &impl Serialize) -> Result<String, String> {
    serde_json::to_string(value).map_err(|e| e.to_string())
}

impl<A> Beside<A> {
    /// What the line and Home are told of `desk`.
    #[must_use]
    pub fn of<D: Desk<Act = A>>(desk: &D) -> Beside<A> {
        let stage = desk.stage();
        let line = stage.standing(|list| desk.things(list), |page| desk.name(page));
        let applications = desk.applications();
        let homes = if applications.is_empty() {
            Homes::Alone
        } else {
            let open = stage.drawing().open.into_iter().filter_map(|name| {
                let page = D::Page::parse(&name.page)?;
                Some(Opened {
                    under: format!("#{}", application(&page).print()),
                    page: Listed {
                        name: desk.name(&page),
                        href: format!("#{}", name.page),
                    },
                })
            });
            Homes::Among {
                applications,
                open: open.collect(),
                front: stage.front(),
            }
        };
        Beside {
            line,
            acts: desk.acts(),
            homes,
        }
    }
}

/// `door!(Name = Desk)` exports `Name`, the browser's handle on the [`Desk`] `Desk`, with `new(kept, address)` and
/// `ask(question)` ([`Door`]). The crate that calls it needs `wasm-bindgen`.
#[macro_export]
macro_rules! door {
    ($class:ident = $desk:ty) => {
        #[wasm_bindgen::prelude::wasm_bindgen]
        pub struct $class($crate::Door<$desk>);

        #[wasm_bindgen::prelude::wasm_bindgen]
        impl $class {
            #[wasm_bindgen::prelude::wasm_bindgen(constructor)]
            #[must_use]
            #[allow(clippy::needless_pass_by_value)]
            pub fn new(kept: Option<String>, address: &str) -> $class {
                $class($crate::Door::open(kept.as_deref(), address))
            }

            /// A `Question` in, its answer out.
            ///
            /// # Errors
            /// As [`tileshost::Door::ask`] says.
            pub fn ask(&mut self, question: &str) -> Result<String, wasm_bindgen::JsError> {
                self.0
                    .ask(question)
                    .map_err(|e| wasm_bindgen::JsError::new(&e))
            }
        }
    };
}
