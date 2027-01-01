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

/// A colour as a screen shows it: red, green, blue, and how much of what is under it shows through.
/// `Display` writes it as CSS and Typst read it, `#rrggbb`, with the fourth pair only where something shows through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Colour([u8; 4]);

impl Colour {
    /// `0xrrggbbaa`, as a scene's fill has it.
    #[must_use]
    pub const fn rgba(self) -> u32 {
        u32::from_be_bytes(self.0)
    }
}

impl std::fmt::Display for Colour {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let [red, green, blue, alpha] = self.0;
        write!(f, "#{red:02x}{green:02x}{blue:02x}")?;
        if alpha == u8::MAX {
            Ok(())
        } else {
            write!(f, "{alpha:02x}")
        }
    }
}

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
    fn shown(self) -> Colour {
        let [r, g, b] = self.linear().map(|x| {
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
        });
        Colour([r, g, b, u8::MAX])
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

impl Colour {
    /// The contrasts below are those of colours that nothing shows through.
    fn channels(self) -> [f64; 3] {
        let [r, g, b, _] = self.0;
        [r, g, b].map(|x| f64::from(x) / 255.0)
    }

    /// The contrast of WCAG 2, from 1 to 21.
    fn wcag(self, on: Colour) -> f64 {
        let y = |colour: Colour| {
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
    fn apca(self, on: Colour) -> f64 {
        let y = |colour: Colour| {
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
    fn met(self, words: Colour, on: Colour) -> bool {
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
    papers: [Colour; 3],
    tones: [Colour; 2],
}

impl Reads {
    fn met(self, words: Colour, on: &Grounds) -> bool {
        on.papers.iter().all(|&g| self.paper.met(words, g))
            && on.tones.iter().all(|&g| self.tone.met(words, g))
    }
}

/// Day or night.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Theme {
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
fn readable(ramp: Ramp, start: f64, theme: Theme, reads: Reads, on: &Grounds) -> Colour {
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
const PRESSED: f64 = 0.07;

/// The lightness of the main act. From the strong tone it goes darker until `words` read on it, and then lighter until
/// it stands off every paper.
fn stands(ramp: Ramp, start: f64, words: Colour, papers: [Colour; 3]) -> f64 {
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

/// Whether section titles and rules take the ramp, or the acts alone.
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

/// The marks of a look: its rule, and what parts two facts of a run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Marks {
    /// A row of capsules under the title of a section, and space between two rows of a list.
    CapsulesAndDiamonds,
    /// A hairline between two rows of a list.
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

/// How far in the words under an item's title stand.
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
    pub marks: Marks,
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
    marks: Marks::HairlinesAndDots,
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
    marks: Marks::CapsulesAndDiamonds,
    group: Group::Open,
};

const DANGER: Oklch = oklch(0.52, 0.21, 29.0);

/// A fixed hue and chroma, whose lightness is found against the grounds of a look. From the tone that only just stands
/// off them it goes `depth`, from 0 to 1, of the way to the far end of its theme.
struct Fixed {
    hue: f64,
    chroma: f64,
    depth: f64,
}

/// The colour of a thing that held. It is a blue teal and not a green, so that an eye that sees red and green alike parts
/// it from [`DANGER`].
const HELD: Fixed = Fixed {
    hue: 200.0,
    chroma: 0.2,
    depth: 0.24,
};

/// How many kinds of thing a look tells apart.
pub const KINDS: usize = 6;

/// Kinds differ in lightness too, which is what an eye that parts no hues has left. Their hues are not turned with a look's
/// hue: turned, two of them come together for some looks and some eyes.
const KIND: [Fixed; KINDS] = [
    Fixed {
        hue: 276.0,
        chroma: 0.18,
        depth: 0.0,
    },
    Fixed {
        hue: 77.0,
        chroma: 0.09,
        depth: 1.0,
    },
    Fixed {
        hue: 356.0,
        chroma: 0.11,
        depth: 0.05,
    },
    Fixed {
        hue: 113.0,
        chroma: 0.18,
        depth: 0.0,
    },
    Fixed {
        hue: 212.0,
        chroma: 0.07,
        depth: 1.0,
    },
    Fixed {
        hue: 296.0,
        chroma: 0.12,
        depth: 0.52,
    },
];

impl Fixed {
    /// `stands` says whether a tone does on the grounds what its role asks.
    fn on(&self, theme: Theme, stands: impl Fn(Colour) -> bool) -> Colour {
        let tone = |l: f64| oklch(l, self.chroma, self.hue).shown();
        // From the far side of the grounds towards them.
        let (mut l, step, far) = theme.pick((1.0, -0.005, 0.36), (0.0, 0.005, 0.93));
        while !stands(tone(l)) && (0.0..=1.0).contains(&l) {
            l += step;
        }
        tone(l + self.depth * (far - l))
    }
}

/// Every role that is a colour, with its value for one look in one theme. It is the one answer: the style sheet
/// ([`tokens_css`]), the Typst dictionaries ([`tokens_typ`]) and a program with a window all read it. `docs/look.md` says
/// what each role means.
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub ground: Colour,
    pub raised: Colour,
    pub sheet: Colour,
    pub fill: Colour,
    pub chosen: Colour,
    pub ink: Colour,
    pub note: Colour,
    pub heading: Colour,
    pub act: Colour,
    pub main: Colour,
    /// The main act under a finger.
    pub main_held: Colour,
    pub on_main: Colour,
    pub rule: Colour,
    /// The mark between two facts, and its edge.
    pub mark: Colour,
    pub mark_edge: Colour,
    pub edge: Colour,
    /// A refusal, and a thing that failed.
    pub danger: Colour,
    /// A thing that held. A sign stands beside it, as one stands beside `danger`.
    pub held: Colour,
    /// What tells the lines of a chart and the parts of a drawing apart. A program with more kinds than these joins them,
    /// draws them apart or writes their names.
    pub kinds: [Colour; KINDS],
    pub scrim: Colour,
}

impl Palette {
    /// Each role by its name: the custom property without `--`, and the key in Typst.
    pub fn named(&self) -> impl Iterator<Item = (String, Colour)> {
        let roles = [
            ("ground", self.ground),
            ("raised", self.raised),
            ("sheet", self.sheet),
            ("fill", self.fill),
            ("chosen", self.chosen),
            ("ink", self.ink),
            ("note", self.note),
            ("heading", self.heading),
            ("act", self.act),
            ("main", self.main),
            ("main-held", self.main_held),
            ("on-main", self.on_main),
            ("rule", self.rule),
            ("mark", self.mark),
            ("mark-edge", self.mark_edge),
            ("edge", self.edge),
            ("danger", self.danger),
            ("held", self.held),
            ("scrim", self.scrim),
        ];
        let kinds = (1..)
            .zip(self.kinds)
            .map(|(n, colour)| (format!("kind-{n}"), colour));
        roles
            .map(|(name, colour)| (name.to_owned(), colour))
            .into_iter()
            .chain(kinds)
    }
}

/// The colours of `look` in `theme`.
#[must_use]
pub fn palette(look: &Look, theme: Theme) -> Palette {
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
    let (mark, mark_edge) = match look.marks {
        Marks::CapsulesAndDiamonds => (mark_at(FILL), mark_at(LINE)),
        Marks::HairlinesAndDots => (note, note),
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
        main_held: ramp.tone((main - PRESSED).max(0.0)).shown(),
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
        held: HELD.on(theme, |held| NOTE.met(held, &on)),
        kinds: std::array::from_fn(|n| {
            KIND[n].on(theme, |kind| {
                let mut grounds = on.papers.iter().chain(&on.tones);
                grounds.all(|&g| kind.wcag(g) >= STANDS)
            })
        }),
        scrim: {
            let Colour([r, g, b, _]) = theme
                .pick(oklch(0.2, 0.01, paper.h), oklch(0.0, 0.0, 0.0))
                .shown();
            Colour([r, g, b, theme.pick(0x99, 0x8c)])
        },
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
    palette(look, theme)
        .named()
        .map(|(name, colour)| (name, colour.to_string()))
        .collect()
}

/// The colours of `look` for a Typst document: `light` and `dark`, each a dictionary from a role's name to its colour, so
/// a document writes `light.ink` or `dark.kind-2`.
#[must_use]
pub fn tokens_typ(look: &Look) -> String {
    let theme = |name: &str, theme| {
        let lines = palette(look, theme)
            .named()
            .map(|(role, colour)| format!("  {role}: rgb(\"{colour}\"),\n"))
            .collect::<Vec<_>>()
            .concat();
        format!("#let {name} = (\n{lines})\n")
    };
    format!(
        "// Written from `components::look`; do not edit.\n{}{}",
        theme("light", Theme::Light),
        theme("dark", Theme::Dark)
    )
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
    out.extend(marks(look.marks).map(named));
    out.extend(group(look.group).map(named));
    out
}

/// The size and corner of the mark between two facts, and the `content` of the two rules: `none` draws no rule.
fn marks(marks: Marks) -> [(&'static str, &'static str); 4] {
    match marks {
        Marks::CapsulesAndDiamonds => [
            ("mark-size", "0.5em"),
            ("mark-corner", "0.1em"),
            ("heading-rule", "\"\""),
            ("row-rule", "none"),
        ],
        Marks::HairlinesAndDots => [
            ("mark-size", "0.24em"),
            ("mark-corner", "50%"),
            ("heading-rule", "none"),
            ("row-rule", "\"\""),
        ],
    }
}

/// The ground of a list, and how far its words stand in from its edge.
fn group(group: Group) -> [(&'static str, &'static str); 2] {
    match group {
        Group::Open => [("group", "none"), ("group-inset", "0px")],
        Group::Raised => [
            ("group", "var(--raised)"),
            ("group-inset", "var(--s-apart)"),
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
            ("held", p.held, NOTE),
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
                    words,
                    ground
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

    /// The least distance between two colours that tell two things apart, in OKLab.
    const APART: f64 = 0.10;

    /// Severity 1.0 of Machado, Oliveira and Fernandes (2009), on linear sRGB: as each of the four eyes sees.
    const EYES: [(&str, [[f64; 3]; 3]); 4] = [
        ("all", [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]),
        (
            "protanopia",
            [
                [0.152_286, 1.052_583, -0.204_868],
                [0.114_503, 0.786_281, 0.099_216],
                [-0.003_882, -0.048_116, 1.051_998],
            ],
        ),
        (
            "deuteranopia",
            [
                [0.367_322, 0.860_646, -0.227_968],
                [0.280_085, 0.672_501, 0.047_413],
                [-0.011_820, 0.042_940, 0.968_881],
            ],
        ),
        (
            "tritanopia",
            [
                [1.255_528, -0.076_749, -0.178_779],
                [-0.078_411, 0.930_809, 0.147_602],
                [0.004_733, 0.691_367, 0.303_900],
            ],
        ),
    ];

    /// The OKLab place of `colour` as the eye of `sees` has it.
    fn seen(colour: Colour, sees: [[f64; 3]; 3]) -> [f64; 3] {
        let linear = colour.channels().map(|x| {
            if x <= 0.040_45 {
                x / 12.92
            } else {
                ((x + 0.055) / 1.055).powf(2.4)
            }
        });
        let [r, g, b] = sees.map(|row| {
            (0..3)
                .map(|n| row[n] * linear[n])
                .sum::<f64>()
                .clamp(0.0, 1.0)
        });
        let long = (0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b).cbrt();
        let medium = (0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b).cbrt();
        let short = (0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b).cbrt();
        [
            0.210_454_255_3 * long + 0.793_617_785_0 * medium - 0.004_072_046_8 * short,
            1.977_998_495_1 * long - 2.428_592_205_0 * medium + 0.450_593_709_9 * short,
            0.025_904_037_1 * long + 0.782_771_766_2 * medium - 0.808_675_766_0 * short,
        ]
    }

    /// Any two of `colours` are [`APART`] for every eye.
    fn apart(colours: &[(&str, Colour)], about: &str) {
        for (eye, sees) in EYES {
            for (n, &(a, one)) in colours.iter().enumerate() {
                for &(b, other) in &colours[n + 1..] {
                    let (x, y) = (seen(one, sees), seen(other, sees));
                    let far = (0..3).map(|i| (x[i] - y[i]).powi(2)).sum::<f64>().sqrt();
                    assert!(
                        far >= APART,
                        "{a} {one} and {b} {other}, {far:.3} to {eye}, {about}"
                    );
                }
            }
        }
    }

    /// Each kind stands off every ground, and the kinds, and held against failed, are apart for every eye.
    fn tells_apart(look: &Look, theme: Theme) {
        let p = palette(look, theme);
        let about = format!("{theme:?} {look:?}");
        for (n, kind) in p.kinds.into_iter().enumerate() {
            for ground in [p.ground, p.sheet, p.raised, p.fill, p.chosen] {
                assert!(
                    kind.wcag(ground) >= STANDS,
                    "kind {n} {kind} on {ground}, {about}"
                );
            }
        }
        let names = ["1", "2", "3", "4", "5", "6"];
        let kinds: [(&str, Colour); KINDS] = std::array::from_fn(|n| (names[n], p.kinds[n]));
        apart(&kinds, &about);
        apart(&[("held", p.held), ("danger", p.danger)], &about);
    }

    #[test]
    fn the_two_looks_read() {
        for look in [PLAIN, WARM] {
            reads(&look, Theme::Light);
            reads(&look, Theme::Dark);
            tells_apart(&look, Theme::Light);
            tells_apart(&look, Theme::Dark);
        }
    }

    /// The published values of both measures: <https://github.com/Myndex/apca-w3> for APCA.
    #[test]
    fn contrast_is_the_published_measure() {
        let grey_of = |x| Colour([x, x, x, 255]);
        let (white, grey, black) = (grey_of(255), grey_of(0x88), grey_of(0));
        let (dark, light) = (
            Colour([0x11, 0x22, 0x33, 255]),
            Colour([0xdd, 0xee, 0xff, 255]),
        );
        for (words, ground, lc) in [
            (grey, white, 63.056),
            (white, grey, 68.541),
            (black, white, 106.040),
            (black, grey_of(0xaa), 58.146),
            (grey_of(0xaa), black, 56.241),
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
                [FILL, RULE, LINE]
                    .map(|t| tones.ramp.quiet(t, theme, PAPER_DARK).shown().to_string())
            };
            assert_eq!(tones.ramp.strong().shown().to_string(), tones.strong);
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
            tells_apart(&look, Theme::Light);
            tells_apart(&look, Theme::Dark);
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
