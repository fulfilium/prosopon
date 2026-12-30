//! A notes reader in tiles: the list of notes, the note opened from it, and an outline that stays beside whatever note
//! is open. The pages are the three of `tiles/examples/notes.rs`, now with addresses; [`Desk`] is the program the
//! browser host of `web/src/prosopon/tiles.ts` steps, and what the page draws it reads from [`Desk::drawing`].
#![forbid(unsafe_code)]

mod pane;

use tiles::{Act, Measures, Policy, Px, RootRow, Tabs, Tiles, Tree, Viewport};
use tileshost::{Drawing, Pull, Way, draw, pull};

pub use pane::{Kind, Pane};

/// The lengths of the demo's desk, in pixels at the 16px root.
const MEASURES: Measures = Measures {
    divider: Px(16),
    row: Px(48),
    crumb: Px(0),
    tall: Px(320),
    root_row: RootRow::Top,
};

/// The tiles, and the room they stand in.
pub struct Desk {
    tiles: Tiles<Pane>,
    room: Viewport,
}

impl Default for Desk {
    fn default() -> Desk {
        let home = Tabs::of(Tree::Leaf(Pane::Notes));
        Desk {
            tiles: Tiles::new(home, Policy::default()).expect("one list is a well-formed home"),
            room: Viewport { w: Px(0), h: Px(0) },
        }
    }
}

impl Desk {
    /// The address moved: the tiles are what it prints, with the lines they have (`tiles::parse`). After an act of the
    /// desk's own, which gave the address, that is no change.
    pub fn changed(&mut self, address: &str) {
        self.tiles = tiles::parse(address, &self.tiles);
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
    pub fn pulling(&self, line: (u64, u64), by: Pull) -> Drawing<String> {
        self.drawn(&self.after(line, by))
    }

    fn after(&self, line: (u64, u64), by: Pull) -> Tiles<Pane> {
        pull(&self.tiles, self.room, &MEASURES, line, by)
    }

    /// The page at `address` opens from the tile keyed `from` (the focused one where none). Answers the address of the
    /// tiles that results, for the host to take as the address.
    pub fn requested(&mut self, from: Option<u64>, address: &str) -> String {
        let focused = from.and_then(|key| self.tiles.by_key(key)).map_or_else(
            || self.tiles.clone(),
            |id| tiles::act(self.tiles.clone(), Act::Focus(id)),
        );
        self.tiles = match tiles::Address::parse(address) {
            Some(page @ Pane::Outline) => tiles::act(focused, Act::Hold(page)),
            Some(page) => tiles::follow(focused, page),
            None => focused,
        };
        tiles::print(&self.tiles)
    }

    /// What the page draws now.
    #[must_use]
    pub fn drawing(&self) -> Drawing<String> {
        self.drawn(&self.tiles)
    }

    fn drawn(&self, tiles: &Tiles<Pane>) -> Drawing<String> {
        let way = Way {
            measures: MEASURES,
            print: &|t: &Tiles<Pane>| tiles::print(t),
            behind: None,
            kept: 0,
        };
        draw(tiles, self.room, &way).drawing
    }
}

#[cfg(target_arch = "wasm32")]
mod door {
    use tileshost::Pull;
    use wasm_bindgen::prelude::*;

    /// [`crate::Desk`] as the host's `Circuit` reads it.
    #[wasm_bindgen]
    pub struct Desk(crate::Desk);

    #[wasm_bindgen]
    impl Desk {
        #[wasm_bindgen(constructor)]
        #[must_use]
        pub fn new() -> Desk {
            Desk(crate::Desk::default())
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
        pub fn requested(&mut self, from: Option<f64>, address: &str) -> String {
            self.0.requested(from.map(|k| k as u64), address)
        }

        /// The drawing, as JSON of `tileshost.ts`'s `Drawing<string>`.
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

    fn written(drawing: &tileshost::Drawing<String>) -> Result<String, JsError> {
        serde_json::to_string(drawing).map_err(|e| JsError::new(&e.to_string()))
    }

    impl Default for Desk {
        fn default() -> Desk {
            Desk::new()
        }
    }
}
