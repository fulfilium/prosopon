//! The functions of docs/look.md, as the drawings use them. `rustc -O look.rs && ./look <directory>` writes one file of
//! custom properties for each look, and first tries the laws over random colours and papers; a law that fails stops it.

use std::fmt::Write as _;

// ---------------------------------------------------------------- colour

#[derive(Clone, Copy, Debug)]
struct Oklch {
    l: f64,
    c: f64,
    h: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Srgb([f64; 3]);

const fn oklch(l: f64, c: f64, h: f64) -> Oklch {
    Oklch { l, c, h }
}

impl Oklch {
    fn linear(self) -> [f64; 3] {
        let (a, b) = (
            self.c * self.h.to_radians().cos(),
            self.c * self.h.to_radians().sin(),
        );
        let l = (self.l + 0.396_337_777_4 * a + 0.215_803_757_3 * b).powi(3);
        let m = (self.l - 0.105_561_345_8 * a - 0.063_854_172_8 * b).powi(3);
        let s = (self.l - 0.089_484_177_5 * a - 1.291_485_548_0 * b).powi(3);
        [
            4.076_741_662_1 * l - 3.307_711_591_3 * m + 0.230_969_929_2 * s,
            -1.268_438_004_6 * l + 2.609_757_401_1 * m - 0.341_319_396_5 * s,
            -0.004_196_086_3 * l - 0.703_418_614_7 * m + 1.707_614_701_0 * s,
        ]
    }

    /// The colour a screen shows: the chroma comes down until the colour is in sRGB, and each channel is a whole byte.
    fn shown(self) -> Srgb {
        let fits = |c: f64| {
            Oklch { c, ..self }
                .linear()
                .iter()
                .all(|x| (-0.0005..=1.0005).contains(x))
        };
        let mut c = self.c;
        if !fits(c) {
            let (mut low, mut high) = (0.0, c);
            for _ in 0..24 {
                let mid = (low + high) / 2.0;
                if fits(mid) { low = mid } else { high = mid }
            }
            c = low;
        }
        Srgb(Oklch { c, ..self }.linear().map(|x| {
            let x = x.clamp(0.0, 1.0);
            let v = if x <= 0.003_130_8 {
                12.92 * x
            } else {
                1.055 * x.powf(1.0 / 2.4) - 0.055
            };
            (v * 255.0).round() / 255.0
        }))
    }

    fn quiet(self) -> Oklch {
        Oklch {
            c: self.c.min(0.35 * (1.0 - self.l)),
            ..self
        }
    }

    /// The same on a dark ground: chroma in proportion to the distance from it.
    fn quiet_dark(self, paper: Oklch) -> Oklch {
        Oklch {
            c: self.c.min(0.35 * (self.l - paper.l).max(0.0) + paper.c),
            ..self
        }
    }

    fn as_text(self) -> Oklch {
        Oklch {
            c: self.c.min(0.4 * self.l),
            ..self
        }
    }
}

impl Srgb {
    fn hex(self) -> String {
        let [r, g, b] = self.0.map(|x| (x * 255.0).round() as u8);
        format!("#{r:02x}{g:02x}{b:02x}")
    }

    fn wcag(self, on: Srgb) -> f64 {
        let y = |c: Srgb| {
            let [r, g, b] = c.0.map(|x| {
                if x <= 0.040_45 {
                    x / 12.92
                } else {
                    ((x + 0.055) / 1.055).powf(2.4)
                }
            });
            0.2126 * r + 0.7152 * g + 0.0722 * b
        };
        let (a, b) = (y(self) + 0.05, y(on) + 0.05);
        if a > b { a / b } else { b / a }
    }

    /// APCA 0.0.98G, without its sign.
    fn apca(self, on: Srgb) -> f64 {
        let y = |c: Srgb| {
            let [r, g, b] = c.0.map(|x| x.powf(2.4));
            let y = 0.212_672_9 * r + 0.715_152_2 * g + 0.072_175_0 * b;
            if y < 0.022 {
                y + (0.022 - y).powf(1.414)
            } else {
                y
            }
        };
        let (text, ground) = (y(self), y(on));
        if (text - ground).abs() < 0.0005 {
            0.0
        } else if ground > text {
            let s = (ground.powf(0.56) - text.powf(0.57)) * 1.14;
            if s < 0.1 { 0.0 } else { (s - 0.027) * 100.0 }
        } else {
            let s = (ground.powf(0.65) - text.powf(0.62)) * 1.14;
            if s > -0.1 { 0.0 } else { -(s + 0.027) * 100.0 }
        }
    }
}

#[derive(Clone, Copy)]
struct Ramp {
    from: Oklch,
    to: Oklch,
}

const STRONG: f64 = 0.30;
const SHIFT: f64 = 15.0;

impl Ramp {
    /// The ramp whose value at `STRONG` is `colour`.
    fn through(colour: Oklch) -> Ramp {
        let t = STRONG;
        let (l0, l1) = if colour.l >= t {
            ((colour.l - t) / (1.0 - t), 1.0)
        } else {
            (0.0, colour.l / t)
        };
        let c1 = 0.02_f64.min(colour.c);
        Ramp {
            from: oklch(
                l0,
                ((colour.c - t * c1) / (1.0 - t)).max(0.0),
                colour.h - t * SHIFT,
            ),
            to: oklch(l1, c1, colour.h - t * SHIFT + SHIFT),
        }
    }

    fn at(self, t: f64) -> Oklch {
        let mix = |a: f64, b: f64| a + (b - a) * t;
        oklch(
            mix(self.from.l, self.to.l),
            mix(self.from.c, self.to.c),
            mix(self.from.h, self.to.h),
        )
    }

    /// The tone of the ramp at lightness `l`. Beyond its ends the ramp goes on to black and to white.
    fn tone(self, l: f64) -> Oklch {
        let t = ((l - self.from.l) / (self.to.l - self.from.l)).clamp(0.0, 1.0);
        Oklch { l, ..self.at(t) }
    }
}

// ---------------------------------------------------------------- contrast

#[derive(Clone, Copy)]
struct Need {
    lc: f64,
    ratio: f64,
}

/// The four needs of typst-design, by the size of the words.
const SMALL: Need = Need {
    lc: 90.0,
    ratio: 7.0,
};
const BODY: Need = Need {
    lc: 75.0,
    ratio: 7.0,
};
const SUBHEAD: Need = Need {
    lc: 60.0,
    ratio: 4.5,
};
const HEADLINE: Need = Need {
    lc: 45.0,
    ratio: 3.0,
};

impl Need {
    fn met(self, text: Srgb, on: Srgb) -> bool {
        text.apca(on) >= self.lc && text.wcag(on) >= self.ratio
    }
}

/// What a role needs on the papers, and on a tone that stands on them.
#[derive(Clone, Copy)]
struct Reads {
    paper: Need,
    tone: Need,
}

const INK: Reads = Reads {
    paper: SMALL,
    tone: BODY,
};
const NOTE: Reads = Reads {
    paper: BODY,
    tone: SUBHEAD,
};
const ACT: Reads = Reads {
    paper: SUBHEAD,
    tone: SUBHEAD,
};
const EDGE: Reads = Reads {
    paper: HEADLINE,
    tone: HEADLINE,
};

/// Every ground on which words of any role may stand.
struct Grounds {
    papers: [Srgb; 3],
    tones: Vec<Srgb>,
}

impl Reads {
    fn met(self, text: Srgb, on: &Grounds) -> bool {
        on.papers.iter().all(|&g| self.paper.met(text, g))
            && on.tones.iter().all(|&g| self.tone.met(text, g))
    }
}

#[derive(Clone, Copy, Debug)]
enum Theme {
    Light,
    Dark,
}

impl Theme {
    fn pick<T>(self, light: T, dark: T) -> T {
        match self {
            Theme::Light => light,
            Theme::Dark => dark,
        }
    }

    fn away(self, l: f64) -> f64 {
        self.pick(l - 0.01, l + 0.01)
    }
}

/// The first tone, from `start` away from the grounds, that reads on every one of them.
fn readable(ramp: Ramp, start: f64, theme: Theme, reads: Reads, on: &Grounds) -> Srgb {
    let mut l = start;
    loop {
        let tone = ramp.tone(l.clamp(0.0, 1.0));
        let shown = if reads.paper.lc >= BODY.lc {
            tone.as_text()
        } else {
            tone
        }
        .shown();
        if reads.met(shown, on) || !(0.0..=1.0).contains(&l) {
            return shown;
        }
        l = theme.away(l);
    }
}

// ---------------------------------------------------------------- the look

#[derive(Clone, Copy)]
struct Scale {
    base: f64,
    ratio: f64,
}

impl Scale {
    fn at(self, n: f64) -> f64 {
        self.base * self.ratio.powf(n)
    }
}

/// A light ground that leaves room for ink. One that does not is refused where the look is written.
#[derive(Clone, Copy)]
struct Day(Oklch);

/// A dark ground that leaves room for light words.
#[derive(Clone, Copy)]
struct Night(Oklch);

impl Day {
    const DARKEST: f64 = 0.955;

    const fn paper(l: f64, c: f64, h: f64) -> Day {
        assert!(l >= Day::DARKEST && l <= 1.0 && c >= 0.0 && c <= 0.02);
        Day(oklch(l, c, h))
    }
}

impl Night {
    const LIGHTEST: f64 = 0.22;

    const fn paper(l: f64, c: f64, h: f64) -> Night {
        assert!(l >= 0.0 && l <= Night::LIGHTEST && c >= 0.0 && c <= 0.02);
        Night(oklch(l, c, h))
    }
}

/// What the one colour is for.
#[derive(Clone, Copy)]
enum Colour {
    /// It is the words of an act and the main act's ground.
    Speaks(Titles),
    /// It is the ground under what the person did, and nothing else.
    Marks,
}

#[derive(Clone, Copy)]
enum Titles {
    Coloured,
    Ink,
}

/// What parts one item from the next, and one fact from the next.
#[derive(Clone, Copy)]
enum Between {
    DashesAndDiamonds,
    HairlinesAndDots,
}

/// How a group of items stands on the page.
#[derive(Clone, Copy)]
enum Group {
    Open,
    Carded,
}

#[derive(Clone, Copy)]
enum Corners {
    Square,
    /// The corner of a control, in px.
    Round(f64),
}

#[derive(Clone, Copy)]
enum Case {
    AsWritten,
    /// Capitals are taller than small letters, so they stand one step lower on the scale.
    Capitals,
}

#[derive(Clone, Copy)]
struct Voice {
    family: &'static str,
    weight: u16,
    tracking: f64,
    stretch: &'static str,
    case: Case,
}

#[derive(Clone, Copy)]
struct Look {
    name: &'static str,
    colour: Oklch,
    colour_is: Colour,
    day: Day,
    night: Night,
    title: Voice,
    heading: Voice,
    item: Voice,
    read: Voice,
    control: Voice,
    body: f64,
    ratio: f64,
    title_step: f64,
    unit: f64,
    corners: Corners,
    between: Between,
    group: Group,
}

const DANGER: Oklch = Oklch {
    l: 0.52,
    c: 0.21,
    h: 29.0,
};

/// Every role that is a colour.
struct Palette {
    ground: Srgb,
    raised: Srgb,
    sheet: Srgb,
    fill: Srgb,
    ink: Srgb,
    note: Srgb,
    title: Srgb,
    heading: Srgb,
    act: Srgb,
    main: Srgb,
    main_held: Srgb,
    on_main: Srgb,
    chosen: Srgb,
    on_chosen: Srgb,
    diamond: Srgb,
    diamond_line: Srgb,
    rule: Srgb,
    edge: Srgb,
    danger: Srgb,
    scrim: Srgb,
}

impl Palette {
    fn css(&self, theme: Theme) -> [(&'static str, String); 20] {
        [
            ("ground", self.ground.hex()),
            ("raised", self.raised.hex()),
            ("sheet", self.sheet.hex()),
            ("fill", self.fill.hex()),
            ("ink", self.ink.hex()),
            ("note", self.note.hex()),
            ("title", self.title.hex()),
            ("heading", self.heading.hex()),
            ("act", self.act.hex()),
            ("main", self.main.hex()),
            ("main-held", self.main_held.hex()),
            ("on-main", self.on_main.hex()),
            ("chosen", self.chosen.hex()),
            ("on-chosen", self.on_chosen.hex()),
            ("diamond", self.diamond.hex()),
            ("diamond-line", self.diamond_line.hex()),
            ("rule", self.rule.hex()),
            ("edge", self.edge.hex()),
            ("danger", self.danger.hex()),
            (
                "scrim",
                format!("{}{}", self.scrim.hex(), theme.pick("99", "8c")),
            ),
        ]
    }
}

/// How far the main act stands off its page: WCAG 2 asks 3:1 of a thing that is not words.
const STANDS: f64 = 3.0;

fn palette(look: &Look, theme: Theme) -> Palette {
    let ramp = Ramp::through(look.colour);
    let paper = theme.pick(look.day.0, look.night.0);
    let neutral = Ramp {
        from: oklch(0.0, 0.010, paper.h),
        to: oklch(1.0, 0.010, paper.h),
    };
    let ground = paper.shown();
    // What stands over the page: the light paper itself, which the scrim parts from its page, or a dark one a little nearer.
    let sheet = theme
        .pick(
            paper,
            Oklch {
                l: paper.l + 0.036,
                ..paper
            },
        )
        .shown();
    let raised = theme
        .pick(
            Oklch {
                l: (paper.l + 0.035).min(1.0),
                c: paper.c * 0.4,
                ..paper
            },
            Oklch {
                l: paper.l + 0.081,
                ..paper
            },
        )
        .shown();
    // A quiet tone `d` away from the paper, and the same tone almost grey.
    let toned = |d: f64| match theme {
        Theme::Light => ramp.tone(paper.l - d).quiet(),
        Theme::Dark => ramp.tone(paper.l + 1.6 * d).quiet_dark(paper),
    };
    let grey = |d: f64, colour: f64, own: f64| {
        let t = toned(d);
        Oklch {
            c: t.c * colour + paper.c * own,
            h: paper.h,
            ..t
        }
        .shown()
    };
    let fill = grey(theme.pick(0.06, 0.08), 0.12, 1.5);

    // What the person did: what they chose, ticked and said. A marker carries its own dark ink, so no other words stand on it.
    let marker_ink = oklch(0.20, 0.012, look.colour.h).shown();
    let (chosen, tones) = match look.colour_is {
        Colour::Speaks(_) => {
            let chosen = toned(theme.pick(0.09, 0.13)).shown();
            (chosen, vec![fill, chosen])
        }
        Colour::Marks => (marker(look.colour, theme, marker_ink), vec![fill]),
    };
    let on = Grounds {
        papers: [ground, sheet, raised],
        tones,
    };

    let ink = readable(neutral, theme.pick(0.25, 0.93), theme, INK, &on);
    let words = |start: f64| readable(ramp, start, theme, ACT, &on);
    let strong = theme.pick(look.colour.l, 0.78);
    let (act, title, heading, edge, rule) = match look.colour_is {
        Colour::Speaks(Titles::Coloured) => (
            words(strong),
            words(strong),
            readable(ramp, theme.pick(0.48, 0.74), theme, NOTE, &on),
            readable(ramp, theme.pick(0.66, 0.55), theme, EDGE, &on),
            toned(0.12).shown(),
        ),
        Colour::Speaks(Titles::Ink) => (
            words(strong),
            ink,
            ink,
            readable(neutral, theme.pick(0.66, 0.55), theme, EDGE, &on),
            grey(0.10, 0.15, 1.0),
        ),
        Colour::Marks => (
            ink,
            ink,
            ink,
            readable(neutral, theme.pick(0.66, 0.55), theme, EDGE, &on),
            grey(0.10, 0.15, 1.0),
        ),
    };
    let (main, main_held, on_main, on_chosen) = match look.colour_is {
        Colour::Speaks(_) => {
            let on_main = ramp.tone(0.99).quiet().shown();
            let main = stands(ramp, look.colour.l, on_main, [ground, sheet]);
            (
                ramp.tone(main).shown(),
                ramp.tone((main - 0.07).max(0.0)).shown(),
                on_main,
                ink,
            )
        }
        Colour::Marks => (
            ink,
            neutral.tone(theme.pick(0.38, 0.80)).shown(),
            ground,
            marker_ink,
        ),
    };
    Palette {
        ground,
        raised,
        sheet,
        fill,
        ink,
        note: readable(neutral, theme.pick(0.52, 0.68), theme, NOTE, &on),
        title,
        heading,
        act,
        main,
        main_held,
        on_main,
        chosen,
        on_chosen,
        diamond: toned(0.05).shown(),
        diamond_line: toned(0.20).shown(),
        rule,
        edge,
        danger: readable(
            Ramp::through(DANGER),
            theme.pick(0.52, 0.72),
            theme,
            NOTE,
            &on,
        ),
        scrim: theme
            .pick(oklch(0.2, 0.01, paper.h), oklch(0.0, 0.0, 0.0))
            .shown(),
    }
}

/// The lightness of the main act. From the chosen colour it goes darker until the lightest words read on it, and then
/// lighter until it stands off its page.
fn stands(ramp: Ramp, start: f64, words: Srgb, page: [Srgb; 2]) -> f64 {
    let mut l = start;
    while l > 0.0 && !SUBHEAD.met(words, ramp.tone(l).shown()) {
        l -= 0.01;
    }
    while l < 1.0 && !page.iter().all(|&g| ramp.tone(l).shown().wcag(g) >= STANDS) {
        l += 0.005;
    }
    l
}

/// A marker is the same marker on both papers, a little quieter at night. It goes lighter until dark ink reads on it.
fn marker(colour: Oklch, theme: Theme, ink: Srgb) -> Srgb {
    let mut l = theme.pick(colour.l, colour.l - 0.12).clamp(0.0, 1.0);
    loop {
        let shown = Oklch {
            l,
            c: colour.c * theme.pick(0.75, 0.68),
            h: colour.h,
        }
        .shown();
        if BODY.met(ink, shown) || l >= 1.0 {
            return shown;
        }
        l = (l + 0.01).min(1.0);
    }
}

/// The room of one line: the words, and half of the body size between them and the next, whatever the size of the words.
fn leading(look: &Look, size: f64) -> f64 {
    size + 0.5 * look.body
}

fn sizes(look: &Look) -> Vec<(String, String)> {
    let kind = type_scale(look);
    let mut out: Vec<(String, String)> = Vec::new();
    let mut role = |name: &str, voice: Voice, step: f64| {
        let (size, case) = match voice.case {
            Case::AsWritten => (kind.at(step), "none"),
            Case::Capitals => (kind.at(step - 1.0), "uppercase"),
        };
        let line = leading(look, size) / size;
        out.push((
            format!("t-{name}"),
            format!(
                "{} {:.4}rem / {line:.3} {}",
                voice.weight,
                size / 16.0,
                voice.family
            ),
        ));
        out.push((
            format!("t-{name}-tracking"),
            format!("{}em", voice.tracking),
        ));
        out.push((format!("t-{name}-case"), case.into()));
        out.push((format!("t-{name}-stretch"), voice.stretch.into()));
    };
    role("title", look.title, look.title_step);
    // The title of a layer over the page, or of a talk, stands two steps below a page's own.
    role("layer", look.title, look.title_step - 2.0);
    role("item", look.item, 0.5);
    role("heading", look.heading, 0.0);
    role("read", look.read, 0.0);
    role("control", look.control, 0.0);
    role(
        "strong",
        Voice {
            weight: 600,
            ..look.control
        },
        0.0,
    );
    role("note", look.control, -1.0);
    for (name, n) in SPACES {
        out.push((
            format!("s-{name}"),
            format!("{}px", space_scale(look).at(n)),
        ));
    }
    for (name, n) in TIMES {
        out.push((format!("m-{name}"), format!("{:.0}ms", BEAT.at(n))));
    }
    let mut put =
        |pairs: &[(&str, &str)]| out.extend(pairs.iter().map(|&(k, v)| (k.into(), v.into())));
    put(&[
        ("gutter", "20px"),
        ("focus", "var(--act)"),
        ("c-enter", "cubic-bezier(0.2, 0.9, 0.3, 1)"),
        ("c-leave", "cubic-bezier(0.4, 0, 1, 1)"),
    ]);
    put(match look.between {
        Between::DashesAndDiamonds => &[
            ("between-size", "0.4em"),
            ("between-fill", "var(--diamond)"),
            ("between-line", "1px solid var(--diamond-line)"),
            ("between-round", "0.15em"),
            (
                "rule-image",
                "linear-gradient(90deg, transparent 2px, var(--rule) 2px 6px, transparent 6px)",
            ),
            ("rule-size", "8px 100%"),
            ("rule-height", "2px"),
            ("rule-over", "-2px"),
            ("head-rule", "2px"),
            ("head-gap", "24px"),
            (
                "field-line",
                "inset 0 -1.5px var(--edge), inset 0 0 0 1px var(--rule)",
            ),
        ],
        Between::HairlinesAndDots => &[
            ("between-size", "3px"),
            ("between-fill", "currentcolor"),
            ("between-line", "0"),
            ("between-round", "50%"),
            ("rule-image", "linear-gradient(var(--rule), var(--rule))"),
            ("rule-size", "100% 1px"),
            ("rule-height", "1px"),
            ("rule-over", "0px"),
            ("head-rule", "0px"),
            ("head-gap", "32px"),
            ("field-line", "inset 0 0 0 1px var(--edge)"),
        ],
    });
    put(match look.group {
        Group::Open => &[
            ("group-ground", "none"),
            ("group-inset", "0px"),
            ("group-pad", "0px"),
        ],
        Group::Carded => &[
            ("group-ground", "var(--raised)"),
            ("group-inset", "16px"),
            ("group-pad", "5px"),
        ],
    });
    let control = match look.corners {
        Corners::Square => {
            put(&[("r-chip", "2px"), ("r-tick", "1px"), ("r-bubble", "4px")]);
            2.0
        }
        Corners::Round(control) => {
            put(&[("r-chip", "999px"), ("r-tick", "6px"), ("r-bubble", "18px")]);
            control
        }
    };
    out.push(("r-control".into(), format!("{control}px")));
    out.push(("r-sheet".into(), format!("{}px", control * 1.5)));
    out
}

const SPACES: [(&str, f64); 4] = [
    ("near", 0.0),
    ("with", 1.0),
    ("apart", 2.0),
    ("section", 3.0),
];
const TIMES: [(&str, f64); 3] = [("answer", 0.0), ("leave", 1.0), ("enter", 2.0)];
const BEAT: Scale = Scale {
    base: 120.0,
    ratio: 1.5,
};

fn type_scale(look: &Look) -> Scale {
    Scale {
        base: look.body,
        ratio: look.ratio,
    }
}

fn space_scale(look: &Look) -> Scale {
    Scale {
        base: look.unit,
        ratio: 2.0,
    }
}

fn css(look: &Look) -> String {
    let mut out = format!("/* Written by look.rs: {}. */\n:root {{\n", look.name);
    for (k, v) in palette(look, Theme::Light).css(Theme::Light) {
        let _ = writeln!(out, "  --{k}: {v};");
    }
    for (k, v) in sizes(look) {
        let _ = writeln!(out, "  --{k}: {v};");
    }
    out.push_str("}\n\n@media (prefers-color-scheme: dark) {\n  :root {\n");
    for (k, v) in palette(look, Theme::Dark).css(Theme::Dark) {
        let _ = writeln!(out, "    --{k}: {v};");
    }
    out.push_str("  }\n}\n\n@media (prefers-reduced-motion: reduce) {\n  :root {\n");
    for (name, _) in TIMES {
        let _ = writeln!(out, "    --m-{name}: 0ms;");
    }
    out.push_str("  }\n}\n");
    out
}

const SERIF: &str = "\"Prosopon Serif\", Georgia, serif";
const SANS: &str = "\"Prosopon Sans\", system-ui, sans-serif";
const TITLES: &str = "\"Crimson Pro\", Georgia, serif";
const SYSTEM: &str = "system-ui, sans-serif";
const MONA: &str = "\"Prosopon Marker\", system-ui, sans-serif";

const fn voice(family: &'static str, weight: u16, tracking: f64) -> Voice {
    Voice {
        family,
        weight,
        tracking,
        stretch: "normal",
        case: Case::AsWritten,
    }
}

const LOOKS: [Look; 3] = [
    Look {
        name: "a",
        colour: oklch(0.335, 0.134, 14.0),
        colour_is: Colour::Speaks(Titles::Coloured),
        day: Day::paper(0.975, 0.008, 75.0),
        night: Night::paper(0.21, 0.007, 20.0),
        title: voice(TITLES, 600, -0.005),
        heading: Voice {
            case: Case::Capitals,
            ..voice(SANS, 600, 0.12)
        },
        item: voice(SERIF, 500, 0.0),
        read: voice(SERIF, 400, 0.0),
        control: voice(SANS, 400, 0.0),
        body: 17.0,
        ratio: 1.2,
        title_step: 4.0,
        unit: 4.0,
        corners: Corners::Round(6.0),
        between: Between::DashesAndDiamonds,
        group: Group::Open,
    },
    Look {
        name: "b",
        colour: oklch(0.52, 0.19, 257.0),
        colour_is: Colour::Speaks(Titles::Ink),
        day: Day::paper(0.965, 0.003, 265.0),
        night: Night::paper(0.16, 0.004, 265.0),
        title: voice(SYSTEM, 700, -0.02),
        heading: voice(SYSTEM, 600, 0.0),
        item: voice(SYSTEM, 600, 0.0),
        read: voice(SYSTEM, 400, 0.0),
        control: voice(SYSTEM, 400, 0.0),
        body: 16.0,
        ratio: 1.2,
        title_step: 3.0,
        unit: 4.0,
        corners: Corners::Round(12.0),
        between: Between::HairlinesAndDots,
        group: Group::Carded,
    },
    Look {
        name: "c",
        colour: oklch(0.90, 0.18, 112.0),
        colour_is: Colour::Marks,
        day: Day::paper(0.985, 0.002, 110.0),
        night: Night::paper(0.18, 0.004, 110.0),
        title: Voice {
            stretch: "75%",
            ..voice(MONA, 800, -0.02)
        },
        heading: voice(MONA, 700, 0.0),
        item: voice(MONA, 600, 0.0),
        read: voice(MONA, 400, 0.0),
        control: voice(MONA, 450, 0.0),
        body: 16.0,
        ratio: 1.25,
        title_step: 5.0,
        unit: 4.0,
        corners: Corners::Square,
        between: Between::HairlinesAndDots,
        group: Group::Open,
    },
];

// ---------------------------------------------------------------- the laws

/// Words of every role read on every ground where they may stand, and the main act stands off its page.
fn reads(look: &Look, theme: Theme) {
    let p = palette(look, theme);
    let on = Grounds {
        papers: [p.ground, p.sheet, p.raised],
        tones: match look.colour_is {
            Colour::Speaks(_) => vec![p.fill, p.chosen],
            Colour::Marks => vec![p.fill],
        },
    };
    let roles = [
        ("ink", p.ink, INK),
        ("note", p.note, NOTE),
        ("danger", p.danger, NOTE),
        ("heading", p.heading, NOTE),
        ("title", p.title, ACT),
        ("act", p.act, ACT),
        ("edge", p.edge, EDGE),
    ];
    let told = format!(
        "{} {theme:?} {:?} on {:?}",
        look.name,
        look.colour,
        theme.pick(look.day.0, look.night.0)
    );
    for (role, words, need) in roles {
        assert!(
            need.met(words, &on),
            "{role} {} does not read: {told}",
            words.hex()
        );
    }
    for (role, words, ground, need) in [
        ("on-main", p.on_main, p.main, SUBHEAD),
        ("on-main, held", p.on_main, p.main_held, SUBHEAD),
        ("on-chosen", p.on_chosen, p.chosen, BODY),
    ] {
        assert!(
            need.met(words, ground),
            "{role} {} on {} does not read: {told}",
            words.hex(),
            ground.hex()
        );
    }
    for page in [p.ground, p.sheet] {
        assert!(
            p.main.wcag(page) >= STANDS,
            "main {} does not stand off {}: {told}",
            p.main.hex(),
            page.hex()
        );
    }
}

/// The ramp through a colour gives that colour back, and its lightness rises.
fn ramp_goes_through(colour: Oklch) {
    let ramp = Ramp::through(colour);
    let there = ramp.at(STRONG);
    let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
    assert!(
        near(there.l, colour.l) && near(there.c, colour.c) && near(there.h, colour.h),
        "{colour:?} came back as {there:?}"
    );
    assert!(ramp.from.l < ramp.to.l, "{colour:?}");
}

/// Two steps are one step of their sum. Sizes rise, a line is longer than its words, and larger words stand closer.
fn type_scales(look: &Look, m: f64, n: f64) {
    let scale = type_scale(look);
    assert!((scale.at(m + n) * scale.base / (scale.at(m) * scale.at(n)) - 1.0).abs() < 1e-9);
    let (small, large) = (scale.at(m.min(n)), scale.at(m.max(n) + 0.5));
    assert!(small < large && leading(look, small) > small);
    assert!(leading(look, large) / large < leading(look, small) / small);
}

/// What belongs together stands nearer, and what leaves is sooner gone than what enters is there.
fn spaces_and_times_rise(look: &Look) {
    let rise = |steps: &[(&str, f64)], scale: Scale| {
        steps
            .windows(2)
            .all(|w| scale.at(w[0].1) < scale.at(w[1].1))
    };
    assert!(rise(&SPACES, space_scale(look)) && rise(&TIMES, BEAT));
}

const COLOURS: usize = 4000;

fn main() {
    let out = std::env::args().nth(1).expect("a directory");
    let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
    let mut random = |low: f64, high: f64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        low + (high - low) * (seed >> 11) as f64 / (1_u64 << 53) as f64
    };
    for _ in 0..COLOURS {
        let colour = oklch(random(0.0, 1.0), random(0.0, 0.3), random(0.0, 360.0));
        ramp_goes_through(colour);
        let day = Day::paper(
            random(Day::DARKEST, 1.0),
            random(0.0, 0.02),
            random(0.0, 360.0),
        );
        let night = Night::paper(
            random(0.0, Night::LIGHTEST),
            random(0.0, 0.02),
            random(0.0, 360.0),
        );
        let (body, ratio, unit) = (random(14.0, 22.0), random(1.1, 1.5), random(2.0, 8.0));
        for look in LOOKS {
            let any = Look {
                colour,
                day,
                night,
                body,
                ratio,
                unit,
                ..look
            };
            for theme in [Theme::Light, Theme::Dark] {
                reads(&Look { colour, ..look }, theme);
                reads(&any, theme);
            }
            type_scales(&any, random(-2.0, 6.0), random(-2.0, 6.0));
            spaces_and_times_rise(&any);
        }
    }
    for look in LOOKS {
        for theme in [Theme::Light, Theme::Dark] {
            reads(&look, theme);
        }
        std::fs::write(format!("{out}/{}.css", look.name), css(&look))
            .expect("the directory can be written");
    }
    println!(
        "{} palettes read: {COLOURS} colours, 3 looks, 2 themes, on the look's paper and on any",
        COLOURS * 12
    );
}
