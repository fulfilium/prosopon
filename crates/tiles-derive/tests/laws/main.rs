//! Laws 12 to 14 of `docs/windows.md`: with `i` the case for an application, `i` keeps what the acts, the picture, the
//! lists and the links read of a page, and an address of the sum says whose page it is.

mod case;
#[allow(dead_code)]
#[path = "../../../tiles/tests/laws/page.rs"]
mod page;
mod sides;
#[allow(dead_code)]
#[path = "../../../tiles/tests/laws/walks.rs"]
mod walks;

use proptest::prelude::*;
use serde_json::json;
use tiles::{
    Act, Address, Asked, Desktop, Home, Measures, Page, Pull, Px, Size, act, parse, picture, print,
};
use tileshost::{Dressed, Press, Rules, Stage, Step};
use ts_rs::TS;

use case::{act_of, desktop_of, seen};
use page::{Pg, World};
use sides::{Clock, Screen, ScreenLeaf, Shelf, Side};
use walks::{desks_of, meant, presses, pull};

type Seat<P> = (Desktop<P>, Size, Measures);

fn law_12<A: Side>(
    (d, size, m): &Seat<A>,
    press: &walks::Press<A>,
    pull: Pull,
) -> Result<(), TestCaseError> {
    let of = desktop_of(d);
    if let Some(a) = meant(d, press, *size, m) {
        let after = act(of.clone(), act_of(a.clone(), &A::case));
        prop_assert_eq!(after, desktop_of(&act(d.clone(), a)));
    }
    prop_assert_eq!(
        seen(picture(&of, *size, m), pull, &|page| page),
        seen(picture(d, *size, m), pull, &A::case)
    );
    Ok(())
}

fn law_13<A: Side>(page: A) -> Result<(), TestCaseError> {
    prop_assert_eq!(page.case().home(), page.home().case());
    prop_assert_eq!(page.case().text(), page.text().case());
    Ok(())
}

fn pressed(stage: &Stage<Screen>, press: &Press) -> (Option<Step>, Stage<Screen>) {
    let mut stage = stage.clone();
    (stage.pressed(press), stage)
}

fn went(stage: &Stage<Screen>, from: Screen, to: Screen) -> (Option<Step>, Stage<Screen>) {
    let mut stage = stage.clone();
    let spot = stage.spot(&from);
    (stage.does(&Act::Go { from, to, spot }), stage)
}

/// `link`, pressed in `page`, leads where the application of `page` says, whatever else the desktop has.
fn a_link_is_its_own_sides<A: Side>(
    stage: &Stage<Screen>,
    page: A,
    link: String,
) -> Result<(), TestCaseError> {
    let leads = match page.follow(&link) {
        Some(to) => went(stage, page.case(), to.case()),
        None => (None, stage.clone()),
    };
    let from = page.case().print();
    prop_assert_eq!(pressed(stage, &Press::Link { from, link }), leads);
    Ok(())
}

/// What the applications of `Screen` write in a link.
fn links() -> impl Strategy<Value = String> {
    prop_oneof![
        Pg::pages().prop_map(|page| page.print()),
        Shelf::pages().prop_map(|page| page.print()),
        Just(Clock.print()),
        Just("up".to_owned()),
    ]
}

proptest! {
    #[test]
    fn an_act_and_the_picture_are_those_of_the_application_alone(
        notes in (desks_of::<Pg>(), presses()),
        shelf in (desks_of::<Shelf>(), presses()),
        clock in (desks_of::<Clock>(), presses()),
        pull in pull(),
    ) {
        law_12(&notes.0, &notes.1, pull)?;
        law_12(&shelf.0, &shelf.1, pull)?;
        law_12(&clock.0, &clock.1, pull)?;
    }

    #[test]
    fn home_never_leaves_its_side(notes in Pg::pages(), shelf in Shelf::pages()) {
        law_13(notes)?;
        law_13(shelf)?;
        law_13(Clock)?;
    }

    /// Also on a desktop with windows of every application.
    #[test]
    fn a_printed_page_of_any_side_reads_back(page in Screen::pages(), (d, _, _) in desks_of::<Screen>()) {
        let address = page.print();
        prop_assert_eq!(Screen::parse(&address), Some(page), "{}", address);
        prop_assert_eq!(parse(&print(&d), &d), Some(Asked::Desktop(d)));
    }

    /// An address of the desktop leads to the page of whichever application it names.
    #[test]
    fn a_link_is_read_by_the_application_of_its_page(
        (d, size, measures) in desks_of::<Screen>(),
        k in 0usize..40,
        link in links(),
        to in Screen::pages(),
    ) {
        let open: Vec<Screen> = d.windows().flat_map(|at| d.around(at)).collect();
        let from = open[k % open.len()];
        let stage = Stage::new(d, size, Rules { measures, tap: Px(44), keep: 8 });
        match from {
            Screen::Notes(page) => a_link_is_its_own_sides(&stage, page, link)?,
            Screen::Shelf(page) => a_link_is_its_own_sides(&stage, page, link)?,
            Screen::Clock(page) => a_link_is_its_own_sides(&stage, page, link)?,
        }
        let press = Press::Go { from: from.print(), to: to.print() };
        prop_assert_eq!(pressed(&stage, &press), went(&stage, from, to));
    }
}

/// The host's TypeScript finds the application's page loader by `type`.
#[test]
fn a_leaf_says_its_application() {
    let leaf = |page: Screen| serde_json::to_value(page.leaf()).expect("plain data");
    assert_eq!(leaf(Clock.into()), json!({ "type": "Clock", "leaf": null }));
    assert_eq!(
        leaf(Shelf::Book(3).into()),
        json!({ "type": "Shelf", "leaf": { "book": "Book(3)" } })
    );
    // Each leaf is written where it stands, so two that have one name do not meet.
    assert_eq!(
        ScreenLeaf::inline(),
        r#"{ "type": "Notes", leaf: { note: string, }, } | { "type": "Shelf", leaf: { book: string, }, } | { "type": "Clock", leaf: null, }"#
    );
}
