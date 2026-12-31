use components::Keyboard;
use components::layers::LayerId;
use components::stack::Named;
use serde::{Deserialize, Serialize};

/// The one sheet over the deck.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lifted {
    Keys,
}

impl Named for Lifted {
    const ALL: &'static [Lifted] = &[Lifted::Keys];

    fn id(self) -> LayerId {
        match self {
            Lifted::Keys => Keyboard::LAYER,
        }
    }
}

type Sheets = components::stack::Stack<Lifted, 1>;

viewtree::export_circuit!(SlidesSheets = Sheets);
