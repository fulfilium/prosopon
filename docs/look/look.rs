//! The functions of docs/look.md, as the drawings use them. `rustc -O look.rs && ./look <directory>` writes one file of
//! custom properties for each look, and first tries the laws over many colours.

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

fn oklch(l: f64, c: f64, h: f64) -> Oklch {
    Oklch { l, c, h }
}

impl Oklch {
    fn linear(self) -> [f64; 3] {
        let (a, b) = (self.c * self.h.to_radians().cos(), self.c * self.h.to_radians().sin());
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
        let fits = |c: f64| Oklch { c, ..self }.linear().iter().all(|x| (-0.0005..=1.0005).contains(x));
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
            let v = if x <= 0.003_130_8 { 12.92 * x } else { 1.055 * x.powf(1.0 / 2.4) - 0.055 };
            (v * 255.0).round() / 255.0
        }))
    }

    fn quiet(self) -> Oklch {
        Oklch { c: self.c.min(0.35 * (1.0 - self.l)), ..self }
    }

    /// The same on a dark ground: chroma in proportion to the distance from it.
    fn quiet_dark(self, paper: Oklch) -> Oklch {
        Oklch { c: self.c.min(0.35 * (self.l - paper.l).max(0.0) + paper.c), ..self }
    }

    fn as_text(self) -> Oklch {
        Oklch { c: self.c.min(0.4 * self.l), ..self }
    }
}

impl Srgb {
    fn hex(self) -> String {
        let [r, g, b] = self.0.map(|x| (x * 255.0).round() as u8);
        format!("#{r:02x}{g:02x}{b:02x}")
    }

    fn wcag(self, on: Srgb) -> f64 {
        let y = |c: Srgb| {
            let [r, g, b] = c.0.map(|x| if x <= 0.040_45 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) });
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
            if y < 0.022 { y + (0.022 - y).powf(1.414) } else { y }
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
        let (l0, l1) = if colour.l >= t { ((colour.l - t) / (1.0 - t), 1.0) } else { (0.0, colour.l / t) };
        let c1 = 0.02_f64.min(colour.c);
        Ramp {
            from: oklch(l0, ((colour.c - t * c1) / (1.0 - t)).max(0.0), colour.h - t * SHIFT),
            to: oklch(l1, c1, colour.h - t * SHIFT + SHIFT),
        }
    }

    fn at(self, t: f64) -> Oklch {
        let mix = |a: f64, b: f64| a + (b - a) * t;
        oklch(mix(self.from.l, self.to.l), mix(self.from.c, self.to.c), mix(self.from.h, self.to.h))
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

/// Words that are read: a sentence, a note, the words of an act.
const READ: Need = Need { lc: 75.0, ratio: 7.0 };
/// A note beside what is read.
const NOTE: Need = Need { lc: 60.0, ratio: 4.5 };
/// Large or heavy words: a title, a heading, the words on a filled act.
const LARGE: Need = Need { lc: 60.0, ratio: 4.5 };
/// The edge of a control, and its marks.
const EDGE: Need = Need { lc: 45.0, ratio: 3.0 };

impl Need {
    fn met(self, text: Srgb, on: &[Srgb]) -> bool {
        on.iter().all(|&g| text.apca(g) >= self.lc && text.wcag(g) >= self.ratio)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Theme {
    Light,
    Dark,
}

impl Theme {
    fn away(self, l: f64) -> f64 {
        match self {
            Theme::Light => l - 0.01,
            Theme::Dark => l + 0.01,
        }
    }
}

/// The first tone, from `start` away from the grounds, that meets `need` on every one of them.
fn readable(ramp: Ramp, start: f64, theme: Theme, need: Need, on: &[Srgb]) -> Srgb {
    let mut l = start;
    loop {
        let tone = ramp.tone(l.clamp(0.0, 1.0));
        let shown = if need.lc >= READ.lc { tone.as_text() } else { tone }.shown();
        if need.met(shown, on) || !(0.0..=1.0).contains(&l) {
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

/// What the one colour is for.
#[derive(Clone, Copy, PartialEq)]
enum Colour {
    /// It is the words of an act, a heading and the main act's ground.
    Speaks,
    /// It is the ground under what the person did, and nothing else.
    Marks,
}

#[derive(Clone, Copy, PartialEq)]
enum Titles {
    Coloured,
    Ink,
}

/// What parts one item from the next.
#[derive(Clone, Copy, PartialEq)]
enum Between {
    Dashes,
    Hairline,
}

/// How a group of items stands on the page.
#[derive(Clone, Copy, PartialEq)]
enum Group {
    Open,
    Carded,
}

struct Voice {
    family: &'static str,
    weight: u16,
    tracking: f64,
    stretch: &'static str,
    capitals: bool,
}

struct Look {
    name: &'static str,
    colour: Oklch,
    colour_is: Colour,
    titles: Titles,
    /// The light paper and the dark one, lightness and chroma; the hue is the paper's own.
    paper: Oklch,
    night: Oklch,
    title: Voice,
    heading: Voice,
    read: Voice,
    control: Voice,
    body: f64,
    ratio: f64,
    title_step: f64,
    unit: f64,
    corner: f64,
    between: Between,
    group: Group,
}

const DANGER: Oklch = Oklch { l: 0.52, c: 0.21, h: 29.0 };

fn colours(look: &Look, theme: Theme) -> Vec<(&'static str, String)> {
    let ramp = Ramp::through(look.colour);
    let paper = match theme {
        Theme::Light => look.paper,
        Theme::Dark => look.night,
    };
    let lift = |d: f64| match theme {
        Theme::Light => Oklch { l: (paper.l + d).min(1.0), c: paper.c * 0.4, ..paper },
        Theme::Dark => Oklch { l: paper.l + 1.8 * d, ..paper },
    };
    let ground = paper.shown();
    let raised = lift(if theme == Theme::Light { 0.035 } else { 0.045 }).shown();
    // What stands over the page: the light paper itself, or a dark one a little nearer.
    let sheet = match theme {
        Theme::Light => ground,
        Theme::Dark => lift(0.02).shown(),
    };
    // A quiet tone `d` away from the paper.
    let toned = |d: f64| match theme {
        Theme::Light => ramp.tone(paper.l - d).quiet(),
        Theme::Dark => ramp.tone(paper.l + 1.6 * d).quiet_dark(paper),
    };
    let grey = |d: f64| {
        let t = toned(d);
        match look.colour_is {
            Colour::Speaks if look.titles == Titles::Coloured => t,
            _ => Oklch { c: t.c * 0.15 + paper.c, h: paper.h, ..t },
        }
    };
    let fill = {
        let t = toned(if theme == Theme::Light { 0.06 } else { 0.08 });
        Oklch { c: t.c * 0.12 + 1.5 * paper.c, h: paper.h, ..t }.shown()
    };
    // What the person did: what they chose, ticked and said.
    let (chosen, on_chosen);
    let dark_ink = oklch(0.20, 0.012, look.colour.h).shown();
    match look.colour_is {
        Colour::Speaks => {
            chosen = toned(if theme == Theme::Light { 0.09 } else { 0.13 }).shown();
            on_chosen = None;
        }
        // A marker is the same marker on both papers, a little quieter at night. It moves lighter until dark ink reads
        // on it.
        Colour::Marks => {
            let mut l = if theme == Theme::Light { look.colour.l } else { look.colour.l - 0.12 };
            let c = look.colour.c * if theme == Theme::Light { 0.75 } else { 0.68 };
            chosen = loop {
                let shown = Oklch { l: l.min(1.0), c, h: look.colour.h }.shown();
                if READ.met(dark_ink, &[shown]) || l >= 1.0 {
                    break shown;
                }
                l += 0.01;
            };
            on_chosen = Some(dark_ink);
        }
    }
    // Where words of every role may stand. A marker carries dark ink alone.
    let mut all = vec![ground, sheet, raised, fill];
    if on_chosen.is_none() {
        all.push(chosen);
    }
    let neutral = Ramp { from: oklch(0.0, 0.010, paper.h), to: oklch(1.0, 0.010, paper.h) };
    let ink = readable(neutral, if theme == Theme::Light { 0.25 } else { 0.93 }, theme, READ, &all);
    let note = readable(neutral, if theme == Theme::Light { 0.52 } else { 0.68 }, theme, NOTE, &all);
    // The colour as words, from its strong tone.
    let strong = look.colour.l;
    let mirrored = match theme {
        Theme::Light => strong,
        Theme::Dark => 0.78,
    };
    let on_chosen = on_chosen.unwrap_or(ink);
    let (act, title, heading, main, on_main);
    match look.colour_is {
        Colour::Speaks => {
            act = readable(ramp, mirrored, theme, LARGE, &all);
            // The main act keeps its colour in both themes. It stands off a dark paper, and it goes darker until the
            // lightest words read on it.
            on_main = Ramp::through(look.colour).tone(0.99).quiet().shown();
            main = readable(ramp, if theme == Theme::Light { strong } else { strong.max(0.48) }, Theme::Light, LARGE, &[on_main]);
            (title, heading) = match look.titles {
                Titles::Coloured => (
                    readable(ramp, mirrored, theme, LARGE, &all),
                    readable(ramp, if theme == Theme::Light { 0.48 } else { 0.74 }, theme, LARGE, &all),
                ),
                Titles::Ink => (ink, ink),
            };
        }
        Colour::Marks => {
            act = ink;
            title = ink;
            heading = ink;
            main = ink;
            on_main = ground;
        }
    }
    let danger = Ramp::through(DANGER);
    let danger_words = readable(danger, if theme == Theme::Light { 0.52 } else { 0.72 }, theme, NOTE, &all);
    let edge = readable(
        if look.titles == Titles::Coloured { ramp } else { neutral },
        if theme == Theme::Light { 0.66 } else { 0.55 },
        theme,
        EDGE,
        &all,
    );
    let rule = grey(if look.titles == Titles::Coloured { 0.12 } else { 0.10 }).shown();
    vec![
        ("ground", ground.hex()),
        ("raised", raised.hex()),
        ("sheet", sheet.hex()),
        ("fill", fill.hex()),
        ("ink", ink.hex()),
        ("note", note.hex()),
        ("title", title.hex()),
        ("heading", heading.hex()),
        ("act", act.hex()),
        ("main", main.hex()),
        ("on-main", on_main.hex()),
        ("chosen", chosen.hex()),
        ("on-chosen", on_chosen.hex()),
        ("diamond", toned(0.05).shown().hex()),
        ("diamond-line", toned(0.20).shown().hex()),
        ("rule", rule.hex()),
        ("edge", edge.hex()),
        ("danger", danger_words.hex()),
        ("scrim", if theme == Theme::Light { format!("{}99", oklch(0.2, 0.01, paper.h).shown().hex()) } else { "#0000008c".into() }),
    ]
}

fn sizes(look: &Look) -> Vec<(String, String)> {
    let kind = Scale { base: look.body, ratio: look.ratio };
    let space = Scale { base: look.unit, ratio: 2.0 };
    let beat = Scale { base: 120.0, ratio: 1.5 };
    let mut out = Vec::new();
    let mut role = |name: &str, voice: &Voice, step: f64| {
        let size = kind.at(step);
        // The room between two lines grows by half of what the words grow by, so large words stand closer.
        let line = (size * (1.0 + 0.5 / look.ratio.powf(step))).round();
        out.push((format!("t-{name}"), format!("{} {:.4}rem / {:.3} {}", voice.weight, size / 16.0, line / size, voice.family)));
        out.push((format!("t-{name}-tracking"), format!("{}em", voice.tracking)));
        out.push((format!("t-{name}-case"), if voice.capitals { "uppercase" } else { "none" }.into()));
        out.push((format!("t-{name}-stretch"), voice.stretch.into()));
    };
    role("title", &look.title, look.title_step);
    // The title of a layer over the page, or of a talk, stands two steps below a page's own.
    role("layer", &look.title, look.title_step - 2.0);
    role("item", &Voice { weight: if look.read.family == SERIF { 500 } else { 600 }, ..look.read }, 0.5);
    role("heading", &look.heading, if look.heading.capitals { -1.0 } else { 0.0 });
    role("read", &look.read, 0.0);
    role("control", &look.control, 0.0);
    role("strong", &Voice { weight: 600, ..look.control }, 0.0);
    role("note", &look.control, -1.0);
    for (n, name) in ["near", "with", "apart", "section"].iter().enumerate() {
        out.push((format!("s-{name}"), format!("{}px", space.at(n as f64))));
    }
    for (n, name) in ["answer", "leave", "enter"].iter().enumerate() {
        out.push((format!("m-{name}"), format!("{:.0}ms", beat.at(n as f64))));
    }
    out.push(("r-control".into(), format!("{}px", look.corner)));
    out.push(("r-group".into(), format!("{}px", look.corner.min(14.0))));
    out.push(("r-sheet".into(), format!("{}px", (look.corner * 1.5).min(22.0))));
    let (image, carded) = (
        match look.between {
            Between::Dashes => "linear-gradient(90deg, transparent 2px, var(--rule) 2px 6px, transparent 6px)",
            Between::Hairline => "linear-gradient(var(--rule), var(--rule))",
        },
        look.group == Group::Carded,
    );
    for (k, v) in match (look.between, look.colour_is) {
        (Between::Dashes, _) => [
            ("between-size", "0.4em"), ("between-fill", "var(--diamond)"), ("between-line", "1px solid var(--diamond-line)"), ("between-round", "0.08em"),
            ("field-line", "inset 0 -1.5px var(--edge), inset 0 0 0 1px var(--rule)"), ("field-round", "var(--r-control)"), ("field-inset", "12px"),
        ],
        (Between::Hairline, Colour::Speaks) => [
            ("between-size", "3px"), ("between-fill", "currentcolor"), ("between-line", "0"), ("between-round", "50%"),
            ("field-line", "inset 0 0 0 1px var(--edge)"), ("field-round", "var(--r-control)"), ("field-inset", "14px"),
        ],
        (Between::Hairline, Colour::Marks) => [
            ("between-size", "3px"), ("between-fill", "currentcolor"), ("between-line", "0"), ("between-round", "0"),
            ("field-line", "inset 0 0 0 1.5px var(--edge)"), ("field-round", "var(--r-control)"), ("field-inset", "12px"),
        ],
    } {
        out.push((k.into(), v.into()));
    }
    for (k, v) in [
        ("gutter", "20px"),
        ("r-chip", if look.corner < 4.0 { "2px" } else { "999px" }), ("r-tick", if look.corner < 4.0 { "1px" } else { "6px" }),
        ("r-bubble", if look.corner < 4.0 { "4px" } else { "18px" }),
        ("focus", "var(--act)"),
        ("c-enter", "cubic-bezier(0.2, 0.9, 0.3, 1)"), ("c-leave", "cubic-bezier(0.4, 0, 1, 1)"),
        ("head-rule", if look.between == Between::Dashes { "2px" } else { "0px" }),
        ("head-gap", if look.between == Between::Dashes { "24px" } else { "32px" }),
        ("rule-over", if look.between == Between::Dashes { "-2px" } else { "0px" }),
        ("rule-height", if look.between == Between::Dashes { "2px" } else { "1px" }),
    ] {
        out.push((k.into(), v.into()));
    }
    out.push(("rule-image".into(), image.into()));
    out.push(("rule-size".into(), if look.between == Between::Dashes { "8px 100%" } else { "100% 1px" }.into()));
    out.push(("group-ground".into(), if carded { "var(--raised)" } else { "none" }.into()));
    out.push(("group-inset".into(), if carded { "16px" } else { "0px" }.into()));
    out.push(("group-pad".into(), if carded { "5px" } else { "0px" }.into()));
    out
}

fn css(look: &Look) -> String {
    let mut out = format!("/* Written by look.rs: {}. */\n:root {{\n", look.name);
    let line = |out: &mut String, k: &str, v: &str| writeln!(out, "  --{k}: {v};").unwrap();
    for (k, v) in colours(look, Theme::Light) {
        line(&mut out, k, &v);
    }
    for (k, v) in sizes(look) {
        line(&mut out, &k, &v);
    }
    out.push_str("}\n\n@media (prefers-color-scheme: dark) {\n  :root {\n");
    for (k, v) in colours(look, Theme::Dark) {
        writeln!(out, "    --{k}: {v};").unwrap();
    }
    out.push_str("  }\n}\n\n@media (prefers-reduced-motion: reduce) {\n  :root {\n    --m-answer: 0ms;\n    --m-leave: 0ms;\n    --m-enter: 0ms;\n  }\n}\n");
    out
}

const SERIF: &str = "\"Prosopon Serif\", Georgia, serif";
const SANS: &str = "\"Prosopon Sans\", system-ui, sans-serif";
const TITLES: &str = "\"Crimson Pro\", Georgia, serif";
const SYSTEM: &str = "system-ui, sans-serif";
const MONA: &str = "\"Prosopon Marker\", system-ui, sans-serif";

const fn voice(family: &'static str, weight: u16, tracking: f64) -> Voice {
    Voice { family, weight, tracking, stretch: "normal", capitals: false }
}

fn looks() -> [Look; 3] {
    [
        Look {
            name: "a",
            colour: oklch(0.335, 0.134, 14.0),
            colour_is: Colour::Speaks,
            titles: Titles::Coloured,
            paper: oklch(0.975, 0.008, 75.0),
            night: oklch(0.21, 0.007, 20.0),
            title: voice(TITLES, 600, -0.005),
            heading: Voice { capitals: true, ..voice(SANS, 600, 0.12) },
            read: voice(SERIF, 400, 0.0),
            control: voice(SANS, 400, 0.0),
            body: 17.0,
            ratio: 1.2,
            title_step: 4.0,
            unit: 4.0,
            corner: 6.0,
            between: Between::Dashes,
            group: Group::Open,
        },
        Look {
            name: "b",
            colour: oklch(0.52, 0.19, 257.0),
            colour_is: Colour::Speaks,
            titles: Titles::Ink,
            paper: oklch(0.965, 0.003, 265.0),
            night: oklch(0.16, 0.004, 265.0),
            title: voice(SYSTEM, 700, -0.02),
            heading: voice(SYSTEM, 600, 0.0),
            read: voice(SYSTEM, 400, 0.0),
            control: voice(SYSTEM, 400, 0.0),
            body: 16.0,
            ratio: 1.2,
            title_step: 3.0,
            unit: 4.0,
            corner: 12.0,
            between: Between::Hairline,
            group: Group::Carded,
        },
        Look {
            name: "c",
            colour: oklch(0.90, 0.18, 112.0),
            colour_is: Colour::Marks,
            titles: Titles::Ink,
            paper: oklch(0.985, 0.002, 110.0),
            night: oklch(0.18, 0.004, 110.0),
            title: Voice { stretch: "75%", ..voice(MONA, 800, -0.02) },
            heading: voice(MONA, 700, 0.0),
            read: voice(MONA, 400, 0.0),
            control: voice(MONA, 450, 0.0),
            body: 16.0,
            ratio: 1.25,
            title_step: 5.0,
            unit: 4.0,
            corner: 2.0,
            between: Between::Hairline,
            group: Group::Open,
        },
    ]
}

/// Every text role on every ground it may stand on.
fn holds(look: &Look, theme: Theme) -> Result<(), String> {
    let all = colours(look, theme);
    let of = |name: &str| {
        let hex = &all.iter().find(|(k, _)| *k == name).unwrap().1;
        Srgb([1, 3, 5].map(|i| f64::from(u8::from_str_radix(&hex[i..i + 2], 16).unwrap()) / 255.0))
    };
    let mut grounds = vec!["ground", "sheet", "raised", "fill"];
    if look.colour_is == Colour::Speaks {
        grounds.push("chosen");
    }
    let mut pairs: Vec<(&str, &str, Need)> = Vec::new();
    for g in grounds {
        pairs.extend([("ink", g, READ), ("note", g, NOTE), ("act", g, LARGE), ("danger", g, NOTE), ("title", g, LARGE), ("heading", g, LARGE), ("edge", g, EDGE)]);
    }
    pairs.extend([("on-main", "main", LARGE), ("on-chosen", "chosen", READ)]);
    for (text, ground, need) in pairs {
        let (t, g) = (of(text), of(ground));
        if !need.met(t, &[g]) {
            return Err(format!("{text} {} on {ground} {}: Lc {:.1}, {:.2}:1", t.hex(), g.hex(), t.apca(g), t.wcag(g)));
        }
    }
    Ok(())
}

fn main() {
    let out = std::env::args().nth(1).expect("a directory");
    let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
    let mut random = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 11) as f64 / (1_u64 << 53) as f64
    };
    let (mut tried, mut failed) = (0, 0);
    for _ in 0..4000 {
        let colour = oklch(random(), random() * 0.3, random() * 360.0);
        let there = Ramp::through(colour).at(STRONG);
        assert!((there.l - colour.l).abs() < 1e-9 && (there.h - colour.h).abs() < 1e-9);
        for look in looks() {
            let look = Look { colour, ..look };
            for theme in [Theme::Light, Theme::Dark] {
                tried += 1;
                if let Err(why) = holds(&look, theme) {
                    failed += 1;
                    if failed < 12 {
                        println!("{} {colour:?}: {why}", look.name);
                    }
                }
            }
        }
    }
    println!("{tried} palettes from 4000 random colours, {failed} with words that do not read");
    for look in looks() {
        for theme in [Theme::Light, Theme::Dark] {
            holds(&look, theme).unwrap();
        }
        std::fs::write(format!("{out}/{}.css", look.name), css(&look)).unwrap();
    }
}
