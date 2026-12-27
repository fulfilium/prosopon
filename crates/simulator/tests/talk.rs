//! The Talk page of the example, whose server writes down every post it gets. The page starts empty after a reload, so
//! only replay holds of it, and what the server has in the end.

use proptest::prelude::*;
use prosopon::Never;
use prosopon_example::talk::{Msg, Talk};
use serde_json::json;
use simulator::prelude::*;
use simulator::{Deed, MoveOf, Pushed, Served, System, World, laws, schedules};
use viewtree::Text;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Ada;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Does {
    Write(&'static str),
    /// Taps the message of this number, which was not sent.
    Tap(u32),
}
use Does::{Tap, Write};

/// The posts, in the order they came.
#[derive(Debug, Clone, Default)]
struct Book(Vec<String>);

impl World for Book {
    type Page = Talk;
    type Hears = Never;
    type Who = Ada;
    type Act = Does;
    type Event = Never;

    fn mail(&self, Ada: Ada, _: &str, way: &Never) -> simulator::Mail<Never> {
        match *way {}
    }

    fn flags(&self, Ada: Ada, _: &prosopon::Device, now: i64, _: usize) -> String {
        json!({ "now": now }).to_string()
    }

    fn acts(&self, Ada: Ada, does: &Does) -> Vec<Deed<Msg, Never>> {
        match does {
            Write(words) => vec![
                Deed::Tells(Msg::Typed((*words).to_owned())),
                Deed::Tells(Msg::Send),
            ],
            Tap(n) => vec![Deed::Tells(Msg::Again(*n))],
        }
    }

    fn serve(
        &mut self,
        Ada: Ada,
        _: i64,
        request: simulator::Request<String, Never>,
    ) -> Served<Ada, Never> {
        match request {
            simulator::Request::Post { body, .. } => self.0.push(body),
            simulator::Request::Letter { to: never, .. } | simulator::Request::Own(never) => {
                match never {}
            }
        }
        Served {
            answer: viewtree::Answer::Done {
                body: Text::printed(&()),
            },
            pushed: Vec::new(),
        }
    }

    fn happens(&mut self, _: i64, event: Never) -> Vec<Pushed<Ada, Never>> {
        match event {}
    }
}

fn any() -> impl Strategy<Value = Vec<MoveOf<Book>>> {
    let does = prop_oneof![Just(Write("Hi")), (0..3u32).prop_map(Tap)];
    schedules(&[Ada], does.prop_map(|does| Act(Ada, does)), 40)
}

proptest! {
    #[test]
    fn the_talk_replays(schedule in any()) {
        laws::replays(&Book::default(), &schedule);
    }
}

fn posts(schedule: &[MoveOf<Book>]) -> Vec<String> {
    let end = System::new(Book::default()).run(schedule.iter().cloned());
    end.settle().world().0.clone()
}

#[test]
fn a_message_that_was_not_sent_goes_with_a_tap() {
    let fails = [Open(Ada), Act(Ada, Write("Hi")), Lose(Request(Ada, 0))];
    assert_eq!(posts(&fails), [""; 0]);
    let taps = [&fails[..], &[Act(Ada, Tap(0))]].concat();
    assert_eq!(posts(&taps), ["Hi"]);
}

/// The page cannot tell a lost answer from a lost post, and the post carries no name by which the server could.
#[test]
fn a_tap_after_a_lost_answer_posts_the_words_a_second_time() {
    let schedule = [
        Open(Ada),
        Act(Ada, Write("Hi")),
        Arrive(Request(Ada, 0)),
        Lose(Answer(Ada, 0)),
        Act(Ada, Tap(0)),
    ];
    assert_eq!(posts(&schedule), ["Hi", "Hi"]);
}

#[test]
fn a_message_written_without_a_network_waits_for_a_tap() {
    let schedule = [Open(Ada), Cut(Ada), Act(Ada, Write("Hi"))];
    assert_eq!(posts(&schedule), [""; 0]);
}
