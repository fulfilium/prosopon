// A page holds a sheet's open-or-closed state as a way into the state that cannot build the state back from a focus.
use components::laws::preview_of_review;
use viewtree::optic::Optic;

enum Open {
    Shut,
    Adding(String),
}

struct Adding;

impl Optic<Open> for Adding {
    type Key = ();
    type Focus = String;
    fn keys(&self, _: &Open) -> Vec<()> {
        vec![()]
    }
    fn at<'a>(&self, a: &'a Open, (): &()) -> Option<&'a String> {
        match a {
            Open::Adding(draft) => Some(draft),
            Open::Shut => None,
        }
    }
}

fn main() {
    preview_of_review::<Open, _>(&Adding, &String::new());
}
