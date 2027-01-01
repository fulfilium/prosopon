//! The desks, as the host's `Circuit` reads them: that of the six applications, and that of the todos alone. What is JSON
//! is JSON of the types of `tileshost.ts`.

use serde::Serialize;
use serde::de::DeserializeOwned;
use tiles::{Px, Size};
use tileshost::HomeStands;
use wasm_bindgen::prelude::*;

/// What the host asks of any desk: it is kept, it is drawn and it answers a press, a touch and an address.
macro_rules! door {
    ($door:ident, $desk:ty, $restored:expr, $home:expr) => {
        #[wasm_bindgen]
        pub struct $door($desk);

        #[wasm_bindgen]
        impl $door {
            #[wasm_bindgen(constructor)]
            #[must_use]
            #[allow(clippy::needless_pass_by_value)]
            pub fn new(kept: Option<String>) -> $door {
                let restored: fn(Option<&str>) -> $desk = $restored;
                $door(restored(kept.as_deref()))
            }

            /// What the device keeps, as `new` takes it.
            ///
            /// # Errors
            /// Never: it is plain data.
            pub fn kept(&self) -> Result<String, JsError> {
                self.0.kept().map_err(failed)
            }

            /// A `Front` in, and the address the entry takes out.
            ///
            /// # Errors
            /// Where `front` is no `Front`.
            #[allow(clippy::needless_pass_by_value)]
            pub fn arrives(
                &mut self,
                address: &str,
                before: Option<String>,
                front: &str,
            ) -> Result<String, JsError> {
                let front = read(front)?;
                Ok(self.0.stage.arrives(address, before.as_deref(), front))
            }

            /// `stands` is a `HomeStands`, as the style sheet places Home.
            ///
            /// # Errors
            /// Where `stands` is no `HomeStands`.
            pub fn room(&mut self, w: u32, h: u32, stands: &str) -> Result<(), JsError> {
                let home: fn(HomeStands) -> HomeStands = $home;
                self.0
                    .stage
                    .room(Size { w: Px(w), h: Px(h) }, home(read(stands)?));
                Ok(())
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

            /// What the page of the todos at `address` is told.
            ///
            /// # Errors
            /// Never: it is plain data.
            pub fn around_todo(&self, address: &str) -> Result<String, JsError> {
                written(&self.0.around_todo(address))
            }
        }
    };
}

door!(Desk, crate::Desk, crate::desk, |stands| stands);
door!(
    TodosDesk,
    prosopon_todos::Desk,
    prosopon_todos::Desk::restored,
    // One application alone has no Home, wherever the style sheet would place one.
    |_| HomeStands::Nowhere
);

#[wasm_bindgen]
impl Desk {
    /// What the pages of the five applications are told.
    ///
    /// # Errors
    /// Never: it is plain data.
    pub fn around(&self) -> Result<String, JsError> {
        written(&self.0.around())
    }

    /// What the bar is told.
    ///
    /// # Errors
    /// Never: it is plain data.
    pub fn beside(&self) -> Result<String, JsError> {
        written(&self.0.beside())
    }

    /// A talk page's `Asked` in.
    ///
    /// # Errors
    /// Where `body` is no `Asked`.
    pub fn asked(&mut self, body: &str) -> Result<(), JsError> {
        self.0.asked(&read(body)?);
        Ok(())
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
}

#[wasm_bindgen]
impl TodosDesk {
    /// What the bar of one application alone is told.
    ///
    /// # Errors
    /// Never: it is plain data.
    pub fn beside(&self) -> Result<String, JsError> {
        written(&crate::desk::Beside {
            line: self.0.standing(),
            acts: Vec::new(),
            homes: crate::desk::Homes::Alone,
        })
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
