//! The pages of the five applications that stand beside the todos: what each declares, prints and is called. What they say
//! is in `story`, and what they draw in `views`.

use prodrome_json::FromJson;
use serde::{Deserialize, Serialize};
use tiles::{Address, Application, Home, Page, Px, Shape, Share};
use tileshost::Dressed;
use ts_rs::TS;

/// What a page hands its host beside its address: nothing, since what it is called the desk knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
pub struct Leaf {}

/// The part of an address after its first `/`, as a small number that prints the same way.
fn number(s: &str) -> Option<u8> {
    s.parse().ok().filter(|n: &u8| n.to_string() == s)
}

/// Implements what a page type declares to the desktop, from `home`, `print`, `parse` and which of its pages are lists.
macro_rules! application {
    ($page:ident, $name:literal, $kind:ident { $($case:pat => $of:ident),+ }) => {
        impl Page for $page {
            type Kind = $kind;
            fn kind(&self) -> $kind {
                match self { $($case => $kind::$of),+ }
            }
            fn shape(&self) -> Shape {
                Shape::Flows { least: Px(if self.is_list() { 280 } else { 360 }) }
            }
            fn share(&self) -> Share {
                if self.is_list() { Share::ONE } else { Share::TWO }
            }
        }
        impl TryFrom<String> for $page {
            type Error = String;
            fn try_from(address: String) -> Result<$page, String> {
                <$page as Address>::parse(&address).ok_or(address)
            }
        }
        impl From<$page> for String {
            fn from(page: $page) -> String {
                page.print()
            }
        }
        impl Application for $page {
            const NAME: &'static str = $name;
        }
        impl Dressed for $page {
            type Leaf = Leaf;
            fn leaf(&self) -> Leaf {
                Leaf {}
            }
        }
    };
}

pub mod inbox {
    use super::{
        Address, Application, Deserialize, Dressed, FromJson, Home, Leaf, Page, Px, Serialize,
        Shape, Share, number,
    };

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, FromJson)]
    #[serde(try_from = "String", into = "String")]
    pub enum Inbox {
        List,
        Card(u8),
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub enum Kind {
        List,
        Card,
    }

    impl Inbox {
        fn is_list(self) -> bool {
            matches!(self, Inbox::List)
        }
    }

    application!(Inbox, "inbox", Kind { Inbox::List => List, Inbox::Card(_) => Card });

    impl Home for Inbox {
        fn home(&self) -> Self {
            Inbox::List
        }
    }

    impl Address for Inbox {
        fn print(&self) -> String {
            match self {
                Inbox::List => "/".into(),
                Inbox::Card(n) => format!("/{n}"),
            }
        }

        fn parse(s: &str) -> Option<Self> {
            match s.strip_prefix('/')? {
                "" => Some(Inbox::List),
                n => number(n).map(Inbox::Card),
            }
        }
    }
}

pub mod mail {
    use super::{
        Address, Application, Deserialize, Dressed, FromJson, Home, Leaf, Page, Px, Serialize,
        Shape, Share, number,
    };

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, FromJson)]
    #[serde(try_from = "String", into = "String")]
    pub enum Mail {
        List,
        Letter(u8),
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub enum Kind {
        List,
        Letter,
    }

    impl Mail {
        fn is_list(self) -> bool {
            matches!(self, Mail::List)
        }
    }

    application!(Mail, "mail", Kind { Mail::List => List, Mail::Letter(_) => Letter });

    impl Home for Mail {
        fn home(&self) -> Self {
            Mail::List
        }
    }

    impl Address for Mail {
        fn print(&self) -> String {
            match self {
                Mail::List => "/".into(),
                Mail::Letter(n) => format!("/{n}"),
            }
        }

        fn parse(s: &str) -> Option<Self> {
            match s.strip_prefix('/')? {
                "" => Some(Mail::List),
                n => number(n).map(Mail::Letter),
            }
        }
    }
}

pub mod calendar {
    use super::{
        Address, Application, Deserialize, Dressed, FromJson, Home, Leaf, Page, Px, Serialize,
        Shape, Share, number,
    };

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, FromJson)]
    #[serde(try_from = "String", into = "String")]
    pub enum Calendar {
        Days,
        Day(u8),
        /// A day's event, by its place in the day.
        Event(u8, u8),
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub enum Kind {
        Days,
        Day,
        Event,
    }

    impl Calendar {
        fn is_list(self) -> bool {
            matches!(self, Calendar::Days)
        }
    }

    application!(Calendar, "calendar", Kind {
        Calendar::Days => Days, Calendar::Day(_) => Day, Calendar::Event(..) => Event });

    impl Home for Calendar {
        fn home(&self) -> Self {
            match *self {
                Calendar::Days | Calendar::Day(_) => Calendar::Days,
                Calendar::Event(day, _) => Calendar::Day(day),
            }
        }
    }

    impl Address for Calendar {
        fn print(&self) -> String {
            match self {
                Calendar::Days => "/".into(),
                Calendar::Day(d) => format!("/{d}"),
                Calendar::Event(d, e) => format!("/{d}-{e}"),
            }
        }

        fn parse(s: &str) -> Option<Self> {
            let s = s.strip_prefix('/')?;
            match s.split_once('-') {
                Some((d, e)) => Some(Calendar::Event(number(d)?, number(e)?)),
                None if s.is_empty() => Some(Calendar::Days),
                None => number(s).map(Calendar::Day),
            }
        }
    }
}

pub mod secretary {
    use super::{
        Address, Application, Deserialize, Dressed, FromJson, Home, Leaf, Page, Px, Serialize,
        Shape, Share, number,
    };
    use crate::story::About;

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, FromJson)]
    #[serde(try_from = "String", into = "String")]
    pub enum Secretary {
        List,
        /// This morning's brief, and one of its parts.
        Brief,
        Part(u8),
        Talk(About),
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub enum Kind {
        List,
        Brief,
        Part,
        Talk,
    }

    impl Secretary {
        fn is_list(self) -> bool {
            matches!(self, Secretary::List | Secretary::Brief)
        }
    }

    application!(Secretary, "secretary", Kind {
        Secretary::List => List, Secretary::Brief => Brief, Secretary::Part(_) => Part, Secretary::Talk(_) => Talk });

    impl Home for Secretary {
        fn home(&self) -> Self {
            match self {
                Secretary::List | Secretary::Brief | Secretary::Talk(_) => Secretary::List,
                Secretary::Part(_) => Secretary::Brief,
            }
        }
    }

    impl Address for Secretary {
        fn print(&self) -> String {
            match self {
                Secretary::List => "/".into(),
                Secretary::Brief => "/brief".into(),
                Secretary::Part(n) => format!("/brief/{n}"),
                Secretary::Talk(about) => format!("/talk/{about}"),
            }
        }

        fn parse(s: &str) -> Option<Self> {
            match s.strip_prefix('/')? {
                "" => Some(Secretary::List),
                "brief" => Some(Secretary::Brief),
                rest => match rest.split_once('/')? {
                    ("brief", n) => number(n).map(Secretary::Part),
                    ("talk", about) => about.parse().ok().map(Secretary::Talk),
                    (_, _) => None,
                },
            }
        }
    }
}

pub mod settings {
    use super::{
        Address, Application, Deserialize, Dressed, FromJson, Home, Leaf, Page, Px, Serialize,
        Shape, Share, number,
    };

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, FromJson)]
    #[serde(try_from = "String", into = "String")]
    pub enum Settings {
        List,
        One(u8),
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub enum Kind {
        List,
        One,
    }

    impl Settings {
        fn is_list(self) -> bool {
            matches!(self, Settings::List)
        }
    }

    application!(Settings, "settings", Kind { Settings::List => List, Settings::One(_) => One });

    impl Home for Settings {
        fn home(&self) -> Self {
            Settings::List
        }
    }

    impl Address for Settings {
        fn print(&self) -> String {
            match self {
                Settings::List => "/".into(),
                Settings::One(n) => format!("/{n}"),
            }
        }

        fn parse(s: &str) -> Option<Self> {
            match s.strip_prefix('/')? {
                "" => Some(Settings::List),
                n => number(n).map(Settings::One),
            }
        }
    }
}
