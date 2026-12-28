use components::layers::LayerId;
use components::stack::Named;
use serde::{Deserialize, Serialize};

/// The sheets that the box lifts over a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lifted {
    Form,
    More,
    Confirm,
    Forgetting,
    Panel,
}

impl Named for Lifted {
    const ALL: &'static [Lifted] = &[
        Lifted::Form,
        Lifted::More,
        Lifted::Confirm,
        Lifted::Forgetting,
        Lifted::Panel,
    ];

    fn id(self) -> LayerId {
        LayerId(match self {
            Lifted::Form => "form",
            Lifted::More => "more",
            Lifted::Confirm => "confirm",
            Lifted::Forgetting => "forgetting",
            Lifted::Panel => "panel",
        })
    }
}

/// One sheet is up at a time. "Delete" on the menu and a row of the panel put another in its place, and the stack hears
/// of the one that came before it hears of the one that went.
#[cfg(target_arch = "wasm32")]
type Sheets = components::stack::Stack<Lifted, 2>;

#[cfg(target_arch = "wasm32")]
viewtree::export_machine!(RecipesSheets = Sheets);
