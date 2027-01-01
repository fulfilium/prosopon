//! An application of one page, for each name.

macro_rules! application {
    ($page:ident, $name:literal) => {
        #[derive(Clone, PartialEq, Eq)]
        pub struct $page;

        impl tiles::Page for $page {
            type Kind = ();
            fn kind(&self) {}
            fn shape(&self) -> tiles::Shape {
                tiles::Shape::Flows { least: tiles::Px(280) }
            }
            fn share(&self) -> tiles::Share {
                tiles::Share::ONE
            }
        }

        impl tiles::Home for $page {
            fn home(&self) -> Self {
                $page
            }
        }

        impl tiles::Address for $page {
            fn print(&self) -> String {
                String::new()
            }
            fn parse(s: &str) -> Option<Self> {
                s.is_empty().then_some($page)
            }
        }

        impl tiles::Application for $page {
            const NAME: &'static str = $name;
        }

        impl tileshost::Dressed for $page {
            type Leaf = ();
            fn leaf(&self) {}
        }
    };
}

application!(Todos, "todos");
application!(Mail, "mail");
application!(Post, "mail");
application!(Mailbox, "mailbox");
application!(Slash, "a/b");
application!(Empty, "");
