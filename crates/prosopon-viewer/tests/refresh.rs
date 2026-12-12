//! A reading that restarts takes the objects of the one before it, and asks only for the objects that are new.
//!
//! An object is named by the hash of its print, so a name the listing gives again is an object already held. The
//! law runs the host's side by hand: the listing grows by one name at a time, and after each growth the new reading
//! asks the host for the listing and that name alone, and ends holding what a reading from nothing holds.

use prosopon_viewer::Effect;
use prosopon_viewer::address::Stores;
use prosopon_viewer::ask::Ask;
use prosopon_viewer::fetch::Reading;
use prosopon_viewer::list::Outcome;
use viewtree::{Answer, Text};

fn name(n: u8) -> String {
    format!("{n:02x}").repeat(32)
}

fn text(n: u8) -> String {
    format!("print {n}")
}

fn done(words: &str) -> Answer {
    Answer::Done {
        body: Text::of(words.as_bytes().to_vec()),
    }
}

/// The asks of the effects, each a `Get`.
fn asked(effects: &[Effect]) -> Vec<Ask> {
    effects
        .iter()
        .map(|effect| match effect {
            Effect::Get { ask, .. } => ask.clone(),
            other => panic!("a reading asks only with `Get`, not {other:?}"),
        })
        .collect()
}

/// Answers `effects` as a host that lists `names` and serves each as its text, until the reading is done, and says
/// what was asked of it.
fn host(reading: &mut Reading, mut effects: Vec<Effect>, names: &[u8]) -> Vec<Ask> {
    let index = serde_json::to_string(&names.iter().map(|&n| name(n)).collect::<Vec<_>>()).unwrap();
    let mut all = Vec::new();
    while !effects.is_empty() {
        let asks = asked(&effects);
        all.extend(asks.iter().cloned());
        effects = asks
            .into_iter()
            .flat_map(|ask| {
                let answer = match ask {
                    Ask::Index(_) => done(&index),
                    Ask::Object(_, hash) => {
                        let n = names.iter().find(|&&n| name(n) == hash.to_hex()).unwrap();
                        done(&text(*n))
                    }
                    other => panic!("this host serves no {other:?}"),
                };
                reading.answered(ask, answer)
            })
            .collect();
    }
    all
}

fn held(reading: &Reading) -> Vec<(String, String)> {
    let mut held = Vec::new();
    for outcome in reading.outcomes().expect("every store is done") {
        match outcome {
            Outcome::Fetched(fetched) => {
                assert!(fetched.missing.is_empty(), "{:?}", fetched.missing);
                held.extend(
                    fetched
                        .held
                        .iter()
                        .map(|o| (o.hash.clone(), o.text.clone())),
                );
            }
            Outcome::Failed(words) => panic!("{words}"),
        }
    }
    held.sort();
    held
}

#[test]
fn a_restarted_reading_asks_only_for_the_objects_it_does_not_hold() {
    let stores = Stores::read("http://127.0.0.1:8788/", "").unwrap();
    let (mut reading, effects) = Reading::begin(&stores);
    let mut names = vec![1u8, 2];
    let first = host(&mut reading, effects, &names);
    assert_eq!(
        first.len(),
        1 + names.len(),
        "a reading from nothing asks for the listing and each object"
    );

    for new in [3u8, 4] {
        names.push(new);
        let (mut again, effects) = Reading::begin_with(&stores, reading.held());
        let asks = host(&mut again, effects, &names);
        assert_eq!(
            asks.len(),
            2,
            "the listing, and the one new object: {asks:?}"
        );
        assert_eq!(asks[0], Ask::Index(0));
        assert!(
            matches!(asks[1], Ask::Object(0, hash) if hash.to_hex() == name(new)),
            "{asks:?}"
        );

        let (mut fresh, effects) = Reading::begin(&stores);
        host(&mut fresh, effects, &names);
        assert_eq!(
            held(&again),
            held(&fresh),
            "a restarted reading holds what a reading from nothing does"
        );
        reading = again;
    }

    let (mut same, effects) = Reading::begin_with(&stores, reading.held());
    assert_eq!(
        host(&mut same, effects, &names),
        [Ask::Index(0)],
        "a listing that has not grown asks for no object"
    );
    assert_eq!(held(&same), held(&reading));
}
