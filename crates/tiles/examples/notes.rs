//! A notes reader on one desk: the list of notes with the note opened from it in one pane, and an
//! outline, which is another application, in a pane beside. It has no address, so it implements
//! `Page` and `Home` alone. Run it with `cargo run -p tiles --example notes`; `cargo test -p tiles`
//! runs it too.

use tiles::{
    Act, Arranged, At, Desk, Dir, Home, Measures, Page, Policy, Px, Shape, Share, Viewport, act,
    arrange, load, open, save,
};

#[derive(Debug, Clone, PartialEq, Eq)]
enum Pane {
    Notes,
    Note(u32),
    Outline,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Notes,
    Note,
    Outline,
}

impl Page for Pane {
    type Kind = Kind;

    fn kind(&self) -> Kind {
        match self {
            Pane::Notes => Kind::Notes,
            Pane::Note(_) => Kind::Note,
            Pane::Outline => Kind::Outline,
        }
    }

    fn shape(&self) -> Shape {
        let least = match self {
            Pane::Notes => 280,
            Pane::Note(_) => 560,
            Pane::Outline => 240,
        };
        Shape::Flows { least: Px(least) }
    }

    fn share(&self) -> Share {
        match self {
            Pane::Note(_) => Share::TWO,
            Pane::Notes | Pane::Outline => Share::ONE,
        }
    }

    fn opens(&self) -> Shape {
        Pane::Note(0).shape()
    }
}

impl Home for Pane {
    /// A note is opened from the list, and nothing opens the list or the outline, so each of those
    /// two is an application.
    fn home(&self) -> Pane {
        match self {
            Pane::Note(_) => Pane::Notes,
            Pane::Notes | Pane::Outline => self.clone(),
        }
    }
}

fn main() {
    let start = Desk::new(&Pane::Notes, Policy::default());
    let desk = act(start.clone(), Act::Link(Pane::Note(1)));
    let desk = act(desk, Act::Beside(Pane::Outline));
    // The note's own application is on a pane, so opening it moves the focus there, to the note.
    let desk = open(desk, &Pane::Notes);
    // A note opened from a note replaces it: pages of one kind open in place.
    let desk = act(desk, Act::Link(Pane::Note(2)));
    let m = Measures {
        divider: Px(16),
        row: Px(40),
        crumb: Px(0),
        tall: Px(320),
    };
    let wide = arrange(&desk, viewport(1280, 800), &m);
    let narrow = arrange(&desk, viewport(390, 844), &m);
    show(&wide);
    show(&narrow);

    // Wide: the list, the note and the outline side by side, with no crumb row.
    let pages: Vec<&Pane> = wide.tiles.iter().map(|t| &t.page).collect();
    assert_eq!(pages, [&Pane::Notes, &Pane::Note(2), &Pane::Outline]);
    assert_eq!(wide.rows.len(), 0);
    // Narrow: the focused note alone, with the list before it and the outline after it as crumbs.
    let pages: Vec<&Pane> = narrow.tiles.iter().map(|t| &t.page).collect();
    assert_eq!(pages, [&Pane::Note(2)]);
    let crumbs: Vec<(&Pane, At)> = narrow
        .rows
        .iter()
        .flat_map(|r| r.shown.iter().chain(&r.more))
        .map(|c| (&c.page, c.at))
        .collect();
    assert_eq!(
        crumbs,
        [
            (&Pane::Notes, At::Before),
            (&Pane::Note(2), At::Drawn),
            (&Pane::Outline, At::After)
        ]
    );
    // The outline put left of the notes stands there. The desk kept as plain data loads back as the
    // same pages, into a fresh start.
    let id = |pane: &Pane| {
        let tile = wide.tiles.iter().find(|t| t.page == *pane);
        tile.map(|t| t.id)
            .expect("the wide arrangement draws every pane")
    };
    let (list, outline) = (id(&Pane::Notes), id(&Pane::Outline));
    let desk = act(
        desk,
        Act::Put {
            leaf: outline,
            beside: list,
            edge: Dir::Left,
        },
    );
    let put = arrange(&desk, viewport(1280, 800), &m);
    let pages: Vec<&Pane> = put.tiles.iter().map(|t| &t.page).collect();
    assert_eq!(pages, [&Pane::Outline, &Pane::Notes, &Pane::Note(2)]);
    let kept = save(&desk);
    let back = load(&kept, &start).expect("a saved desk is well formed");
    assert_eq!(save(&back), kept);
}

fn viewport(w: u32, h: u32) -> Viewport {
    Viewport { w: Px(w), h: Px(h) }
}

#[test]
fn the_three_panes_arrange_as_main_says() {
    main();
}

fn show(a: &Arranged<Pane>) {
    println!("{} tile(s), {} crumb row(s):", a.tiles.len(), a.rows.len());
    for t in &a.tiles {
        let r = t.rect;
        println!(
            "  {:?} at ({}, {}), {} by {}, opens {:?}",
            t.page, r.x.0, r.y.0, r.w.0, r.h.0, t.opens
        );
    }
    for d in &a.dividers {
        println!("  a divider at x {}, {} wide", d.rect.x.0, d.rect.w.0);
    }
    for row in &a.rows {
        let crumbs: Vec<String> = row
            .shown
            .iter()
            .chain(&row.more)
            .map(|c| format!("{:?} {:?}", c.page, c.at))
            .collect();
        println!("  crumbs: {}", crumbs.join(", "));
    }
}
