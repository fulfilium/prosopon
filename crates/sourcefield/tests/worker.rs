//! The host boundary: the words the real typesetter says are the words the circuit reads.

use clocked::{Events, Runner};
use sourcefield::{Answer, Effect, Event, Preview, SourceField};
use typeset::{Library, Typesetter};

const MAIN: &str = "/main.typ";

fn typesetter(source: &str) -> Typesetter {
    let mut t = Typesetter::new(Library::Open);
    t.set_file(MAIN, source).expect("a path");
    t
}

fn compile(
    field: &mut SourceField,
    events: &mut Runner<Events>,
    at: u64,
    source: &str,
) -> sourcefield::Step {
    let spans = serde_json::to_string(&typeset::highlight(source)).expect("spans encode");
    let compiled = typeset::answer(typesetter(source).compile_html(MAIN)).expect("answer encodes");
    events.step(
        field,
        Event::Answered {
            answer: Answer::Compiled {
                at,
                spans,
                compiled,
            },
        },
    )
}

#[test]
fn a_compiling_text_previews_and_shades() {
    let (mut field, mut events) = (SourceField::default(), Runner::new(Events));
    events.step(
        &mut field,
        Event::Opened {
            source: "= Ada".into(),
        },
    );
    let step = compile(&mut field, &mut events, 1, "= Ada");
    assert!(
        step.effects
            .iter()
            .any(|e| matches!(e, Effect::Preview { html } if html.contains("Ada")))
    );
    let reading = step.reading.expect("drawn");
    assert_eq!(reading.preview, Preview::Current);
    assert!(reading.runs.iter().any(|r| r.tag.is_some()));
}

#[test]
fn a_failing_text_is_a_located_problem_and_keeps_the_page() {
    let (mut field, mut events) = (SourceField::default(), Runner::new(Events));
    events.step(
        &mut field,
        Event::Opened {
            source: "= Ada".into(),
        },
    );
    compile(&mut field, &mut events, 1, "= Ada");
    events.step(
        &mut field,
        Event::Input {
            source: "#nope".into(),
            caret: 5,
        },
    );
    events.step(&mut field, Event::Framed);
    let step = compile(&mut field, &mut events, 2, "#nope");
    let reading = step.reading.expect("drawn");
    assert_eq!(reading.preview, Preview::Stale);
    assert!(
        reading.problems[0].starts_with("1:"),
        "{:?}",
        reading.problems
    );
    assert!(reading.runs.iter().any(|r| r.marked));
    assert!(field.shown().is_some_and(|h| h.contains("Ada")));
}

#[test]
fn completions_and_hovers_read() {
    let source = "#lengt";
    let t = typesetter(source);
    let offer = typeset::json(&t.complete(MAIN, 6, false).expect("completes")).expect("encodes");
    let (mut field, mut events) = (SourceField::default(), Runner::new(Events));
    events.step(
        &mut field,
        Event::Opened {
            source: source.into(),
        },
    );
    let step = events.step(
        &mut field,
        Event::Answered {
            answer: Answer::Offered {
                source: source.into(),
                offer,
            },
        },
    );
    let menu = step.reading.expect("drawn").menu;
    assert!(menu.is_some_and(|m| !m.items.is_empty()));

    let t = typesetter("#let x = 1");
    let hover = typeset::json(&t.hover(MAIN, 5).expect("hovers")).expect("encodes");
    let (mut field, mut events) = (SourceField::default(), Runner::new(Events));
    events.step(
        &mut field,
        Event::Opened {
            source: "#let x = 1".into(),
        },
    );
    let step = events.step(
        &mut field,
        Event::Answered {
            answer: Answer::Hovered {
                source: "#let x = 1".into(),
                hover,
            },
        },
    );
    assert!(!step.reading.expect("drawn").hover.is_empty());
}

#[test]
fn an_unknown_shape_is_a_refused_text() {
    let (mut field, mut events) = (SourceField::default(), Runner::new(Events));
    events.step(&mut field, Event::Opened { source: "x".into() });
    let step = events.step(
        &mut field,
        Event::Answered {
            answer: Answer::Compiled {
                at: 1,
                spans: "[]".into(),
                compiled: "{\"what\":1}".into(),
            },
        },
    );
    let problems = step.reading.expect("drawn").problems;
    assert!(problems[0].contains("unexpected shape"), "{problems:?}");
}
