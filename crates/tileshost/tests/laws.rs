//! What a desktop on a screen promises whatever the person does: a drag is a function of the desktop at the press and of
//! where the finger is, a press lost or given up leaves nothing, and the drawing holds every open page once.

use proptest::prelude::*;
use tiles::{Act, Home, Pull, Px, act, picture, print};
use tileshost::{
    Answer, Area, At, Drawing, Dressed, Entry, Filling, Front, Held, HomeStands, Name, Point,
    Press as Pressed, Rules, Stage, Step, Touch, Turns,
};

use page::Pg;
use walks::{Desk, Press, desks, meant, presses};

#[allow(dead_code)]
#[path = "../../tiles/tests/laws/page.rs"]
mod page;
#[allow(dead_code)]
#[path = "../../tiles/tests/laws/walks.rs"]
mod walks;

impl Dressed for Pg {
    type Leaf = String;

    fn leaf(&self) -> String {
        format!("{self:?}")
    }
}

/// The longest a press may go and be a tap.
const TAP: i32 = 4;

fn moved(at: Point, (x, y): (i32, i32)) -> Point {
    Point {
        x: at.x.saturating_add(x),
        y: at.y.saturating_add(y),
    }
}

fn middle(Area { x, y, w, h }: Area) -> Point {
    let half = |from: u32, length: u32| i32::try_from(from + length / 2).unwrap_or(i32::MAX);
    Point {
        x: half(x, w),
        y: half(y, h),
    }
}

prop_compose! {
    /// A desktop on a screen, and which of its lines a finger goes down on, if it has any.
    fn stages()((desktop, size, measures) in desks(), line in 0usize..40) -> (Stage<Pg>, usize) {
        let rules = Rules { measures, tap: Px(44), keep: 8 };
        (Stage::new(desktop, size, rules), line)
    }
}

/// The key of the line, and the middle of it.
fn pressed(drawing: &Drawing<String>, line: usize) -> Option<(String, Point)> {
    let line = drawing.lines.get(line % drawing.lines.len().max(1))?;
    Some((line.key.clone(), middle(line.rect)))
}

fn ways() -> impl Strategy<Value = Vec<(i32, i32)>> {
    prop::collection::vec((-900i32..900, -900i32..900), 0..5)
}

fn drag(stage: &mut Stage<Pg>, (on, at): &(String, Point), way: &[(i32, i32)]) {
    stage.touched(&Touch::Down {
        on: on.clone(),
        at: *at,
    });
    for by in way {
        stage.touched(&Touch::Move {
            at: moved(*at, *by),
        });
    }
}

/// The drawing with no line under a finger.
fn let_go(mut drawing: Drawing<String>) -> Drawing<String> {
    for line in &mut drawing.lines {
        line.held = Held::Free;
    }
    drawing
}

fn drawn(desktop: Desk, of: &(Desk, tiles::Size, tiles::Measures)) -> Drawing<String> {
    let rules = Rules {
        measures: of.2,
        tap: Px(44),
        keep: 8,
    };
    Stage::new(desktop, of.1, rules).drawing()
}

/// The browser's history: its entries, each as its address, the address before it and what is in front, and where it
/// stands.
#[derive(Debug, Clone)]
struct History {
    entries: Vec<(String, Option<String>, Front)>,
    at: usize,
}

impl History {
    /// The browser is at the entry it stands at: the stage arrives, and the entry takes the address.
    fn shows(&mut self, stage: &mut Stage<Pg>) {
        let (address, before, front) = self.entries[self.at].clone();
        self.entries[self.at].0 = stage.arrives(&address, before.as_deref(), front);
    }

    fn back(&mut self, stage: &mut Stage<Pg>) {
        self.at -= 1;
        self.shows(stage);
    }

    fn takes(
        &mut self,
        stage: &mut Stage<Pg>,
        Step {
            entry,
            address,
            front,
            ..
        }: Step,
    ) {
        match entry {
            Entry::Push => {
                let before = self.entries[self.at].0.clone();
                self.entries.truncate(self.at + 1);
                self.entries.push((address, Some(before), front));
                self.at += 1;
            }
            Entry::Replace => {
                self.entries[self.at].0 = address;
                self.entries[self.at].2 = front;
            }
            // The host arrives at the entry before with the new desktop's address, which the entry takes.
            Entry::Back => {
                self.at -= 1;
                self.entries[self.at].0 = address;
                self.shows(stage);
            }
        }
    }
}

#[derive(Debug, Clone)]
enum Did {
    Press(Press<Pg>),
    /// `‹`.
    Up,
    /// ↓, or ↑.
    Turn(bool),
    /// Home's button.
    Home,
    /// A name in Home: one of the open pages, by its place among them.
    Name(usize),
    Back,
    Forward,
}

fn dids() -> impl Strategy<Value = Vec<Did>> {
    let did = prop_oneof![
        8 => presses().prop_map(Did::Press),
        3 => Just(Did::Up),
        3 => any::<bool>().prop_map(Did::Turn),
        2 => Just(Did::Back),
        2 => Just(Did::Home),
        2 => (0usize..40).prop_map(Did::Name),
        1 => Just(Did::Forward),
    ];
    prop::collection::vec(did, 0..24)
}

/// The things of a list, in order.
#[allow(clippy::trivially_copy_pass_by_ref)] // the shape `Stage::standing` asks
fn among(list: &Pg) -> Vec<Pg> {
    let todos = (0..4).flat_map(|n| [Pg::Todo(n), Pg::Part(n), Pg::Step(n)]);
    let all = todos.chain((0..12).map(Pg::Letter));
    all.filter(|page| page.home() == *list).collect()
}

/// The press of ↓, or of ↑, where the line offers it.
fn turn(stage: &Stage<Pg>, down: bool) -> Option<Pressed> {
    let standing = stage.standing(among, |page| format!("{page:?}"));
    let Turns::Among { previous, next, .. } = standing.turn else {
        return None;
    };
    if down { next } else { previous }
}

/// Each window in sight, by its key, with the pages drawn in it.
fn sight(stage: &Stage<Pg>) -> Vec<(String, Vec<String>)> {
    let windows = stage.drawing().windows.into_iter();
    let mut all: Vec<_> = windows
        .map(|w| (w.key, w.pages.into_iter().map(|p| p.page).collect()))
        .collect();
    all.sort_unstable();
    all
}

/// Where the lines of `desktop` stand, and where a person put them before.
fn lines(desktop: &Desk) -> [serde_json::Value; 2] {
    let saved = serde_json::to_value(tiles::save(desktop)).expect("plain data");
    [saved["tree"].clone(), saved["habits"].clone()]
}

/// The smallest case `fill_and_show_more_are_steps` found. The list and the letter fit one above the other only with
/// the pixel that the picture allows, and not with the line in the middle: the bar of the other two windows takes room
/// from the letter's side.
#[test]
fn a_page_that_was_filled_offers_its_list_back_in_a_small_window() {
    let (tall, small) = (page::size(200, 604), page::size(200, 383));
    let go = |desktop: Desk, from, to| {
        let spot = tiles::spot(&desktop, &from, tall, &page::M);
        act(desktop, Act::Go { from, to, spot })
    };
    let letter = Pg::Letter(1);
    let mut desktop = go(tiles::Desktop::new(&letter), letter, Pg::Mail);
    for (from, to) in [
        (letter, Pg::Letter(0)),
        (Pg::Letter(0), Pg::Todos),
        (Pg::Todos, letter),
    ] {
        desktop = go(desktop, from, to);
    }
    // On a taller screen the person puts the line between the list and the letter.
    let drawn = picture(&desktop, tall, &page::M);
    let line = drawn
        .lines
        .iter()
        .find(|l| matches!(l.line, tiles::Between::Pages { .. }));
    let put = line
        .and_then(|l| l.pulled(Pull::To(Px(305))))
        .expect("the list waits behind its bar");
    let rules = Rules {
        measures: page::M,
        tap: Px(44),
        keep: 8,
    };
    let mut stage = Stage::new(act(desktop, put), small, rules);
    let pages = |stage: &Stage<Pg>| -> Vec<usize> {
        stage
            .drawing()
            .windows
            .iter()
            .map(|w| w.pages.len())
            .collect()
    };
    let fill = |stage: &Stage<Pg>| stage.standing(among, |page| format!("{page:?}")).fill;
    assert_eq!(
        (stage.desktop().windows().count(), pages(&stage)),
        (3, vec![2])
    );

    let Filling::Fill { press } = fill(&stage) else {
        panic!("{:?}", fill(&stage))
    };
    stage.pressed(&press);
    assert_eq!(pages(&stage), [1]);
    let Filling::Show { press } = fill(&stage) else {
        panic!("{:?}", fill(&stage))
    };
    stage.pressed(&press);
    assert_eq!(pages(&stage), [2]);
}

proptest! {
    // The screen no `Point` names is one case in ten, which a long run rejects more often than the default allows.
    #![proptest_config(ProptestConfig { max_global_rejects: 1 << 20, ..ProptestConfig::default() })]

    /// The stage's entry before and its front are what the history has, and after a step that pushed, Back shows what was
    /// in sight before the press. Home over the windows is an entry of its own: Back closes it, and a press in it leaves
    /// no trace of it, so Back then shows what was in sight before Home.
    #[test]
    fn back_takes_away_the_last_step((desktop, size, measures) in desks(), dids in dids()) {
        let mut history = History { entries: vec![(print(&desktop), None, Front::Windows)], at: 0 };
        let mut stage = Stage::new(desktop, size, Rules { measures, tap: Px(44), keep: 8 });
        stage.room(size, HomeStands::Over);
        for did in dids {
            match did {
                did @ (Did::Press(_) | Did::Up | Did::Turn(_)) => {
                    let (before, was, front) = (stage.desktop().clone(), sight(&stage), stage.front());
                    let step = match did {
                        Did::Press(press) => {
                            let act = meant(stage.desktop(), &press, size, &measures);
                            act.and_then(|act| stage.does(&act))
                        }
                        Did::Up => stage.pressed(&Pressed::Up),
                        Did::Turn(down) => turn(&stage, down).and_then(|press| stage.pressed(&press)),
                        Did::Home | Did::Name(_) | Did::Back | Did::Forward => None,
                    };
                    let Some(step) = step else { continue };
                    let (pushed, at) = (step.entry == Entry::Push, history.at);
                    let (replaced, backed) = (step.entry == Entry::Replace, step.entry == Entry::Back);
                    history.takes(&mut stage, step);
                    if front == Front::Home {
                        prop_assert!(!pushed && (replaced || backed));
                        prop_assert_eq!(stage.front(), Front::Windows);
                        prop_assert_eq!(history.at, if backed { at - 1 } else { at });
                    }
                    if pushed {
                        let mut gone_back = stage.clone();
                        history.clone().back(&mut gone_back);
                        prop_assert_eq!(print(gone_back.desktop()), print(&before));
                        // The note's exception: a line stands where it stands now, and not where it stood.
                        if lines(&before) == lines(gone_back.desktop()) {
                            prop_assert_eq!(sight(&gone_back), was);
                        }
                    }
                }
                Did::Home => {
                    let (was, front, at) = (sight(&stage), stage.front(), history.at);
                    let step = stage.pressed(&Pressed::Home).expect("the button always does something");
                    history.takes(&mut stage, step);
                    match front {
                        Front::Windows => {
                            prop_assert_eq!((history.at, stage.front()), (at + 1, Front::Home));
                            let mut gone_back = stage.clone();
                            history.clone().back(&mut gone_back);
                            prop_assert_eq!((gone_back.front(), sight(&gone_back)), (Front::Windows, was));
                        }
                        Front::Home => prop_assert_eq!((history.at, stage.front()), (at - 1, Front::Windows)),
                    }
                }
                Did::Name(n) => {
                    let open = stage.drawing().open;
                    let page = open[n % open.len()].page.clone();
                    let (front, at) = (stage.front(), history.at);
                    let step = stage.pressed(&Pressed::Open { page });
                    // From Home every name closes it, also the name of where the person is.
                    prop_assert!(front == Front::Windows || step.is_some());
                    let Some(step) = step else { continue };
                    let backed = step.entry == Entry::Back;
                    history.takes(&mut stage, step);
                    prop_assert_eq!(stage.front(), Front::Windows);
                    // Back is the entry before; else from Home the press takes Home's entry.
                    if backed {
                        prop_assert_eq!(history.at, at - 1);
                    } else if front == Front::Home {
                        prop_assert_eq!(history.at, at);
                    }
                }
                Did::Back if history.at > 0 => history.back(&mut stage),
                Did::Forward if history.at + 1 < history.entries.len() => {
                    history.at += 1;
                    history.shows(&mut stage);
                }
                Did::Back | Did::Forward => {}
            }
            prop_assert_eq!(stage.before().map(print), history.entries[history.at].1.clone());
            prop_assert_eq!(stage.front(), history.entries[history.at].2);
        }
    }

    /// ↓ and then ↑ is where the person was.
    #[test]
    fn down_then_up_is_where_the_person_was((desktop, size, measures) in desks()) {
        let mut stage = Stage::new(desktop, size, Rules { measures, tap: Px(44), keep: 8 });
        let Some(down) = turn(&stage, true) else { return Ok(()) };
        let was = print(stage.desktop());
        prop_assert!(stage.pressed(&down).is_some());
        let up = turn(&stage, false).expect("the thing just left is free");
        prop_assert!(stage.pressed(&up).is_some());
        prop_assert_eq!(print(stage.desktop()), was);
    }

    /// A press that is lost, or ended with Escape, leaves the desktop and the drawing of the press.
    #[test]
    fn a_press_given_up_leaves_nothing((mut stage, line) in stages(), way in ways(), lost in any::<bool>()) {
        let was = stage.clone();
        let Some(line) = pressed(&stage.drawing(), line) else { return Ok(()) };
        drag(&mut stage, &line, &way);
        let end = if lost { Touch::Lost } else { Touch::Key { on: None, key: "Escape".into() } };
        prop_assert_eq!(stage.touched(&end), Answer::Draws);
        prop_assert_eq!(stage, was);
    }

    /// A press that never goes further than a tap may is the tap, whatever it did.
    #[test]
    fn a_short_press_is_a_tap(
        (mut stage, line) in stages(),
        way in prop::collection::vec((-TAP..=TAP, -TAP..=TAP), 0..5),
    ) {
        let Some(line) = pressed(&stage.drawing(), line) else { return Ok(()) };
        let way: Vec<_> = way.into_iter().filter(|(x, y)| x * x + y * y <= TAP * TAP).collect();
        let mut tapped = stage.clone();
        drag(&mut tapped, &line, &[]);
        drag(&mut stage, &line, &way);
        prop_assert_eq!(stage.drawing(), tapped.drawing());
        prop_assert_eq!(stage.touched(&Touch::Up), tapped.touched(&Touch::Up));
        prop_assert_eq!(stage, tapped);
    }

    /// What is drawn during a drag is the picture of the desktop at the press after one pull, to where the finger is.
    /// Let go there, it stays.
    #[test]
    fn a_drag_is_a_function_of_the_press(
        of in desks(),
        line in 0usize..40,
        way in ways(),
        (x, y) in (-900i32..900, -900i32..900),
    ) {
        prop_assume!(x * x + y * y > TAP * TAP);
        let (desktop, size, measures) = of.clone();
        // A `Point` names every place on the screen, and 900 px around it.
        prop_assume!(size.w.max(size.h) < Px(1 << 30));
        let mut stage = Stage::new(desktop.clone(), size, Rules { measures, tap: Px(44), keep: 8 });
        let first = stage.drawing();
        let Some(pressed) = pressed(&first, line) else { return Ok(()) };
        drag(&mut stage, &pressed, &way);
        stage.touched(&Touch::Move { at: moved(pressed.1, (x, y)) });

        let lines = picture(&desktop, size, &measures).lines;
        let divider = &lines[line % lines.len()];
        let by = match divider.axis { tiles::Axis::Across => x, tiles::Axis::Down => y };
        let to = divider.at.0.saturating_add_signed(by);
        let after = match divider.pulled(Pull::To(Px(to))) {
            Some(pull) => act(desktop, pull),
            None => desktop,
        };
        prop_assert_eq!(let_go(stage.drawing()), drawn(after.clone(), &of));
        stage.touched(&Touch::Up);
        prop_assert_eq!(stage.desktop(), &after);
        prop_assert_eq!(stage.drawing(), drawn(after, &of));
    }

    /// Every page that is open is drawn once or out once. No two windows and no two lines have one key, and a line keeps
    /// its key where only the focus moves.
    #[test]
    fn every_open_page_is_drawn_or_out((stage, _) in stages(), to in 0usize..40) {
        let drawing = stage.drawing();
        let sorted = |mut all: Vec<String>| { all.sort_unstable(); all };
        let pages = drawing.windows.iter().flat_map(|w| &w.pages).map(|p| p.page.clone());
        let seen = sorted(pages.chain(drawing.out.iter().map(|o| o.page.clone())).collect());
        let desktop = stage.desktop();
        let open = desktop.windows().flat_map(|w| desktop.around(w)).map(|p| tiles::Address::print(&p));
        prop_assert_eq!(&seen, &sorted(open.collect()));
        prop_assert_eq!(&seen, &sorted(drawing.open.iter().map(|n| n.page.clone()).collect()));

        let keys = |drawing: &Drawing<String>| sorted(drawing.lines.iter().map(|l| l.key.clone()).collect());
        for mut all in [keys(&drawing), sorted(drawing.windows.iter().map(|w| w.key.clone()).collect())] {
            let count = all.len();
            all.dedup();
            prop_assert_eq!(all.len(), count);
        }

        let in_sight: Vec<_> = drawing.open.iter().filter(|n| n.at != At::Waits).collect();
        let to = tiles::Address::parse(&in_sight[to % in_sight.len()].page).expect("a page's own print");
        let from = *desktop.focused();
        let mut moved = stage.clone();
        moved.does(&Act::Go { from, to, spot: stage.spot(&from) });
        let after = moved.drawing();
        // Only the focus moved: the same pages stand in the same rectangles, and so do the lines.
        let stands = |d: &Drawing<String>| {
            let pages = d.windows.iter().flat_map(|w| &w.pages).map(|p| (p.page.clone(), p.rect));
            (pages.collect::<Vec<_>>(), d.lines.iter().map(|l| l.rect).collect::<Vec<_>>())
        };
        if stands(&after) == stands(&drawing) {
            prop_assert_eq!(keys(&after), keys(&drawing));
        }
    }

    /// A button that fills or shows more is never there and does nothing, and a page that was filled offers to show more.
    #[test]
    fn fill_and_show_more_are_steps((mut stage, _) in stages()) {
        let fill = |stage: &Stage<Pg>| stage.standing(among, |page| format!("{page:?}")).fill;
        match fill(&stage) {
            Filling::Nothing => {}
            Filling::Fill { press } => {
                prop_assert!(stage.pressed(&press).is_some());
                let Filling::Show { press } = fill(&stage) else {
                    return Err(TestCaseError::fail("a page that was filled offers to show more"));
                };
                prop_assert!(stage.pressed(&press).is_some());
            }
            Filling::Show { press } => prop_assert!(stage.pressed(&press).is_some()),
        }
    }

    /// What the page writes of an open page, the programs in it read. An address that was printed leads back to what it
    /// was printed of.
    #[test]
    fn what_is_written_is_read_back((mut stage, _) in stages()) {
        for name in stage.drawing().open {
            let read = prodrome_json::from_str::<Name<String>>(&serde_json::to_string(&name).unwrap());
            prop_assert_eq!(read.as_ref(), Ok(&name));
        }
        let address = print(stage.desktop());
        let drawing = stage.drawing();
        prop_assert_eq!(&stage.arrives(&address, None, Front::Windows), &address);
        prop_assert_eq!(stage.drawing(), drawing);
    }
}
