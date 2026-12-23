//! A notes reader in tiles: the list of notes, the note opened from it, and an outline that stays beside whatever note
//! is open. The pages are the three of `tiles/examples/notes.rs`, now with addresses; [`Desk`] is the program the
//! browser host of `web/src/prosopon/tiles.ts` steps, and what the page draws it reads from [`Desk::drawing`].
#![forbid(unsafe_code)]

mod pane;

use tiles::{
    Act, Axis, Fit, Measures, Node, Part, Policy, Px, RootRow, Share, Tiles, Tree, Viewport,
};
use tileshost::{Drawing, Shares, Way, draw};

pub use pane::{Kind, Pane};

/// The lengths of the demo's desk, in pixels at the 16px root.
const MEASURES: Measures = Measures {
    divider: Px(16),
    row: Px(48),
    crumb: Px(0),
    tall: Px(320),
    root_row: RootRow::Top,
};

/// The tiles, the shares a person set at dividers, and the room they stand in.
pub struct Desk {
    tiles: Tiles<Pane>,
    shares: Shares<Kind>,
    room: Viewport,
}

impl Default for Desk {
    fn default() -> Desk {
        let home = Node::of(
            Axis::Across,
            Fit::Never,
            Part::new(Share::ONE, Tree::Leaf(Pane::Notes)),
        );
        Desk {
            tiles: Tiles::new(home, Policy::default()).expect("one list is a well-formed home"),
            shares: Shares::default(),
            room: Viewport { w: Px(0), h: Px(0) },
        }
    }
}

impl Desk {
    /// The address moved: the tiles are what it prints, as `tiles::parse` reads it.
    pub fn changed(&mut self, address: &str) {
        self.tiles = tiles::parse(address, &self.tiles);
    }

    pub fn room(&mut self, w: u32, h: u32) {
        self.room = Viewport { w: Px(w), h: Px(h) };
    }

    /// The divider between the tiles keyed `before` and `after` takes these weights.
    pub fn resize(&mut self, before: u64, after: u64, weights: [u32; 2]) {
        self.shares.set(&self.tiles, before, after, weights);
    }

    /// The page at `address` opened from the tile keyed `from` (the focused one where none): the address of the
    /// tiles that results, for the host to take as the address.
    #[must_use]
    pub fn requested(&self, from: Option<u64>, address: &str) -> String {
        let focused = from.and_then(|key| self.tiles.by_key(key)).map_or_else(
            || self.tiles.clone(),
            |id| tiles::act(self.tiles.clone(), Act::Focus(id)),
        );
        let opened = match tiles::Address::parse(address) {
            Some(page @ Pane::Outline) => tiles::act(focused, Act::Hold(page)),
            Some(page) => tiles::follow(focused, page),
            None => focused,
        };
        tiles::print(&opened)
    }

    /// What the page draws now.
    #[must_use]
    pub fn drawing(&self) -> Drawing<String> {
        let way = Way {
            measures: MEASURES,
            print: &|t: &Tiles<Pane>| tiles::print(t),
            behind: None,
            kept: 0,
        };
        draw(&self.tiles, &self.shares, self.room, &way).drawing
    }
}

#[cfg(target_arch = "wasm32")]
mod door {
    use wasm_bindgen::prelude::*;

    /// [`crate::Desk`] as the host's `Machine` reads it.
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

        /// The weights are the two shares of the divider's stop.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        pub fn resize(&mut self, before: f64, after: f64, first: u32, second: u32) {
            self.0.resize(before as u64, after as u64, [first, second]);
        }

        /// `from` is a tile's key, or `undefined` for a request from outside every tile.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        #[must_use]
        pub fn requested(&self, from: Option<f64>, address: &str) -> String {
            self.0.requested(from.map(|k| k as u64), address)
        }

        /// The drawing, as JSON of `tileshost.ts`'s `Drawing<string>`.
        ///
        /// # Errors
        /// Never: the drawing is plain data.
        pub fn drawing(&self) -> Result<String, JsError> {
            serde_json::to_string(&self.0.drawing()).map_err(|e| JsError::new(&e.to_string()))
        }
    }

    impl Default for Desk {
        fn default() -> Desk {
            Desk::new()
        }
    }
}
