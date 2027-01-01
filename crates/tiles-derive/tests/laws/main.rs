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
    Act, Asked, Desktop, Home, Measures, Page, Pull, Px, Size, act, named, parse, picture, print,
};
use tileshost::{Dressed, Press, Rules, Stage};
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

/// A link that the page in focus writes as its application does leads to that application's page, and an address of the
/// desktop to the page of whichever application it names.
fn a_link_is_read_by_its_own_side<A: Side>(
    (d, size, measures): &Seat<A>,
    to: A,
    other: Screen,
) -> Result<(), TestCaseError> {
    let rules = Rules {
        measures: *measures,
        tap: Px(44),
        keep: 8,
    };
    let stage = Stage::new(desktop_of(d), *size, rules);
    let from = d.focused().case();
    let goes = |to: Screen| {
        let mut stage = stage.clone();
        let step = stage.does(&Act::Go {
            from,
            to,
            spot: stage.spot(&from),
        });
        (step, stage)
    };
    let does = |press: &Press| {
        let mut stage = stage.clone();
        (stage.pressed(press), stage)
    };
    let (address, link) = (tiles::Address::print(&from), to.print());
    prop_assert_eq!(
        does(&Press::Link {
            from: address.clone(),
            link
        }),
        goes(to.case())
    );
    prop_assert_eq!(
        does(&Press::Go {
            from: address.clone(),
            to: named(&to)
        }),
        goes(to.case())
    );
    let to = tiles::Address::print(&other);
    prop_assert_eq!(does(&Press::Go { from: address, to }), goes(other));
    Ok(())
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
        let address = tiles::Address::print(&page);
        prop_assert_eq!(<Screen as tiles::Address>::parse(&address), Some(page), "{}", address);
        prop_assert_eq!(parse(&print(&d), &d), Some(Asked::Desktop(d)));
    }

    #[test]
    fn a_link_is_read_by_the_application_of_its_page(
        notes in (desks_of::<Pg>(), Pg::pages()),
        shelf in (desks_of::<Shelf>(), Shelf::pages()),
        clock in desks_of::<Clock>(),
        other in Screen::pages(),
    ) {
        a_link_is_read_by_its_own_side(&notes.0, notes.1, other)?;
        a_link_is_read_by_its_own_side(&shelf.0, shelf.1, other)?;
        a_link_is_read_by_its_own_side(&clock, Clock, other)?;
    }
}

/// The host's TypeScript finds the application's page loader by `type`.
#[test]
fn a_leaf_says_its_application() {
    let leaf = |page: Screen| serde_json::to_value(page.leaf()).expect("plain data");
    assert_eq!(leaf(Clock.into()), json!({ "type": "Clock", "leaf": null }));
    assert_eq!(
        leaf(Shelf::Book(3).into()),
        json!({ "type": "Shelf", "leaf": "Book(3)" })
    );
    assert_eq!(
        ScreenLeaf::inline(),
        r#"{ "type": "Notes", "leaf": string } | { "type": "Shelf", "leaf": string } | { "type": "Clock", "leaf": null }"#
    );
}
