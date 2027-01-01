//! The desk, as the host's `Circuit` reads it. What is JSON is JSON of the types of `tileshost.ts`.

use serde::Serialize;
use serde::de::DeserializeOwned;
use tiles::{Px, Size};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct Desk(crate::Desk);

#[wasm_bindgen]
impl Desk {
    #[wasm_bindgen(constructor)]
    #[must_use]
    #[allow(clippy::needless_pass_by_value)]
    pub fn new(kept: Option<String>) -> Desk {
        Desk(crate::desk(kept.as_deref()))
    }

    /// What the device keeps, as `new` takes it.
    ///
    /// # Errors
    /// Never: it is plain data.
    pub fn kept(&self) -> Result<String, JsError> {
        self.0.kept().map_err(failed)
    }

    #[allow(clippy::needless_pass_by_value)]
    pub fn arrives(&mut self, address: &str, before: Option<String>) -> String {
        self.0.stage.arrives(address, before.as_deref())
    }

    pub fn room(&mut self, w: u32, h: u32) {
        self.0.stage.room(Size { w: Px(w), h: Px(h) });
    }

    /// A `Press` in, a `Step | null` out.
    ///
    /// # Errors
    /// Where `press` is no `Press`.
    pub fn pressed(&mut self, press: &str) -> Result<String, JsError> {
        written(&self.0.stage.pressed(&read(press)?))
    }

    /// A `Followed` out: the link `written` of the page `from`.
    ///
    /// # Errors
    /// Never: it is plain data.
    pub fn followed(&self, from: &str, link: &str) -> Result<String, JsError> {
        written(&self.0.stage.followed(from, link))
    }

    /// A `Touch` in, an `Answer` out.
    ///
    /// # Errors
    /// Where `touch` is no `Touch`.
    pub fn touched(&mut self, touch: &str) -> Result<String, JsError> {
        written(&self.0.stage.touched(&read(touch)?))
    }

    /// The `Drawing<Leaf>`.
    ///
    /// # Errors
    /// Never: the drawing is plain data.
    pub fn drawing(&self) -> Result<String, JsError> {
        written(&self.0.stage.drawing())
    }

    /// What the page at `address` is called over its window.
    #[must_use]
    pub fn name(&self, address: &str) -> String {
        self.0.name(address)
    }

    /// What the pages of the five applications are told.
    ///
    /// # Errors
    /// Never: it is plain data.
    pub fn around(&self) -> Result<String, JsError> {
        written(&self.0.around())
    }

    /// What the page of the todos at `address` is told.
    ///
    /// # Errors
    /// Never: it is plain data.
    pub fn around_todo(&self, address: &str) -> Result<String, JsError> {
        written(&self.0.around_todo(address))
    }

    /// What the bar is told.
    ///
    /// # Errors
    /// Never: it is plain data.
    pub fn beside(&self) -> Result<String, JsError> {
        written(&self.0.beside())
    }

    /// A talk page's `Asked` in, the addresses of the pages it changed out.
    ///
    /// # Errors
    /// Where `body` is no `Asked`.
    pub fn asked(&mut self, body: &str) -> Result<String, JsError> {
        written(&self.0.asked(&read(body)?))
    }

    pub fn done(&mut self, todo: u8) {
        self.0.done(todo);
    }

    /// A `Step | null` out.
    ///
    /// # Errors
    /// Never: it is plain data.
    pub fn ask(&mut self) -> Result<String, JsError> {
        written(&self.0.ask())
    }

    /// A `Step | null` out.
    ///
    /// # Errors
    /// Never: it is plain data.
    pub fn take_out(&mut self) -> Result<String, JsError> {
        written(&self.0.take_out())
    }
}

#[allow(clippy::needless_pass_by_value)]
fn failed(e: serde_json::Error) -> JsError {
    JsError::new(&e.to_string())
}

fn read<T: DeserializeOwned>(json: &str) -> Result<T, JsError> {
    serde_json::from_str(json).map_err(failed)
}

fn written(value: &impl Serialize) -> Result<String, JsError> {
    serde_json::to_string(value).map_err(failed)
}
