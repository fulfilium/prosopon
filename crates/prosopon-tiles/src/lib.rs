//! Four applications on one desk: Ada's notes, the letters they came from, the talks about them, and an outline of
//! whichever page a person was in last. [`Desk`] is what the browser host of `web/src/prosopon/tiles.ts` steps, and what
//! the page draws it reads from [`Desk::drawing`]. Each page is the program [`Reader`], and the window's bar is [`Bar`].
#![forbid(unsafe_code)]

mod bar;
mod pane;
mod reader;
mod told;

use prosopon::url;
use tiles::{Act, Address, Measures, Policy, Px, Saved, Viewport};
use tileshost::{Drawing, Pull, Way, draw, pull};

pub use bar::{Bar, Lifted};
pub use pane::{Kind, Leaf, Nth, Pane};
pub use reader::Reader;

/// The lengths of the demo's desk, in pixels at the 16px root.
const MEASURES: Measures = Measures {
    divider: Px(16),
    row: Px(48),
    crumb: Px(0),
    tall: Px(480),
};

/// The desk, and the room it stands in.
pub struct Desk {
    tiles: tiles::Desk<Pane>,
    room: Viewport,
    /// The last page in focus that was not in the outline's pane.
    about: Option<Pane>,
}

impl Desk {
    /// The desk a device kept, or one of Ada's notes alone where it kept none that can be read.
    #[must_use]
    pub fn new(kept: Option<&str>) -> Desk {
        let tiles = tiles::Desk::new(&Pane::Notes, Policy::default());
        let mut desk = Desk {
            tiles: tiles.clone(),
            room: Viewport { w: Px(0), h: Px(0) },
            about: None,
        };
        let saved = kept.and_then(|kept| serde_json::from_str::<Saved<Pane>>(kept).ok());
        if let Some(kept) = saved.and_then(|saved| tiles::load(&saved, &tiles).ok()) {
            desk.takes(kept);
        }
        desk
    }

    /// The desk for the device to keep: what the address says, and also the lines between the panes and the
    /// applications on no pane.
    ///
    /// # Errors
    /// Never: the desk is plain data.
    pub fn kept(&self) -> serde_json::Result<String> {
        serde_json::to_string(&tiles::save(&self.tiles))
    }

    /// The address moved: the desk is what it prints, with the lines it has (`tiles::parse`). After an act of the
    /// desk's own, which gave the address, that is no change.
    pub fn changed(&mut self, address: &str) {
        self.takes(tiles::parse(address, &self.tiles));
    }

    pub fn room(&mut self, w: u32, h: u32) {
        self.room = Viewport { w: Px(w), h: Px(h) };
    }

    /// The person did `by` with the divider between the tiles keyed `line`, and let it go.
    pub fn pull(&mut self, line: (u64, u64), by: Pull) {
        self.tiles = self.after(line, by);
    }

    /// What the page draws while the divider is held there: nothing is kept.
    #[must_use]
    pub fn pulling(&self, line: (u64, u64), by: Pull) -> Drawing<Leaf> {
        self.drawn(&self.after(line, by))
    }

    fn after(&self, line: (u64, u64), by: Pull) -> tiles::Desk<Pane> {
        pull(&self.tiles, self.room, &MEASURES, line, by)
    }

    /// The page at `address` opens from the tile keyed `from` (the focused one where none), in that tile's path.
    /// Answers the address of the desk that results, for the host to take as the address; none, and the desk is as it
    /// was, where `address` names no page.
    pub fn requested(&mut self, from: Option<u64>, address: &str) -> Option<String> {
        let page = Pane::parse(address)?;
        let desk = self.tiles.clone();
        let focused = match from.and_then(|key| desk.by_key(key)) {
            Some(id) => tiles::act(desk, Act::Focus(id)),
            None => desk,
        };
        self.takes(tiles::act(focused, Act::Link(page)));
        Some(tiles::print(&self.tiles))
    }

    fn takes(&mut self, tiles: tiles::Desk<Pane>) {
        if *tiles.panes().path().first().page() != Pane::Outline {
            self.about = Some(*tiles.focused().page());
        }
        self.tiles = tiles;
    }

    /// The page the outline is about, if a person has been in one.
    #[must_use]
    pub fn about(&self) -> Option<Pane> {
        self.about
    }

    /// What the page draws now.
    #[must_use]
    pub fn drawing(&self) -> Drawing<Leaf> {
        self.drawn(&self.tiles)
    }

    fn drawn(&self, tiles: &tiles::Desk<Pane>) -> Drawing<Leaf> {
        let way = Way {
            measures: MEASURES,
            print: &|desk| href(&tiles::print(desk)),
            apps: &pane::APPS,
            kept: 0,
        };
        draw(tiles, self.room, &way)
    }
}

/// The link to the desk at `address`, which this page keeps in its fragment: a reload of a static page opens it again.
fn href(address: &str) -> String {
    format!("#{}", url::component(address))
}

#[cfg(target_arch = "wasm32")]
mod pages {
    use components::stack::Stack;

    viewtree::export_element!(ReaderPage = crate::Reader);
    viewtree::export_element!(BarPage = crate::Bar);

    type Sheets = Stack<crate::Lifted, 1>;
    viewtree::export_circuit!(TilesSheets = Sheets);
}

#[cfg(target_arch = "wasm32")]
mod door {
    use tiles::Address;
    use tileshost::Pull;
    use wasm_bindgen::prelude::*;

    /// [`crate::Desk`] as the host's `Circuit` reads it.
    #[wasm_bindgen]
    pub struct Desk(crate::Desk);

    #[wasm_bindgen]
    impl Desk {
        #[wasm_bindgen(constructor)]
        #[must_use]
        #[allow(clippy::needless_pass_by_value)]
        pub fn new(kept: Option<String>) -> Desk {
            Desk(crate::Desk::new(kept.as_deref()))
        }

        /// The desk for the device to keep, as `new` takes it.
        ///
        /// # Errors
        /// Never: the desk is plain data.
        pub fn kept(&self) -> Result<String, JsError> {
            self.0.kept().map_err(|e| JsError::new(&e.to_string()))
        }

        pub fn changed(&mut self, address: &str) {
            self.0.changed(address);
        }

        pub fn room(&mut self, w: u32, h: u32) {
            self.0.room(w, h);
        }

        /// `by` is JSON of `tileshost.ts`'s `Pull`.
        ///
        /// # Errors
        /// Where `by` is no `Pull`.
        pub fn pull(&mut self, before: f64, after: f64, by: &str) -> Result<(), JsError> {
            self.0.pull(line(before, after), read(by)?);
            Ok(())
        }

        /// The drawing while the divider is held there, as `drawing` answers it.
        ///
        /// # Errors
        /// Where `by` is no `Pull`.
        pub fn pulling(&self, before: f64, after: f64, by: &str) -> Result<String, JsError> {
            written(&self.0.pulling(line(before, after), read(by)?))
        }

        /// `from` is a tile's key, or `undefined` for a request from outside every tile.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        pub fn requested(&mut self, from: Option<f64>, address: &str) -> Option<String> {
            self.0.requested(from.map(|k| k as u64), address)
        }

        /// The address of the page the outline is about, or `undefined` before there is one.
        pub fn about(&self) -> Option<String> {
            self.0.about().map(|page| page.print())
        }

        /// The drawing, as JSON of `tileshost.ts`'s `Drawing<Leaf>`.
        ///
        /// # Errors
        /// Never: the drawing is plain data.
        pub fn drawing(&self) -> Result<String, JsError> {
            written(&self.0.drawing())
        }
    }

    /// The keys of a line's tiles, which are whole numbers.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn line(before: f64, after: f64) -> (u64, u64) {
        (before as u64, after as u64)
    }

    fn read(by: &str) -> Result<Pull, JsError> {
        serde_json::from_str(by).map_err(|e| JsError::new(&e.to_string()))
    }

    fn written(drawing: &tileshost::Drawing<crate::Leaf>) -> Result<String, JsError> {
        serde_json::to_string(drawing).map_err(|e| JsError::new(&e.to_string()))
    }
}
