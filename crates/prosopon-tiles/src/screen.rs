//! The page of the desktop: one application in each case.

use serde::{Deserialize, Serialize};
use tileshost::Applications;

use crate::apps::{
    calendar::Calendar, inbox::Inbox, mail::Mail, secretary::Secretary, settings::Settings,
};

/// The applications, in the order of the bar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Applications)]
#[applications(derive(Serialize, Deserialize))]
pub enum Screen {
    Todos(prosopon_todos::Page),
    Inbox(Inbox),
    Mail(Mail),
    Calendar(Calendar),
    Secretary(Secretary),
    Settings(Settings),
}
