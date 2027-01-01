//! The trial of `docs/windows.md` as a desktop of six applications: the todos of `prosopon-todos`, which depends on none of
//! the others, and an inbox, mail, a calendar, a secretary and settings. [`desk`] is what the browser host of
//! `web/src/prosopon/tiles.ts` steps, each page is a program, and so is the window's bar ([`Bar`]).
#![forbid(unsafe_code)]

mod apps;
mod bar;
mod desk;
mod drafts;
mod screen;
mod story;
mod views;

pub use apps::{calendar, inbox, mail, secretary, settings};
pub use bar::Bar;
pub use desk::{Desk, desk};
pub use screen::Screen;
pub use views::Reader;

#[cfg(target_arch = "wasm32")]
mod pages {
    use crate::{apps, views::Reader};

    viewtree::export_element!(TodosPage = prosopon_todos::Todos);
    viewtree::export_element!(InboxPage = Reader<apps::inbox::Inbox>);
    viewtree::export_element!(MailPage = Reader<apps::mail::Mail>);
    viewtree::export_element!(CalendarPage = Reader<apps::calendar::Calendar>);
    viewtree::export_element!(SecretaryPage = Reader<apps::secretary::Secretary>);
    viewtree::export_element!(SettingsPage = Reader<apps::settings::Settings>);
    viewtree::export_element!(BarPage = crate::Bar);
}

#[cfg(target_arch = "wasm32")]
mod door;
