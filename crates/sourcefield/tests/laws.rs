//! The laws of the circuit: what holds whatever the text, the answers and their order.

use std::collections::VecDeque;

use clocked::laws;
use clocked::{Events, Readout, Runner};
use proptest::prelude::*;
use sourcefield::{Answer, Ask, Effect, Event, Key, Preview, SourceField};

const MAIN: &str = "/main.typ";

fn source() -> impl Strategy<Value = String> {
    "[a-z#\\[\\] 😀é\n]{0,12}"
}

fn compiled(at: u64, html: Option<&str>) -> Event {
    let diagnostics = match html {
        Some(_) => "[]".to_string(),
        None => format!(
            r#"[{{"severity":"error","message":"nope","hints":[],"file":"{MAIN}","from":0,"to":1,"line":1,"column":1}}]"#
        ),
    };
    let compiled = serde_json::json!({ "html": html, "diagnostics": serde_json::from_str::<serde_json::Value>(&diagnostics).unwrap() });
    Event::Answered {
        answer: Answer::Compiled {
            at,
            spans: "[]".to_string(),
            compiled: compiled.to_string(),
        },
    }
}

fn input(source: &str) -> Event {
    Event::Input {
        source: source.to_string(),
        caret: 0,
    }
}

/// One of a few texts, so that an answer is often about the text that the field holds.
fn told() -> impl Strategy<Value = String> {
    proptest::sample::select(vec!["", "#a", "#a b"]).prop_map(str::to_string)
}

fn ask() -> impl Strategy<Value = Ask> {
    prop_oneof![
        (0u64..6, told()).prop_map(|(at, source)| Ask::Compile { at, source }),
        (told(), 0u32..5, any::<bool>()).prop_map(|(source, cursor, explicit)| Ask::Complete {
            source,
            cursor,
            explicit
        }),
        (told(), 0u32..5).prop_map(|(source, cursor)| Ask::Hover { source, cursor }),
    ]
}

fn answer() -> impl Strategy<Value = Answer> {
    prop_oneof![
        told().prop_map(|source| Answer::Offered {
            source,
            offer: r#"{"from":0,"items":[{"label":"x","insert":"x","cursor":1,"detail":null},{"label":"y","insert":"yy","cursor":2,"detail":"why"}]}"#.into(),
        }),
        told().prop_map(|source| Answer::Hovered {
            source,
            hover: r#"{"kind":"text","text":"t"}"#.into(),
        }),
        ask().prop_map(|ask| Answer::Unanswered {
            ask,
            why: "too slow".into(),
        }),
    ]
}

fn key() -> impl Strategy<Value = Key> {
    proptest::sample::select(vec![
        Key::Down,
        Key::Up,
        Key::Enter,
        Key::Tab,
        Key::Escape,
        Key::Complete,
    ])
}

fn event() -> impl Strategy<Value = Event> {
    prop_oneof![
        told().prop_map(|source| Event::Opened { source }),
        (told(), 0u32..5).prop_map(|(source, caret)| Event::Input { source, caret }),
        (key(), 0u32..5).prop_map(|(key, caret)| Event::Key { key, caret }),
        (0u32..5).prop_map(|caret| Event::Clicked { caret }),
        (0u32..5).prop_map(|caret| Event::Arrowed { caret }),
        Just(Event::Blurred),
        (0u32..3, 0u32..5).prop_map(|(item, caret)| Event::Picked { item, caret }),
        Just(Event::Framed),
        (0u64..6).prop_map(|at| compiled(at, Some("<p/>"))),
        (0u64..6).prop_map(|at| compiled(at, None)),
        answer().prop_map(|answer| Event::Answered { answer }),
    ]
}

proptest! {
    #[test]
    fn the_field_is_a_circuit(events in proptest::collection::vec(event(), 0..24)) {
        laws::reading_is_pure(SourceField::default, 2, &events);
        let tape = laws::recorded(SourceField::default(), SourceField::clone, &events);
        laws::replay_is_exact(SourceField::default, SourceField::clone, &tape);
    }

    /// The runs are the text, cut and nothing else, wherever the spans and marks fall.
    #[test]
    fn runs_partition_the_source(text in source(), from in 0u32..20, to in 0u32..20) {
        prop_assume!(!text.is_empty());
        let (mut field, mut events) = (SourceField::default(), Runner::new(Events));
        events.step(&mut field, Event::Opened { source: text.clone() });
        let spans = format!(r#"[{{"from":{from},"to":{to},"tag":"keyword"}}]"#);
        let compiled = format!(
            r#"{{"html":null,"diagnostics":[{{"severity":"error","message":"x","hints":[],"file":"{MAIN}","from":{from},"to":{to},"line":1,"column":1}}]}}"#
        );
        let step = events.step(&mut field, Event::Answered { answer: Answer::Compiled { at: 1, spans, compiled } });
        let reading = step.reading.expect("an answer about the text draws");
        let joined: String = reading.runs.iter().map(|r| r.text.as_str()).collect();
        prop_assert_eq!(joined, text);
    }

    /// An answer about another text changes nothing that is shown.
    #[test]
    fn an_answer_about_another_text_changes_nothing(a in source(), b in source()) {
        prop_assume!(!a.is_empty() && a != b);
        let (mut field, mut events) = (SourceField::default(), Runner::new(Events));
        events.step(&mut field, Event::Opened { source: a.clone() });
        events.step(&mut field, input(&b));
        let before = field.clone();
        let step = events.step(&mut field, compiled(1, Some("<p>a</p>")));
        // The compile it answers is over, so the next may go; what the person sees is untouched.
        prop_assert_eq!(field.reading(), before.reading());
        prop_assert_eq!(field.shown(), None);
        let before = field.clone();
        prop_assert!(step.reading.is_none() && !previews(&step.effects));
        for answer in [
            Answer::Offered { source: a.clone(), offer: r#"{"from":0,"items":[{"label":"x","insert":"x","cursor":1,"detail":null}]}"#.into() },
            Answer::Hovered { source: a, hover: r#"{"kind":"text","text":"t"}"#.into() },
        ] {
            let step = events.step(&mut field, Event::Answered { answer });
            prop_assert!(step.reading.is_none());
            prop_assert_eq!(&field, &before);
        }
    }

    /// Once a page compiled, the preview keeps it while later texts fail.
    #[test]
    fn the_preview_never_empties_while_later_texts_fail(texts in proptest::collection::vec(source(), 1..6)) {
        let (mut field, mut events) = (SourceField::default(), Runner::new(Events));
        // `source` makes no `!`, so no later text is this one.
        events.step(&mut field, Event::Opened { source: "ok!".into() });
        events.step(&mut field, compiled(1, Some("<p>ok</p>")));
        for text in texts {
            events.step(&mut field, input(&text));
            let step = events.step(&mut field, Event::Framed);
            // Whatever the circuit asked, the text it asked about fails.
            let step = if let Some((at, _)) = compile_of(&step.effects) { events.step(&mut field, compiled(at, None)) } else { step };
            prop_assert_eq!(field.shown(), Some("<p>ok</p>"));
            prop_assert!(!previews(&step.effects));
            prop_assert_eq!(field.reading().preview, Preview::Stale);
        }
    }

    /// One compile at a time: while one is out, further frames ask nothing, and the newest text compiles when it returns.
    #[test]
    fn one_compile_in_flight_and_the_newest_text_next(texts in proptest::collection::vec(source(), 2..6)) {
        let (mut field, mut events) = (SourceField::default(), Runner::new(Events));
        // `source` makes no `!`, so no later text is this one.
        events.step(&mut field, Event::Opened { source: "first!".into() });
        let mut last = "first!".to_string();
        for text in &texts {
            events.step(&mut field, input(text));
            let step = events.step(&mut field, Event::Framed);
            prop_assert_eq!(compile_of(&step.effects), None);
            last.clone_from(text);
        }
        let step = events.step(&mut field, compiled(1, Some("<p/>")));
        prop_assert_eq!(compile_of(&step.effects), Some((2, last.as_str())));
    }

    /// Keystrokes within one frame wait for the frame and compile once, unless they leave the text as it was.
    #[test]
    fn keystrokes_in_a_frame_compile_once(texts in proptest::collection::vec(source(), 1..6)) {
        let (mut field, mut events) = (SourceField::default(), Runner::new(Events));
        let mut frames = 0;
        for text in &texts {
            let step = events.step(&mut field, input(text));
            prop_assert_eq!(compile_of(&step.effects), None);
            frames += step.effects.iter().filter(|e| matches!(e, Effect::Frame)).count();
        }
        prop_assert_eq!(frames, 1);
        let step = events.step(&mut field, Event::Framed);
        let last = texts.last().expect("one text at least").as_str();
        prop_assert_eq!(compile_of(&step.effects), (!last.is_empty()).then_some((1, last)));
    }
}

fn previews(effects: &[Effect]) -> bool {
    effects.iter().any(|e| matches!(e, Effect::Preview { .. }))
}

/// The one compile that a step asks for.
fn compile_of(effects: &[Effect]) -> Option<(u64, &str)> {
    let mut compiles = effects.iter().filter_map(|e| match e {
        Effect::Ask {
            ask: Ask::Compile { at, source },
        } => Some((*at, source.as_str())),
        _ => None,
    });
    let first = compiles.next();
    assert_eq!(compiles.next(), None, "one compile at a time");
    first
}

/// A turn of a page and its worker.
#[derive(Clone, Copy, Debug)]
enum Turn {
    Type(&'static str),
    Frame,
    /// The worker hears the oldest ask and answers it.
    There,
    /// The page hears the oldest answer.
    Back,
    /// The worker is stopped, and the host answers the compile that is open.
    Die,
}

const STOPPED: &str = "the typesetter stopped";

#[derive(Clone, Default)]
struct Page {
    field: SourceField,
    text: &'static str,
    framed: bool,
    there: VecDeque<Ask>,
    back: VecDeque<Answer>,
    open: Option<Ask>,
    /// The text that was answered last. A field begins with the empty one.
    answered: String,
}

impl Page {
    fn step(&mut self, event: Event) {
        let step = Runner::new(Events).step(&mut self.field, event);
        for effect in step.effects {
            match effect {
                Effect::Frame => self.framed = true,
                Effect::Ask {
                    ask: Ask::Compile { at, source },
                } => {
                    assert_eq!(self.open, None, "one compile at a time");
                    assert_ne!(
                        source, self.answered,
                        "the text answered last is not asked about"
                    );
                    let ask = Ask::Compile { at, source };
                    self.open = Some(ask.clone());
                    self.there.push_back(ask);
                }
                Effect::Ask { .. } | Effect::Preview { .. } | Effect::Place { .. } => {}
            }
        }
    }

    fn hear(&mut self, answer: Answer) {
        let of = match &answer {
            Answer::Compiled { at, .. }
            | Answer::Unanswered {
                ask: Ask::Compile { at, .. },
                ..
            } => *at,
            _ => unreachable!("only compiles are played"),
        };
        if let Some(Ask::Compile { at, source }) = &self.open
            && *at == of
        {
            self.answered.clone_from(source);
            self.open = None;
        }
        self.step(Event::Answered { answer });
    }

    fn play(&mut self, turn: Turn) {
        match turn {
            Turn::Type(text) => {
                self.text = text;
                self.step(input(text));
            }
            Turn::Frame => {
                if std::mem::take(&mut self.framed) {
                    self.step(Event::Framed);
                }
            }
            Turn::There => {
                if let Some(Ask::Compile { at, source }) = self.there.pop_front() {
                    let Event::Answered { answer } = compiled(at, Some(&page_of(&source))) else {
                        unreachable!()
                    };
                    self.back.push_back(answer);
                }
            }
            Turn::Back => {
                if let Some(answer) = self.back.pop_front() {
                    self.hear(answer);
                }
            }
            Turn::Die => {
                self.there.clear();
                if let Some(ask) = self.open.clone() {
                    self.hear(Answer::Unanswered {
                        ask,
                        why: STOPPED.into(),
                    });
                }
            }
        }
    }
}

fn page_of(source: &str) -> String {
    format!("<p>{source}</p>")
}

/// Over every order of turns of a page and its worker: one compile at a time, none for the text that was answered last, and
/// once everything has arrived the field shows the page of its text, or says that the worker stopped.
#[test]
fn a_worker_ends_as_the_typesetter_in_the_page() {
    use Turn::{Back, Die, Frame, There, Type};
    laws::every_order(
        &Page::default(),
        &[Type("a"), Type("b"), Frame, There, Back, Die],
        7,
        &Page::play,
        &mut |page, turns| {
            let mut end = page.clone();
            while end.framed || !end.there.is_empty() || !end.back.is_empty() {
                for turn in [Frame, There, Back] {
                    end.play(turn);
                }
            }
            let reading = end.field.reading();
            let shows = reading.preview == Preview::Current
                && end.field.shown() == Some(page_of(end.text).as_str());
            let stopped =
                turns.iter().any(|t| matches!(t, Die)) && reading.problems == [STOPPED.to_string()];
            assert!(
                end.text.is_empty() || shows || stopped,
                "{turns:?} ends with {reading:?}"
            );
        },
    );
}

#[test]
fn a_completion_splices_at_the_offer_and_places_the_caret() {
    let (mut field, mut events) = (SourceField::default(), Runner::new(Events));
    events.step(
        &mut field,
        Event::Opened {
            source: "#le".into(),
        },
    );
    events.step(&mut field, Event::Answered {
        answer: Answer::Offered {
            source: "#le".into(),
            offer:
                r#"{"from":1,"items":[{"label":"let","insert":"let ","cursor":4,"detail":null}]}"#
                    .into(),
        },
    });
    let step = events.step(
        &mut field,
        Event::Key {
            key: sourcefield::Key::Enter,
            caret: 3,
        },
    );
    assert!(step.effects.contains(&Effect::Place {
        source: "#let ".into(),
        caret: 5
    }));
    assert!(step.reading.is_some_and(|r| r.menu.is_none()));
}

#[test]
fn a_timeout_is_a_refused_text_and_keeps_the_preview() {
    let (mut field, mut events) = (SourceField::default(), Runner::new(Events));
    events.step(
        &mut field,
        Event::Opened {
            source: "ok".into(),
        },
    );
    events.step(&mut field, compiled(1, Some("<p>ok</p>")));
    events.step(&mut field, input("ok!"));
    events.step(&mut field, Event::Framed);
    let step = events.step(
        &mut field,
        Event::Answered {
            answer: Answer::Unanswered {
                ask: Ask::Compile {
                    at: 2,
                    source: "ok!".into(),
                },
                why: "too slow".into(),
            },
        },
    );
    let reading = step.reading.expect("a refusal draws");
    assert_eq!(reading.problems, vec!["too slow".to_string()]);
    assert_eq!(reading.preview, Preview::Stale);
    assert_eq!(field.shown(), Some("<p>ok</p>"));
}
