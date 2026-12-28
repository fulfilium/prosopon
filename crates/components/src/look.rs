//! The look of a page as a function: from one ramp of colour, two papers, typefaces and a few measures to every custom
//! property that `components.css` reads. The parts name roles, so another look is another [`Look`] and nothing else.
//! docs/look.md says what each role means. The rules of colour and of type are those of
//! <https://github.com/bmabsout/typst-design> (MIT, © 2026 Bassel El Mabsout), and its numbers are in `typst_design`.

use crate::motion;
use crate::typst_design::{
    BODY, FILL, HEADLINE, LEGIBILITY, LINE, MAROON, NIGHT, PALE_END, QUIETNESS, RATIO, RULE, SMALL,
    STRONG, SUBHEAD, TRACKING, TURN,
};

/// A colour in OKLCH. It has a lightness from 0 to 1, a chroma, and a hue in degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Oklch {
    l: f64,
    c: f64,
    h: f64,
}

/// `l` is from 0 to 1, and `h` in degrees.
#[must_use]
pub const fn oklch(l: f64, c: f64, h: f64) -> Oklch {
    Oklch { l, c, h }
}

/// A colour as a screen shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Srgb([u8; 3]);

impl Oklch {
    fn linear(self) -> [f64; 3] {
        let (sin, cos) = self.h.to_radians().sin_cos();
        let (a, b) = (self.c * cos, self.c * sin);
        let long = (self.l + 0.396_337_777_4 * a + 0.215_803_757_3 * b).powi(3);
        let medium = (self.l - 0.105_561_345_8 * a - 0.063_854_172_8 * b).powi(3);
        let short = (self.l - 0.089_484_177_5 * a - 1.291_485_548_0 * b).powi(3);
        [
            4.076_741_662_1 * long - 3.307_711_591_3 * medium + 0.230_969_929_2 * short,
            -1.268_438_004_6 * long + 2.609_757_401_1 * medium - 0.341_319_396_5 * short,
            -0.004_196_086_3 * long - 0.703_418_614_7 * medium + 1.707_614_701_0 * short,
        ]
    }

    /// A channel that a screen cannot show is cut off, as Typst does it.
    fn shown(self) -> Srgb {
        Srgb(self.linear().map(|x| {
            let x = x.clamp(0.0, 1.0);
            let v = if x <= 0.003_130_8 {
                12.92 * x
            } else {
                1.055 * x.powf(1.0 / 2.4) - 0.055
            };
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "`x` is clamped to 0 to 1, so this is 0 to 255"
            )]
            let byte = (v * 255.0).round() as u8;
            byte
        }))
    }

    /// The same colour with its chroma in proportion to `distance`, how far it stands from its ground.
    fn quiet(self, distance: f64) -> Oklch {
        Oklch {
            c: self.c.min(QUIETNESS * distance),
            ..self
        }
    }

    fn as_text(self) -> Oklch {
        Oklch {
            c: self.c.min(LEGIBILITY * self.l),
            ..self
        }
    }
}

impl Srgb {
    fn channels(self) -> [f64; 3] {
        self.0.map(|x| f64::from(x) / 255.0)
    }

    fn hex(self) -> String {
        let [r, g, b] = self.0;
        format!("#{r:02x}{g:02x}{b:02x}")
    }

    /// The contrast of WCAG 2, from 1 to 21.
    fn wcag(self, on: Srgb) -> f64 {
        let y = |colour: Srgb| {
            let [r, g, b] = colour.channels().map(|x| {
                if x <= 0.040_45 {
                    x / 12.92
                } else {
                    ((x + 0.055) / 1.055).powf(2.4)
                }
            });
            0.2126 * r + 0.7152 * g + 0.0722 * b + 0.05
        };
        let (a, b) = (y(self), y(on));
        a.max(b) / a.min(b)
    }

    /// The contrast of APCA 0.0.98G, without its sign.
    fn apca(self, on: Srgb) -> f64 {
        let y = |colour: Srgb| {
            let [r, g, b] = colour.channels().map(|x| x.powf(2.4));
            let y = 0.212_672_9 * r + 0.715_152_2 * g + 0.072_175_0 * b;
            y + (0.022 - y).max(0.0).powf(1.414)
        };
        let (text, ground) = (y(self), y(on));
        let raw = if (text - ground).abs() < 0.0005 {
            0.0
        } else if ground > text {
            (ground.powf(0.56) - text.powf(0.57)) * 1.14
        } else {
            (text.powf(0.62) - ground.powf(0.65)) * 1.14
        };
        if raw < 0.1 {
            0.0
        } else {
            (raw - 0.027) * 100.0
        }
    }
}

/// A path of tones from dark to light.
#[derive(Clone, Copy, Debug)]
pub struct Ramp {
    from: Oklch,
    to: Oklch,
}

impl Ramp {
    /// The straight line from a dark end to a light one.
    pub(crate) const fn between(from: Oklch, to: Oklch) -> Ramp {
        assert!(from.l <= to.l && from.c >= 0.0 && to.c >= 0.0);
        Ramp { from, to }
    }

    /// The ramp whose strong tone is `colour`. That tone stands 30% of the way. The ramp goes on to white, or comes from
    /// black when the colour is darker than 0.30.
    #[must_use]
    pub const fn through(colour: Oklch) -> Ramp {
        let (dark, light) = if colour.l >= STRONG {
            ((colour.l - STRONG) / (1.0 - STRONG), 1.0)
        } else {
            (0.0, colour.l / STRONG)
        };
        // A near grey whose light end had more chroma would need less than none at its dark end. `max` takes away the
        // rounding of that subtraction.
        let pale = PALE_END.min(colour.c / STRONG);
        Ramp::between(
            oklch(
                dark,
                ((colour.c - STRONG * pale) / (1.0 - STRONG)).max(0.0),
                colour.h - STRONG * TURN,
            ),
            oklch(light, pale, colour.h + (1.0 - STRONG) * TURN),
        )
    }

    /// The near greys that go with a paper.
    fn grey(paper: Oklch) -> Ramp {
        Ramp::between(oklch(0.0, 0.010, paper.h), oklch(1.0, 0.010, paper.h))
    }

    fn at(self, t: f64) -> Oklch {
        let mix = |a: f64, b: f64| a + (b - a) * t;
        oklch(
            mix(self.from.l, self.to.l),
            mix(self.from.c, self.to.c),
            mix(self.from.h, self.to.h),
        )
    }

    /// The tone at lightness `l`. Beyond its ends the ramp goes on to black and to white. The ramps through black and
    /// through white have one lightness, so there `l` is also the place on the ramp.
    fn tone(self, l: f64) -> Oklch {
        let t = if self.from.l < self.to.l {
            ((l - self.from.l) / (self.to.l - self.from.l)).clamp(0.0, 1.0)
        } else {
            l
        };
        Oklch { l, ..self.at(t) }
    }

    /// The colour that a ramp [`through`](Ramp::through) it was given.
    fn strong(self) -> Oklch {
        self.at(STRONG)
    }

    /// The tone of a mark at `t`. By day it is as far from white as the ramp is there, and no farther than `1 - t`, because
    /// a ramp through a dark colour ends before white. By night it is [`NIGHT`] times `1 - t` above a paper of lightness
    /// `paper`.
    fn quiet(self, t: f64, theme: Theme, paper: f64) -> Oklch {
        let tone = self.at(t);
        match theme {
            Theme::Light => {
                let l = tone.l.max(t);
                Oklch { l, ..tone }.quiet(1.0 - l)
            }
            Theme::Dark => {
                let above = NIGHT * (1.0 - t);
                Oklch {
                    l: paper + above,
                    ..tone
                }
                .quiet(above)
            }
        }
    }
}

/// The least contrast of words on their ground, by APCA and by WCAG 2.
#[derive(Clone, Copy)]
pub(crate) struct Need {
    pub(crate) lc: f64,
    pub(crate) ratio: f64,
}

/// How far a thing that is not words stands off its page (WCAG 2, 1.4.11).
const STANDS: f64 = 3.0;

impl Need {
    fn met(self, words: Srgb, on: Srgb) -> bool {
        words.apca(on) >= self.lc && words.wcag(on) >= self.ratio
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
    tones: [Srgb; 2],
}

impl Reads {
    fn met(self, words: Srgb, on: &Grounds) -> bool {
        on.papers.iter().all(|&g| self.paper.met(words, g))
            && on.tones.iter().all(|&g| self.tone.met(words, g))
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
}

/// The first tone, from `start` away from the grounds, that reads on every one of them. The limits of [`Day`] and
/// [`Night`] are where the walk still finds one. A tone that the walk makes for body text has less chroma; `start` keeps
/// its own.
fn readable(ramp: Ramp, start: f64, theme: Theme, reads: Reads, on: &Grounds) -> Srgb {
    let chosen = ramp.tone(start).shown();
    if reads.met(chosen, on) {
        return chosen;
    }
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
        l += theme.pick(-0.01, 0.01);
    }
}

/// How much darker the main act gets under a finger.
const HELD: f64 = 0.07;

/// The lightness of the main act. From the strong tone it goes darker until `words` read on it, and then lighter until
/// it stands off every paper.
fn stands(ramp: Ramp, start: f64, words: Srgb, papers: [Srgb; 3]) -> f64 {
    let mut l = start;
    while l > 0.0 && !SUBHEAD.met(words, ramp.tone(l).shown()) {
        l -= 0.01;
    }
    while l < 1.0
        && !papers
            .iter()
            .all(|&g| ramp.tone(l).shown().wcag(g) >= STANDS)
    {
        l += 0.005;
    }
    l
}

/// A paper light enough for ink. One that is not fails to compile where a look is a `const`.
#[derive(Clone, Copy, Debug)]
pub struct Day(Oklch);

/// A paper dark enough for light words. One that is not fails to compile where a look is a `const`.
#[derive(Clone, Copy, Debug)]
pub struct Night(Oklch);

/// More chroma than this and a paper is a colour.
const PALE: f64 = 0.02;

impl Day {
    const DARKEST: f64 = 0.955;

    /// The paper of lightness 0.955 to 1 and chroma 0 to 0.02.
    #[must_use]
    pub const fn paper(l: f64, c: f64, h: f64) -> Day {
        assert!(l >= Day::DARKEST && l <= 1.0 && c >= 0.0 && c <= PALE);
        Day(oklch(l, c, h))
    }
}

impl Night {
    const LIGHTEST: f64 = 0.21;

    /// The paper of lightness 0 to 0.21 and chroma 0 to 0.02.
    #[must_use]
    pub const fn paper(l: f64, c: f64, h: f64) -> Night {
        assert!(l >= 0.0 && l <= Night::LIGHTEST && c >= 0.0 && c <= PALE);
        Night(oklch(l, c, h))
    }
}

/// Whether section titles and rules take the ramp. If not, the acts alone have it. A page's own title is ink.
#[derive(Clone, Copy, Debug)]
pub enum Titles {
    Coloured,
    Ink,
}

#[derive(Clone, Copy, Debug)]
pub enum Case {
    AsWritten,
    /// Capitals are taller than small letters, so they stand one step lower on the scale.
    Capitals,
    /// Small capitals are lower than the tall letters beside them, so they stand half a step higher. Figures are old-style.
    SmallCapitals,
}

/// A typeface that the page serves. The file stands beside `tokens.css`, which names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Face {
    pub name: &'static str,
    pub file: &'static str,
    /// The lightest and the heaviest weight that the file holds.
    pub weights: (u16, u16),
    /// The CSS `font-family` of a visit that the file comes too late for.
    pub without: &'static str,
}

#[derive(Clone, Copy, Debug)]
pub enum Family {
    /// What the device has, as a CSS `font-family`.
    Device(&'static str),
    Served(Face),
}

/// A typeface and its weight.
#[derive(Clone, Copy, Debug)]
pub struct Voice {
    family: Family,
    weight: u16,
}

impl Voice {
    /// `family` at `weight`. A weight that the file of a served face lacks fails to compile where a look is a `const`.
    #[must_use]
    pub const fn new(family: Family, weight: u16) -> Voice {
        if let Family::Served(face) = family {
            assert!(face.weights.0 <= weight && weight <= face.weights.1);
        }
        Voice { family, weight }
    }

    fn css(self) -> String {
        match self.family {
            Family::Device(family) => family.to_owned(),
            Family::Served(Face { name, without, .. }) => format!("\"{name}\", {without}"),
        }
    }
}

/// A voice, and how its letters stand.
#[derive(Clone, Copy, Debug)]
pub struct Lettered {
    pub voice: Voice,
    /// The space added after each letter, in em.
    pub tracking: f64,
    pub case: Case,
}

/// What parts two facts of a run, and two rows of a list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Between {
    DashesAndDiamonds,
    HairlinesAndDots,
}

/// How a list of rows stands on its page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    /// On the page itself, its words where the page's words are.
    Open,
    /// On a raised ground of its own, its words inside it.
    Raised,
}

/// Where what is said of an item stands, from its title: level with it, or in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hang {
    Level,
    In,
}

/// The sizes of type. A title that is not larger than its text fails to compile where a look is a `const`.
#[derive(Clone, Copy, Debug)]
pub struct Sizes {
    body: f64,
    ratio: f64,
    item: f64,
    title: f64,
}

impl Sizes {
    /// Words to read are `body` px (14 to 22) at the browser's own setting, each step of type is `ratio` (1.1 to 1.5) times
    /// the one before. The title of an item stands `item` steps (0 to 1) above its text, and a page's `title` steps (3 to 5).
    #[must_use]
    pub const fn new(body: f64, ratio: f64, item: f64, title: f64) -> Sizes {
        assert!(body >= 14.0 && body <= 22.0);
        assert!(ratio >= 1.1 && ratio <= 1.5);
        assert!(item >= 0.0 && item <= 1.0);
        assert!(title >= 3.0 && title <= 5.0);
        Sizes {
            body,
            ratio,
            item,
            title,
        }
    }
}

/// The space between things that are one thing. Each looser bond has twice the space of the one before.
#[derive(Clone, Copy, Debug)]
pub struct Unit(f64);

impl Unit {
    /// The unit of 2 to 8 px.
    #[must_use]
    pub const fn px(px: f64) -> Unit {
        assert!(px >= 2.0 && px <= 8.0);
        Unit(px)
    }
}

/// Everything that is chosen. The rest is derived, by [`tokens_css`].
#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub ramp: Ramp,
    pub titles: Titles,
    pub day: Day,
    pub night: Night,
    pub title: Lettered,
    /// The words over a group.
    pub heading: Lettered,
    /// A date or a time.
    pub when: Lettered,
    /// The title of one item in a list.
    pub item: Voice,
    pub hang: Hang,
    /// Words to read.
    pub read: Voice,
    /// Words to press, and the notes beside them.
    pub control: Voice,
    pub sizes: Sizes,
    pub unit: Unit,
    /// The corner of a control, in px.
    pub corner: u8,
    pub between: Between,
    pub group: Group,
}

const SYSTEM: Family = Family::Device("system-ui, sans-serif");
const CRIMSON: Family = Family::Served(Face {
    name: "Crimson Pro",
    file: "crimson-pro.woff2",
    weights: (600, 600),
    without: "Georgia, serif",
});
const SERIF: Family = Family::Served(Face {
    name: "Prosopon Serif",
    file: "prosopon-serif.woff2",
    weights: (400, 700),
    without: "Georgia, serif",
});
const SANS: Family = Family::Served(Face {
    name: "Prosopon Sans",
    file: "prosopon-sans.woff2",
    weights: (400, 600),
    without: "system-ui, sans-serif",
});

/// Calm, in the device's own typeface. It is the look of `tokens.css`.
pub const PLAIN: Look = Look {
    ramp: Ramp::through(oklch(0.52, 0.19, 257.0)),
    titles: Titles::Ink,
    day: Day::paper(0.965, 0.003, 265.0),
    night: Night::paper(0.16, 0.004, 265.0),
    title: Lettered {
        voice: Voice::new(SYSTEM, 700),
        tracking: -0.02,
        case: Case::AsWritten,
    },
    heading: Lettered {
        voice: Voice::new(SYSTEM, 600),
        tracking: 0.0,
        case: Case::AsWritten,
    },
    when: Lettered {
        voice: Voice::new(SYSTEM, 400),
        tracking: 0.0,
        case: Case::AsWritten,
    },
    item: Voice::new(SYSTEM, 600),
    hang: Hang::Level,
    read: Voice::new(SYSTEM, 400),
    control: Voice::new(SYSTEM, 400),
    sizes: Sizes::new(16.0, RATIO, 0.5, 3.0),
    unit: Unit::px(4.0),
    corner: 12,
    between: Between::HairlinesAndDots,
    group: Group::Raised,
};

/// Warm paper, maroon, and a serif to read. It is the look of `web/looks/warm/`, with its three typefaces.
pub const WARM: Look = Look {
    ramp: MAROON,
    titles: Titles::Coloured,
    day: Day::paper(0.975, 0.008, 75.0),
    night: Night::paper(0.21, 0.007, 20.0),
    title: Lettered {
        voice: Voice::new(CRIMSON, 600),
        tracking: -0.005,
        case: Case::AsWritten,
    },
    heading: Lettered {
        voice: Voice::new(SANS, 600),
        tracking: TRACKING,
        case: Case::Capitals,
    },
    when: Lettered {
        voice: Voice::new(SERIF, 400),
        tracking: 0.02, // `.when` in the `page.css` of resume_typst
        case: Case::SmallCapitals,
    },
    item: Voice::new(SERIF, 700), // `h3, h4` in the `page.css` of resume_typst
    hang: Hang::In,
    read: Voice::new(SERIF, 400),
    control: Voice::new(SANS, 400),
    sizes: Sizes::new(17.0, RATIO, 0.0, 4.0),
    unit: Unit::px(4.0),
    corner: 6,
    between: Between::DashesAndDiamonds,
    group: Group::Open,
};

const DANGER: Oklch = oklch(0.52, 0.21, 29.0);

/// Every role that is a colour.
struct Palette {
    ground: Srgb,
    raised: Srgb,
    sheet: Srgb,
    fill: Srgb,
    chosen: Srgb,
    ink: Srgb,
    note: Srgb,
    heading: Srgb,
    act: Srgb,
    main: Srgb,
    /// The main act under a finger.
    main_held: Srgb,
    on_main: Srgb,
    rule: Srgb,
    /// The mark between two facts, and its edge.
    mark: Srgb,
    mark_edge: Srgb,
    edge: Srgb,
    danger: Srgb,
    scrim: Srgb,
}

fn palette(look: &Look, theme: Theme) -> Palette {
    let ramp = look.ramp;
    let strong = ramp.strong().l;
    let paper = theme.pick(look.day.0, look.night.0);
    let grey = Ramp::grey(paper);
    let lighter = |by: f64| Oklch {
        l: (paper.l + by).min(1.0),
        ..paper
    };
    let ground = paper.shown();
    // The scrim parts a light sheet from its page; a dark one also stands a little nearer.
    let sheet = lighter(theme.pick(0.0, 0.036)).shown();
    let raised = Oklch {
        c: paper.c * theme.pick(0.4, 1.0),
        ..lighter(theme.pick(0.035, 0.07))
    }
    .shown();
    // A tone `d` away from the paper, and the same almost grey.
    let toned = |d: f64| match theme {
        Theme::Light => ramp.tone(paper.l - d).quiet(1.0 - paper.l + d),
        Theme::Dark => ramp.tone(paper.l + NIGHT * d).quiet(NIGHT * d),
    };
    let mark_at = |t: f64| ramp.quiet(t, theme, paper.l).shown();
    let greyed = |d: f64, colour: f64, own: f64| {
        let tone = toned(d);
        Oklch {
            c: tone.c * colour + paper.c * own,
            h: paper.h,
            ..tone
        }
        .shown()
    };
    let fill = greyed(theme.pick(0.06, 0.08), 0.12, 1.5);
    let chosen = toned(theme.pick(0.09, 0.13)).shown();
    let on = Grounds {
        papers: [ground, sheet, raised],
        tones: [fill, chosen],
    };

    let ink = readable(grey, theme.pick(0.25, 0.93), theme, INK, &on);
    let act = readable(ramp, theme.pick(strong, 0.78), theme, ACT, &on);
    let edge = readable(grey, theme.pick(0.66, 0.55), theme, EDGE, &on);
    let (heading, rule) = match look.titles {
        Titles::Coloured => (
            readable(ramp, theme.pick(strong, 0.74), theme, NOTE, &on),
            mark_at(RULE),
        ),
        Titles::Ink => (ink, greyed(0.10, 0.15, 1.0)),
    };
    let note = readable(grey, theme.pick(0.52, 0.68), theme, NOTE, &on);
    let (mark, mark_edge) = match look.between {
        Between::DashesAndDiamonds => (mark_at(FILL), mark_at(LINE)),
        Between::HairlinesAndDots => (note, note),
    };
    let on_main = ramp.tone(0.99).quiet(0.01).shown();
    let main = stands(ramp, strong, on_main, on.papers);
    Palette {
        ground,
        raised,
        sheet,
        fill,
        chosen,
        ink,
        note,
        heading,
        act,
        main: ramp.tone(main).shown(),
        main_held: ramp.tone((main - HELD).max(0.0)).shown(),
        on_main,
        rule,
        mark,
        mark_edge,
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

/// Sizes that grow by one ratio.
#[derive(Clone, Copy)]
struct Scale {
    base: f64,
    ratio: f64,
}

impl Scale {
    fn at(self, step: f64) -> f64 {
        self.base * self.ratio.powf(step)
    }
}

/// How closely two things belong together, from the closest.
const SPACES: [(&str, f64); 4] = [
    ("near", 0.0),
    ("with", 1.0),
    ("apart", 2.0),
    ("section", 3.0),
];

impl Look {
    fn type_scale(&self) -> Scale {
        Scale {
            base: self.sizes.body,
            ratio: self.sizes.ratio,
        }
    }

    fn space_scale(&self) -> Scale {
        Scale {
            base: self.unit.0,
            ratio: 2.0,
        }
    }

    /// The height of a line: its words, and half of the body size before the next.
    fn leading(&self, size: f64) -> f64 {
        size + 0.5 * self.sizes.body
    }
}

type Token = (String, String);

/// Where the small type stands on the scale.
const NOTE_STEP: f64 = -1.0;

fn colours(look: &Look, theme: Theme) -> Vec<Token> {
    let p = palette(look, theme);
    let mut out: Vec<Token> = [
        ("ground", p.ground),
        ("raised", p.raised),
        ("sheet", p.sheet),
        ("fill", p.fill),
        ("chosen", p.chosen),
        ("ink", p.ink),
        ("note", p.note),
        ("heading", p.heading),
        ("act", p.act),
        ("main", p.main),
        ("main-held", p.main_held),
        ("on-main", p.on_main),
        ("rule", p.rule),
        ("mark", p.mark),
        ("mark-edge", p.mark_edge),
        ("edge", p.edge),
        ("danger", p.danger),
    ]
    .map(|(name, colour)| (name.to_owned(), colour.hex()))
    .into();
    let through = theme.pick("99", "8c");
    out.push(("scrim".to_owned(), format!("{}{through}", p.scrim.hex())));
    out
}

fn measures(look: &Look) -> Vec<Token> {
    let font = |name: &str, voice: Voice, step: f64| -> Token {
        let size = look.type_scale().at(step);
        (
            format!("t-{name}"),
            format!(
                "{} {:.4}rem / {:.3} {}",
                voice.weight,
                size / 16.0,
                look.leading(size) / size,
                voice.css()
            ),
        )
    };
    let lettered = |name: &str, letters: Lettered, step: f64| -> [Token; 4] {
        let (step, case, variant) = match letters.case {
            Case::AsWritten => (step, "none", "normal"),
            Case::Capitals => (step - 1.0, "uppercase", "normal"),
            Case::SmallCapitals => (step + 0.5, "none", "all-small-caps oldstyle-nums"),
        };
        [
            font(name, letters.voice, step),
            (
                format!("t-{name}-tracking"),
                format!("{}em", letters.tracking),
            ),
            (format!("t-{name}-case"), case.to_owned()),
            (format!("t-{name}-variant"), variant.to_owned()),
        ]
    };
    let mut out: Vec<Token> = Vec::new();
    out.extend(lettered("title", look.title, look.sizes.title));
    // The title of a layer over the page.
    out.extend(lettered("layer", look.title, look.sizes.title - 2.0));
    out.extend(lettered("heading", look.heading, 0.0));
    out.extend(lettered("when", look.when, NOTE_STEP));
    out.extend([
        font("item", look.item, look.sizes.item),
        font("read", look.read, 0.0),
        font("control", look.control, 0.0),
        font(
            "strong",
            Voice {
                weight: 600,
                ..look.control
            },
            0.0,
        ),
        font("note", look.control, NOTE_STEP),
        font(
            "code",
            Voice::new(Family::Device("ui-monospace, monospace"), 400),
            -1.0,
        ),
    ]);
    out.extend(SPACES.map(|(name, step)| {
        (
            format!("s-{name}"),
            format!("{}px", look.space_scale().at(step)),
        )
    }));
    let hang = match look.hang {
        Hang::Level => "0px",
        Hang::In => "calc(var(--s-near) + var(--s-with))",
    };
    out.push(("hang".to_owned(), hang.to_owned()));
    out.push(("r-control".to_owned(), format!("{}px", look.corner)));
    out.push((
        "r-sheet".to_owned(),
        format!("{}px", f64::from(look.corner) * 1.5),
    ));
    let named = |(name, value): (&str, &str)| (name.to_owned(), value.to_owned());
    out.extend(between(look.between).map(named));
    out.extend(group(look.group).map(named));
    out
}

/// The size and corner of the mark between two facts, and the rule between two rows: its picture, how often that repeats,
/// its height, and how far it reaches past the words, so that a row of dashes begins and ends with a whole one.
fn between(between: Between) -> [(&'static str, &'static str); 6] {
    match between {
        Between::DashesAndDiamonds => [
            ("mark-size", "0.5em"),
            ("mark-corner", "0.1em"),
            (
                "rule-drawn",
                "linear-gradient(90deg, transparent 2px, var(--rule) 2px 6px, transparent 6px)",
            ),
            ("rule-repeat", "8px 100%"),
            ("rule-height", "2px"),
            ("rule-past", "2px"),
        ],
        Between::HairlinesAndDots => [
            ("mark-size", "0.24em"),
            ("mark-corner", "50%"),
            ("rule-drawn", "linear-gradient(var(--rule), var(--rule))"),
            ("rule-repeat", "100% 100%"),
            ("rule-height", "1px"),
            ("rule-past", "0px"),
        ],
    }
}

/// The ground of a list, how far its words stand in from its edge, and the rule that parts a head from lists that have no
/// ground of their own.
fn group(group: Group) -> [(&'static str, &'static str); 4] {
    match group {
        Group::Open => [
            ("group", "none"),
            ("group-inset", "0px"),
            ("head-rule", "2px"),
            ("head-gap", "var(--s-apart)"),
        ],
        Group::Raised => [
            ("group", "var(--raised)"),
            ("group-inset", "var(--s-apart)"),
            ("head-rule", "0px"),
            ("head-gap", "0px"),
        ],
    }
}

/// What no look chooses: the room between the screen's edge and the words, a round end, the height of a thumb, the order of the layers, and how what comes slows down and what goes speeds up.
const FIXED: [(&str, &str); 9] = [
    ("c-enter", "cubic-bezier(0.2, 0.8, 0.2, 1)"),
    ("c-leave", "cubic-bezier(0.4, 0, 1, 1)"),
    ("gutter", "20px"),
    ("r-bubble", "18px"),
    ("r-round", "999px"),
    ("tap", "44px"),
    ("z-foot", "90"),
    ("z-sheet", "100"),
    ("z-toast", "110"),
];

fn block(head: &str, lines: impl IntoIterator<Item = String>) -> String {
    let body: Vec<String> = lines.into_iter().collect();
    format!("{head} {{\n  {}\n}}\n", body.join("\n  "))
}

fn declare(head: &str, tokens: impl IntoIterator<Item = Token>) -> String {
    let line = |(name, value)| format!("--{name}: {value};");
    block(head, tokens.into_iter().map(line))
}

fn within(query: &str, inner: &str) -> String {
    block(
        &format!("@media ({query})"),
        inner.lines().map(str::to_owned),
    )
}

/// The served faces of a look, each once. A face that comes late waits for the next visit, so no words move on the page.
fn faces(look: &Look) -> String {
    let voices = [
        look.title.voice,
        look.heading.voice,
        look.when.voice,
        look.item,
        look.read,
        look.control,
    ];
    let mut faces: Vec<Face> = Vec::new();
    for voice in voices {
        match voice.family {
            Family::Served(face) if !faces.contains(&face) => faces.push(face),
            Family::Served(_) | Family::Device(_) => {}
        }
    }
    let rule = |face: Face| {
        let (light, heavy) = face.weights;
        block(
            "@font-face",
            [
                format!("font-family: \"{}\";", face.name),
                format!("font-weight: {light} {heavy};"),
                "font-display: optional;".to_owned(),
                format!("src: url(\"{}\") format(\"woff2\");", face.file),
            ],
        )
    };
    faces.into_iter().map(|face| rule(face) + "\n").collect()
}

/// The custom properties that `components.css` reads. They are the look's served faces, the look by day and by night, and
/// the durations of [`motion`], which are 0 under reduced motion.
///
/// The look follows the system. `data-theme="light"` or `data-theme="dark"` on the root element makes it that theme,
/// with the browser's own controls and scrollbars (`color-scheme`); any other value is as none. A page that has colours
/// of its own for both themes writes each pair with `light-dark()`, which follows the same choice, except a colour that
/// a canvas draws (`canvas.ts` reads a colour as its text): that one takes these rules' selectors.
#[must_use]
pub fn tokens_css(look: &Look) -> String {
    let times = |ms: fn(&motion::Token) -> u32| {
        motion::ALL.map(|t| {
            (
                t.name.trim_start_matches("--").to_owned(),
                format!("{}ms", ms(&t)),
            )
        })
    };
    let fixed = FIXED.map(|(name, value)| (name.to_owned(), value.to_owned()));
    let day = colours(look, Theme::Light)
        .into_iter()
        .chain(measures(look))
        .chain(fixed)
        .chain(times(|t| t.ms));
    let night = |root| declare(root, colours(look, Theme::Dark));
    let scheme = |root, is| block(root, [format!("color-scheme: {is};")]);
    [
        "/* Written from `components::look`; do not edit. A page links this file before `components.css`. */\n".to_owned(),
        faces(look) + &declare(":root", day),
        // `:where` keeps these as weak as `:root`, so a page's own rules after them still hold.
        within(
            "prefers-color-scheme: dark",
            &night(r#":root:where(:not([data-theme="light"]))"#),
        ),
        night(r#":root:where([data-theme="dark"])"#),
        scheme(":where(:root)", "light dark"),
        scheme(r#":where(:root[data-theme="light"])"#, "light"),
        scheme(r#":where(:root[data-theme="dark"])"#, "dark"),
        within(
            "prefers-reduced-motion: reduce",
            &declare(":root", times(motion::Token::reduced_ms)),
        ),
    ]
    .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::typst_design::{PAPER_DARK, TONES};
    use proptest::prelude::*;

    fn colour() -> impl Strategy<Value = Oklch> {
        // Black and white are the two ends, which a range of floats all but never gives.
        let lightness = prop_oneof![1 => Just(0.0), 1 => Just(1.0), 8 => 0.0..=1.0];
        (lightness, 0.0..0.3, 0.0..360.0).prop_map(|(l, c, h)| oklch(l, c, h))
    }

    fn look() -> impl Strategy<Value = Look> {
        let day = (Day::DARKEST..=1.0, 0.0..=PALE, 0.0..360.0);
        let night = (0.0..=Night::LIGHTEST, 0.0..=PALE, 0.0..360.0);
        let measures = (14.0..=22.0, 1.1..=1.5, 0.0..=1.0, 3.0..=5.0, 2.0..=8.0);
        let titles = prop_oneof![Just(Titles::Coloured), Just(Titles::Ink)];
        (colour(), titles, day, night, measures).prop_map(
            |(colour, titles, day, night, (body, ratio, item, title, unit))| Look {
                ramp: Ramp::through(colour),
                titles,
                day: Day::paper(day.0, day.1, day.2),
                night: Night::paper(night.0, night.1, night.2),
                sizes: Sizes::new(body, ratio, item, title),
                unit: Unit::px(unit),
                ..PLAIN
            },
        )
    }

    /// Words of every role read on every ground where they may stand, and the main act stands off every paper.
    fn reads(look: &Look, theme: Theme) {
        let p = palette(look, theme);
        for (role, words, reads) in [
            ("ink", p.ink, INK),
            ("note", p.note, NOTE),
            ("danger", p.danger, NOTE),
            ("heading", p.heading, NOTE),
            ("act", p.act, ACT),
            ("edge", p.edge, EDGE),
        ] {
            for (need, ground) in [
                (reads.paper, p.ground),
                (reads.paper, p.sheet),
                (reads.paper, p.raised),
                (reads.tone, p.fill),
                (reads.tone, p.chosen),
            ] {
                assert!(
                    need.met(words, ground),
                    "{role} {} on {} {theme:?} {look:?}",
                    words.hex(),
                    ground.hex()
                );
            }
        }
        for (role, words, ground) in [
            ("on-main on main", p.on_main, p.main),
            ("on-main on main-held", p.on_main, p.main_held),
            ("ground on ink", p.ground, p.ink),
        ] {
            assert!(SUBHEAD.met(words, ground), "{role} {theme:?} {look:?}");
        }
        for paper in [p.ground, p.sheet, p.raised] {
            assert!(p.main.wcag(paper) >= STANDS, "main {theme:?} {look:?}");
        }
    }

    #[test]
    fn the_two_looks_read() {
        for look in [PLAIN, WARM] {
            reads(&look, Theme::Light);
            reads(&look, Theme::Dark);
        }
    }

    /// The published values of both measures: <https://github.com/Myndex/apca-w3> for APCA.
    #[test]
    fn contrast_is_the_published_measure() {
        let (white, grey, black) = (Srgb([255; 3]), Srgb([0x88; 3]), Srgb([0; 3]));
        let (dark, light) = (Srgb([0x11, 0x22, 0x33]), Srgb([0xdd, 0xee, 0xff]));
        for (words, ground, lc) in [
            (grey, white, 63.056),
            (white, grey, 68.541),
            (black, white, 106.040),
            (black, Srgb([0xaa; 3]), 58.146),
            (Srgb([0xaa; 3]), black, 56.241),
            (dark, light, 91.668),
            (light, dark, 93.067),
        ] {
            assert!(
                (words.apca(ground) - lc).abs() < 0.01,
                "{}",
                words.apca(ground)
            );
        }
        assert!((black.wcag(white) - 21.0).abs() < 1e-9);
    }

    /// Every tone that typst-design has too is the colour that Typst shows, whether a screen has the tone or not.
    #[test]
    fn the_shared_tones_are_those_of_typst_design() {
        for tones in TONES {
            let quiet = |theme| {
                [FILL, RULE, LINE].map(|t| tones.ramp.quiet(t, theme, PAPER_DARK).shown().hex())
            };
            assert_eq!(tones.ramp.strong().shown().hex(), tones.strong);
            assert_eq!(quiet(Theme::Light), tones.day);
            assert_eq!(quiet(Theme::Dark), tones.night);
        }
    }

    proptest! {
        // The colours that a paper just outside its limits leaves unreadable are few, so 256 looks can miss them.
        #![proptest_config(ProptestConfig::with_cases(4096))]
        #[test]
        fn any_look_reads(look in look()) {
            reads(&look, Theme::Light);
            reads(&look, Theme::Dark);
        }
    }

    proptest! {
        /// The ramp through a colour gives that colour back, and never goes darker.
        #[test]
        fn a_ramp_goes_through_its_colour(colour in colour()) {
            let ramp = Ramp::through(colour);
            let there = ramp.strong();
            let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
            prop_assert!(near(there.l, colour.l) && near(there.c, colour.c) && near(there.h, colour.h));
            prop_assert!(ramp.from.l <= ramp.to.l && ramp.from.c >= 0.0);
        }

        /// Things that belong together stand nearer than things that do not.
        #[test]
        fn spaces_rise(look in look()) {
            let space = SPACES.map(|(_, step)| look.space_scale().at(step));
            prop_assert!(space.is_sorted_by(|a, b| a < b));
        }

        /// Two steps are one step of their sum. A line is longer than its words, and larger words stand closer.
        #[test]
        fn type_scales(look in look(), m in -2.0..6.0, n in -2.0..6.0) {
            let scale = look.type_scale();
            prop_assert!((scale.at(m + n) * scale.base / (scale.at(m) * scale.at(n)) - 1.0).abs() < 1e-9);
            let (small, large) = (scale.at(m.min(n)), scale.at(m.max(n) + 0.5));
            prop_assert!(small < large && look.leading(small) > small);
            prop_assert!(look.leading(large) / large < look.leading(small) / small);
        }
    }
}
