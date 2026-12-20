use std::collections::BTreeMap;

use prodrome_json::FromJson;
use ts_rs::TS;

/// The state a held reading was read at: the heads of each chain it read, and the objects the
/// box still has open.
#[derive(Debug, Clone, PartialEq, Eq, FromJson, TS)]
pub struct At {
    pub read: BTreeMap<String, Vec<String>>,
    pub waiting: Vec<String>,
}
