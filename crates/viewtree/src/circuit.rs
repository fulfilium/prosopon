//! A state a host holds in the module and steps with its events, as one class per circuit
//! (`export_circuit!`): JSON in, JSON out.

#[doc(hidden)]
pub use clocked;

/// A wasm-bindgen class `$class` over a [`clocked::Circuit`] on the event clock with a reading, and the runner that makes
/// its ticks: `new()`, `reading()` and `step(event)`, each printing JSON. A reading that is a function has its method
/// named after the circuit, with the argument it takes: `shown(at: u64)` gives the class `shown(at)`, JSON in and
/// JSON out. Needs `wasm-bindgen` and `serde_json`.
#[macro_export]
macro_rules! export_circuit {
    ($class:ident = $circuit:ty $(, $read:ident($at:ident: $of:ty))*) => {
        #[wasm_bindgen::prelude::wasm_bindgen]
        pub struct $class {
            circuit: $circuit,
            events: $crate::circuit::clocked::Runner<$crate::circuit::clocked::Events>,
        }

        #[wasm_bindgen::prelude::wasm_bindgen]
        impl $class {
            #[wasm_bindgen::prelude::wasm_bindgen(constructor)]
            #[must_use]
            pub fn new() -> $class {
                $class {
                    circuit: Default::default(),
                    events: $crate::circuit::clocked::Runner::new($crate::circuit::clocked::Events),
                }
            }

            pub fn reading(&self) -> Result<String, wasm_bindgen::JsError> {
                serde_json::to_string(&$crate::circuit::clocked::Readout::reading(&self.circuit))
                    .map_err(|e| wasm_bindgen::JsError::new(&format!("reading: {e}")))
            }

            pub fn step(&mut self, event: &str) -> Result<String, wasm_bindgen::JsError> {
                serde_json::from_str(event)
                    .and_then(|e| serde_json::to_string(&self.events.step(&mut self.circuit, e)))
                    .map_err(|e| wasm_bindgen::JsError::new(&format!("step: {e}")))
            }

            $(pub fn $read(&self, $at: &str) -> Result<String, wasm_bindgen::JsError> {
                serde_json::from_str::<$of>($at)
                    .and_then(|$at| serde_json::to_string(&$crate::circuit::clocked::Readout::reading(&self.circuit).$read($at)))
                    .map_err(|e| wasm_bindgen::JsError::new(&format!("{}: {e}", stringify!($read))))
            })*
        }
    };
}
