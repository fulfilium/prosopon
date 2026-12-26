//! A state a host holds in the module and steps with its events, as one class per machine
//! (`export_machine!`, `export_driven!`): JSON in, JSON out.

#[doc(hidden)]
pub use clocked;
use serde::Serialize;
use serde::de::DeserializeOwned;
use ts_rs::{TS, TypeVisitor};

/// A state stepped by the host's events, which the host may also question.
pub trait Machine: Default + Serialize + Sized {
    type Event: DeserializeOwned;
    type Question: DeserializeOwned;
    type Answer: Serialize;

    /// `None` when the event changes nothing, so the host keeps what it holds and wakes nobody.
    fn step(&self, event: Self::Event) -> Option<Self>;

    fn ask(&self, question: &Self::Question) -> Self::Answer;
}

/// The machine's types, for the host's generated declarations.
pub fn declare<M>(visit: &mut impl TypeVisitor)
where
    M: Machine + TS + 'static,
    M::Event: TS + 'static,
    M::Question: TS + 'static,
    M::Answer: TS + 'static,
{
    visit.visit::<M>();
    visit.visit::<M::Event>();
    visit.visit::<M::Question>();
    visit.visit::<M::Answer>();
}

/// A wasm-bindgen class `$class` over a [`Machine`]: `new()`, `step(event)`, which answers the
/// JSON of the new state or `undefined` when nothing moved, and `ask(question)`. Needs
/// `wasm-bindgen` and `serde_json`.
#[macro_export]
macro_rules! export_machine {
    ($class:ident = $machine:ty) => {
        #[wasm_bindgen::prelude::wasm_bindgen]
        #[derive(Default)]
        pub struct $class($machine);

        #[wasm_bindgen::prelude::wasm_bindgen]
        impl $class {
            #[wasm_bindgen::prelude::wasm_bindgen(constructor)]
            #[must_use]
            pub fn new() -> $class {
                $class::default()
            }

            pub fn step(&mut self, event: &str) -> Result<Option<String>, wasm_bindgen::JsError> {
                let failed =
                    |e: serde_json::Error| wasm_bindgen::JsError::new(&format!("step: {e}"));
                let event = serde_json::from_str(event).map_err(failed)?;
                match $crate::machine::Machine::step(&self.0, event) {
                    None => Ok(None),
                    Some(next) => {
                        let printed = serde_json::to_string(&next).map_err(failed)?;
                        self.0 = next;
                        Ok(Some(printed))
                    }
                }
            }

            pub fn ask(&self, question: &str) -> Result<String, wasm_bindgen::JsError> {
                serde_json::from_str(question)
                    .and_then(|q| {
                        serde_json::to_string(&$crate::machine::Machine::ask(&self.0, &q))
                    })
                    .map_err(|e| wasm_bindgen::JsError::new(&format!("ask: {e}")))
            }
        }
    };
}

/// A wasm-bindgen class `$class` over a [`clocked::Machine`] on the event clock with a reading, and the runner that makes
/// its ticks: `new()`, `reading()` and `step(event)`, each printing JSON. Needs `wasm-bindgen` and
/// `serde_json`.
#[macro_export]
macro_rules! export_driven {
    ($class:ident = $machine:ty) => {
        #[wasm_bindgen::prelude::wasm_bindgen]
        pub struct $class {
            machine: $machine,
            events: $crate::machine::clocked::Runner<$crate::machine::clocked::Events>,
        }

        #[wasm_bindgen::prelude::wasm_bindgen]
        impl $class {
            #[wasm_bindgen::prelude::wasm_bindgen(constructor)]
            #[must_use]
            pub fn new() -> $class {
                $class {
                    machine: Default::default(),
                    events: $crate::machine::clocked::Runner::new($crate::machine::clocked::Events),
                }
            }

            pub fn reading(&self) -> Result<String, wasm_bindgen::JsError> {
                serde_json::to_string(&$crate::machine::clocked::Readout::reading(&self.machine))
                    .map_err(|e| wasm_bindgen::JsError::new(&format!("reading: {e}")))
            }

            pub fn step(&mut self, event: &str) -> Result<String, wasm_bindgen::JsError> {
                serde_json::from_str(event)
                    .and_then(|e| serde_json::to_string(&self.events.step(&mut self.machine, e)))
                    .map_err(|e| wasm_bindgen::JsError::new(&format!("step: {e}")))
            }
        }
    };
}
