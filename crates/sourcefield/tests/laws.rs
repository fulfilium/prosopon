//! The laws of the machine: what holds whatever the text, the answers and their order.

use proptest::prelude::*;
use sourcefield::{Answer, Ask, Effect, Event, Preview, SourceField};
use viewtree::machine::Stepper;

const MAIN: &str = "/main.typ";

fn source() -> impl Strategy<Value = String> {
    "[a-z#\\[\\] 😀é\n]{0,12}"
}

fn compiled(source: &str, html: Option<&str>) -> Event {
    let diagnostics = match html {
        Some(_) => "[]".to_string(),
        None => format!(
            r#"[{{"severity":"error","message":"nope","hints":[],"file":"{MAIN}","from":0,"to":1,"line":1,"column":1}}]"#
        ),
    };
    let compiled = serde_json::json!({ "html": html, "diagnostics": serde_json::from_str::<serde_json::Value>(&diagnostics).unwrap() });
    Event::Answered {
        answer: Answer::Compiled {
            source: source.to_string(),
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

fn asked(effects: &[Effect]) -> Vec<&Ask> {
    effects
        .iter()
        .filter_map(|e| match e {
            Effect::Ask { ask } => Some(ask),
            _ => None,
        })
        .collect()
}

proptest! {
    /// The runs are the text, cut and nothing else, wherever the spans and marks fall.
    #[test]
    fn runs_partition_the_source(text in source(), from in 0u32..20, to in 0u32..20) {
        let mut field = SourceField::default();
        field.step(Event::Opened { source: text.clone() });
        let spans = format!(r#"[{{"from":{from},"to":{to},"tag":"keyword"}}]"#);
        let compiled = format!(
            r#"{{"html":null,"diagnostics":[{{"severity":"error","message":"x","hints":[],"file":"{MAIN}","from":{from},"to":{to},"line":1,"column":1}}]}}"#
        );
        let step = field.step(Event::Answered {
            answer: Answer::Compiled { source: text.clone(), spans, compiled },
        });
        let reading = step.reading.expect("an answer about the text draws");
        let joined: String = reading.runs.iter().map(|r| r.text.as_str()).collect();
        prop_assert_eq!(joined, text);
    }

    /// An answer about another text changes nothing.
    #[test]
    fn an_answer_about_another_text_changes_nothing(a in source(), b in source()) {
        prop_assume!(a != b);
        let mut field = SourceField::default();
        field.step(Event::Opened { source: a });
        let before = field.clone();
        let step = field.step(compiled(&b, Some("<p>b</p>")));
        // The compile it answers is over, so the worker is free; what the person sees is untouched.
        prop_assert_eq!(field.reading(), before.reading());
        prop_assert_eq!(field.shown(), None);
        let before = field.clone();
        prop_assert!(step.reading.is_none() && !previews(&step.effects));
        for answer in [
            Answer::Offered { source: b.clone(), offer: r#"{"from":0,"items":[{"label":"x","insert":"x","cursor":1,"detail":null}]}"#.into() },
            Answer::Hovered { source: b, hover: r#"{"kind":"text","text":"t"}"#.into() },
        ] {
            let step = field.step(Event::Answered { answer });
            prop_assert!(step.reading.is_none());
            prop_assert_eq!(&field, &before);
        }
    }

    /// Once a page compiled, the preview keeps it while later texts fail.
    #[test]
    fn the_preview_never_empties_while_later_texts_fail(texts in proptest::collection::vec(source(), 1..6)) {
        let mut field = SourceField::default();
        field.step(Event::Opened { source: "ok".into() });
        field.step(compiled("ok", Some("<p>ok</p>")));
        for text in texts {
            field.step(input(&text));
            let step = field.step(Event::Framed);
            // Whatever the machine asked, the text it asked about fails.
            let step = if field_is_compiling(&step.effects) { field.step(compiled(&text, None)) } else { step };
            prop_assert_eq!(field.shown(), Some("<p>ok</p>"));
            prop_assert!(!previews(&step.effects));
            if let Some(reading) = field.reading_if_failed() { prop_assert_eq!(reading, Preview::Stale); }
        }
    }

    /// One compile at a time: while one is out, further frames ask nothing, and the newest text compiles when it returns.
    #[test]
    fn one_compile_in_flight_and_the_newest_text_next(texts in proptest::collection::vec(source(), 2..6)) {
        let mut field = SourceField::default();
        field.step(Event::Opened { source: "first".into() });
        let mut last = "first".to_string();
        for text in &texts {
            field.step(input(text));
            let step = field.step(Event::Framed);
            prop_assert!(!field_is_compiling(&step.effects));
            if *text != last { last = text.clone(); }
        }
        let step = field.step(compiled("first", Some("<p/>")));
        let asks = asked(&step.effects);
        prop_assert_eq!(asks.len(), 1);
        prop_assert_eq!(asks[0], &Ask::Compile { source: last });
    }

    /// Keystrokes within one frame wait for the frame and compile once.
    #[test]
    fn keystrokes_in_a_frame_compile_once(texts in proptest::collection::vec(source(), 1..6)) {
        let mut field = SourceField::default();
        let mut frames = 0;
        for text in &texts {
            let step = field.step(input(text));
            prop_assert!(!field_is_compiling(&step.effects));
            frames += step.effects.iter().filter(|e| matches!(e, Effect::Frame)).count();
        }
        prop_assert_eq!(frames, 1);
        let step = field.step(Event::Framed);
        prop_assert_eq!(asked(&step.effects).len(), 1);
    }
}

fn previews(effects: &[Effect]) -> bool {
    effects.iter().any(|e| matches!(e, Effect::Preview { .. }))
}

fn field_is_compiling(effects: &[Effect]) -> bool {
    asked(effects)
        .iter()
        .any(|a| matches!(a, Ask::Compile { .. }))
}

trait Failed {
    fn reading_if_failed(&self) -> Option<Preview>;
}
impl Failed for SourceField {
    fn reading_if_failed(&self) -> Option<Preview> {
        Some(self.reading().preview)
    }
}

#[test]
fn a_completion_splices_at_the_offer_and_places_the_caret() {
    let mut field = SourceField::default();
    field.step(Event::Opened {
        source: "#le".into(),
    });
    field.step(Event::Answered {
        answer: Answer::Offered {
            source: "#le".into(),
            offer:
                r#"{"from":1,"items":[{"label":"let","insert":"let ","cursor":4,"detail":null}]}"#
                    .into(),
        },
    });
    let step = field.step(Event::Key {
        key: sourcefield::Key::Enter,
        caret: 3,
    });
    assert!(step.effects.contains(&Effect::Place {
        source: "#let ".into(),
        caret: 5
    }));
    assert!(step.reading.is_some_and(|r| r.menu.is_none()));
}

#[test]
fn a_timeout_is_a_refused_text_and_keeps_the_preview() {
    let mut field = SourceField::default();
    field.step(Event::Opened {
        source: "ok".into(),
    });
    field.step(compiled("ok", Some("<p>ok</p>")));
    field.step(input("ok!"));
    field.step(Event::Framed);
    let step = field.step(Event::Answered {
        answer: Answer::Unanswered {
            ask: Ask::Compile {
                source: "ok!".into(),
            },
            why: "too slow".into(),
        },
    });
    let reading = step.reading.expect("a refusal draws");
    assert_eq!(reading.problems, vec!["too slow".to_string()]);
    assert_eq!(reading.preview, Preview::Stale);
    assert_eq!(field.shown(), Some("<p>ok</p>"));
}
