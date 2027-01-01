//! Four applications on one desktop: Ada's notes, the letters they came from, the talks about them, and an outline of
//! whichever page a person was in last. [`Desk`] is what the browser host of `web/src/prosopon/tiles.ts` steps, and what
//! the page draws it reads from the desktop's `Drawing`. Each page is the program [`Reader`], and the window's bar is
//! [`Bar`].
#![forbid(unsafe_code)]

mod bar;
mod pane;
mod reader;
mod told;

use tiles::{Desktop, Home, Measures, Px, Saved, Size};
use tileshost::{Rules, Stage};

pub use bar::Bar;
pub use pane::{Kind, Leaf, Nth, Pane};
pub use reader::Reader;

/// The lengths of the demo's desktop, in pixels at the 16px root.
const RULES: Rules = Rules {
    measures: Measures {
        divider: Px(16),
        bar: Px(24),
        names: Px(48),
        easy: Size {
            w: Px(340),
            h: Px(420),
        },
        tight: Size {
            w: Px(210),
            h: Px(150),
        },
        tall: Px(320),
    },
    tap: Px(44),
    keep: 8,
};

/// The desktop a device kept, or one of Ada's notes alone where it kept none that can be read.
#[must_use]
pub fn desk(kept: Option<&str>) -> Stage<Pane> {
    let saved = kept.and_then(|kept| serde_json::from_str::<Saved<Pane>>(kept).ok());
    let desktop = saved.and_then(|saved| tiles::load(saved).ok());
    let desktop = desktop.unwrap_or_else(|| Desktop::new(&Pane::Notes));
    let unseen = Size { w: Px(0), h: Px(0) };
    Stage::new(desktop, unseen, RULES)
}

/// The page the outline is about: of the other applications' pages, the one that had the focus last.
#[must_use]
pub fn about(desktop: &Desktop<Pane>) -> Option<Pane> {
    let mut others = desktop.windows().filter(|p| p.home() != Pane::Outline);
    others.next().copied()
}

#[cfg(target_arch = "wasm32")]
mod pages {
    viewtree::export_element!(ReaderPage = crate::Reader);
    viewtree::export_element!(BarPage = crate::Bar);
}

#[cfg(target_arch = "wasm32")]
mod door {
    use serde::Serialize;
    use serde::de::DeserializeOwned;
    use tiles::{Address, Px, Size};
    use tileshost::Stage;
    use wasm_bindgen::prelude::*;

    use crate::Pane;

    /// The desktop on the screen, as the host's `Circuit` reads it. What is JSON is JSON of the types of `tileshost.ts`.
    #[wasm_bindgen]
    pub struct Desk(Stage<Pane>);

    #[wasm_bindgen]
    impl Desk {
        #[wasm_bindgen(constructor)]
        #[must_use]
        #[allow(clippy::needless_pass_by_value)]
        pub fn new(kept: Option<String>) -> Desk {
            Desk(crate::desk(kept.as_deref()))
        }

        /// The desktop for the device to keep, as `new` takes it.
        ///
        /// # Errors
        /// Never: the desktop is plain data.
        pub fn kept(&self) -> Result<String, JsError> {
            written(&tiles::save(self.0.desktop()))
        }

        #[allow(clippy::needless_pass_by_value)]
        pub fn arrives(&mut self, address: &str, before: Option<String>) -> String {
            self.0.arrives(address, before.as_deref())
        }

        pub fn room(&mut self, w: u32, h: u32) {
            self.0.room(Size { w: Px(w), h: Px(h) });
        }

        /// A `Press` in, a `Step | null` out.
        ///
        /// # Errors
        /// Where `press` is no `Press`.
        pub fn pressed(&mut self, press: &str) -> Result<String, JsError> {
            written(&self.0.pressed(&read(press)?))
        }

        /// A `Followed` out: the link `written` of the page `from`.
        ///
        /// # Errors
        /// Never: it is plain data.
        pub fn followed(&self, from: &str, written: &str) -> Result<String, JsError> {
            self::written(&self.0.followed(from, written))
        }

        /// A `Touch` in, an `Answer` out.
        ///
        /// # Errors
        /// Where `touch` is no `Touch`.
        pub fn touched(&mut self, touch: &str) -> Result<String, JsError> {
            written(&self.0.touched(&read(touch)?))
        }

        /// The address of the page the outline is about, or `undefined` where there is none.
        pub fn about(&self) -> Option<String> {
            crate::about(self.0.desktop()).map(|page| page.print())
        }

        /// The `Drawing<Leaf>`.
        ///
        /// # Errors
        /// Never: the drawing is plain data.
        pub fn drawing(&self) -> Result<String, JsError> {
            written(&self.0.drawing())
        }
    }

    fn read<T: DeserializeOwned>(json: &str) -> Result<T, JsError> {
        serde_json::from_str(json).map_err(|e| JsError::new(&e.to_string()))
    }

    fn written(value: &impl Serialize) -> Result<String, JsError> {
        serde_json::to_string(value).map_err(|e| JsError::new(&e.to_string()))
    }
}
