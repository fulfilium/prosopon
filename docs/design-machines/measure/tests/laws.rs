//! The claims the note's numbers rest on: each composite computes what the hand-written loop computes, bit for bit;
//! the three looper pages are one looper, as are the three forms of a record of loops; pipe, product, the delay and
//! reset keep the laws of `machines_measure::laws`; and stepping allocates nothing after start.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use machines_measure::chain::{Chain, Hand, run_wired, tone, wired};
use machines_measure::combinators::Arrow;
use machines_measure::looper::{Mode, Played, Press, Reading};
use machines_measure::pages::{Look, held, plain, session};
use machines_measure::{Audio, Frame, Readout, Runner};

/// The system allocator, counting every allocation and reallocation on the thread that asks; tests run side by
/// side on threads of their own.
struct Counting;

thread_local! {
    static TAKEN: Cell<usize> = const { Cell::new(0) };
}

fn taken() -> usize {
    TAKEN.with(Cell::get)
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        TAKEN.with(|n| n.set(n.get() + 1));
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        TAKEN.with(|n| n.set(n.get() + 1));
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn same(a: &[f32], b: &[f32]) -> bool {
    a.iter().zip(b).all(|(x, y)| x.to_bits() == y.to_bits())
}

#[test]
fn each_composite_is_the_loop_by_hand() {
    let input = tone(20_000);
    let [mut plain, mut arrows, mut fields, mut locals] = [(); 4].map(|()| vec![0.0; input.len()]);
    Runner::<Audio>::default().run(&mut Chain::new(), &input, &mut plain);
    let machine = wired();
    run_wired(&machine, &mut machine.start(), &input, &mut arrows);
    Hand::start().run(&input, &mut fields);
    Hand::start().run_in_registers(&input, &mut locals);
    assert!(same(&plain, &arrows) && same(&plain, &fields) && same(&plain, &locals));
}

#[test]
fn the_three_looper_pages_are_one_looper() {
    let wired = machines_measure::pages::wired::looper();
    let mut wired_state = wired.start();
    let mut running = held::Looper.start();
    let mut looper = plain::Looper::new();
    let mut audio = Runner::<Audio>::default();
    for h in session(48_000) {
        let played = Played {
            out: audio.step(&mut looper, h),
            reading: looper.reading(),
        };
        assert_eq!(played, wired.step(&mut wired_state, h));
        assert_eq!(played, held::Looper.step(&mut running, h));
    }
}

#[test]
fn ten_thousand_steps_allocate_nothing() {
    let before = taken();
    let counted = vec![0u8; 1];
    assert_eq!(taken() - before, 1, "the counter sees an allocation");
    drop(counted);

    let input = tone(10_000);
    let mut output = vec![0.0; input.len()];
    let mut chain = Box::new(Chain::new());
    let mut looper = plain::Looper::new();
    let heard = session(10_000);
    let mut painter = plain::Painter::default();
    let look = |pointer| Look {
        reading: Reading {
            mode: Mode::Empty,
            level: 0.0,
        },
        pointer,
    };
    let (mut audio, mut frames) = (Runner::<Audio>::default(), Runner::<Frame>::default());
    // The first frame sizes the scene's buffers; every frame after it reuses them.
    frames.step(&mut painter, look(None));

    let before = taken();
    audio.run(&mut *chain, &input, &mut output);
    for h in heard {
        audio.step(&mut looper, h);
    }
    let pressed = frames.step(&mut painter, look(Some((40.0, 20.0))));
    assert_eq!(taken() - before, 0);
    assert_eq!(pressed, Some(Press::Record));
}

#[test]
fn every_form_of_the_record_is_one_band() {
    let (mut derived, mut plain, mut array) = machines_measure::records::bands();
    let mut runners = [(); 3].map(|()| Runner::<Audio>::default());
    for cue in machines_measure::records::cues(48_000) {
        let out = [
            runners[0].step(&mut plain, cue),
            runners[1].step(&mut derived, cue),
            runners[2].step(&mut array, cue),
        ];
        let levels = [
            plain.meter.reading(),
            derived.meter.reading(),
            array.meter.reading(),
        ];
        assert!(same(&out, &[out[0]; 3]) && same(&levels, &[levels[0]; 3]));
    }
}

#[test]
fn pipe_and_product_keep_their_laws() {
    use machines_measure::chain::{Echo, Gain, Smooth, line};
    use machines_measure::laws;
    use machines_measure::looper::{Meter, Ramp, Take};
    let smooth = || Smooth {
        y: machines_measure::Prev::new(0.0),
    };
    let echo = || Echo { line: line() };
    let heard = session(20_000);
    let tone = tone(20_000);
    laws::pipe_associates(|| Gain, smooth, echo, &tone);
    let pairs: Vec<_> = heard
        .iter()
        .zip(&tone)
        .map(|(h, &x)| ((h.mic, h.press), (x, h.press)))
        .collect();
    laws::pipe_interchanges_with_product(
        Take::empty,
        Meter::default,
        Take::empty,
        Meter::default,
        &pairs,
    );
    let triples: Vec<_> = heard
        .iter()
        .zip(&tone)
        .map(|(h, &x)| ((h.mic, h.press), (x, h.gain), x))
        .collect();
    laws::product_associates(Take::empty, || Ramp::UNITY, Meter::default, &triples);
    let presses: Vec<_> = heard.iter().map(|h| (h.mic, h.press)).collect();
    laws::product_has_unit(Take::empty, &presses);
    let smoothing = |x: f32, y: f32| {
        let y = y + 0.01 * (x - y);
        (y, y)
    };
    laws::delay_slides(smoothing, |y| 0.5 * y, 0.25, &tone);
}

#[test]
fn reset_answers_as_new_and_allocates_nothing() {
    use machines_measure::Reset;
    use machines_measure::laws::reset_is_fresh;
    let heard = session(30_000);
    let (before, after) = heard.split_at(20_000);
    reset_is_fresh(plain::Looper::new, Readout::reading, before, after);
    let cues = machines_measure::records::cues(30_000);
    let (before, after) = cues.split_at(17_000);
    let band = || machines_measure::records::bands().0;
    reset_is_fresh(band, |b| b.meter.reading(), before, after);
    let input = tone(30_000);
    let (before, after) = input.split_at(20_000);
    reset_is_fresh(Chain::new, |_| (), before, after);

    let (mut looper, mut chain, mut loops) = (plain::Looper::new(), Chain::new(), band().loops);
    let taken_before = taken();
    looper.reset();
    chain.reset();
    loops.reset();
    assert_eq!(taken() - taken_before, 0);
}

/// The store an owner lends its parts for one tick: a column of counts, one an entity.
type Counts = [u32; 4];

/// A change a part answers; the owner folds the tick's changes once, after every part has stepped.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Add {
    to: usize,
    by: u32,
}

/// A part that reads the version of the store its tick began with, keeps a total of what it read, and asks for a
/// change to another entity.
struct Tally {
    at: usize,
    seen: u32,
}

impl machines_measure::Machine for Tally {
    type Clock = Audio;
    type In = (Counts, u32);
    type Out = Add;
    fn step(&mut self, _: machines_measure::Tick<Audio>, (counts, x): (Counts, u32)) -> Add {
        self.seen = self.seen.wrapping_mul(31).wrapping_add(counts[self.at] ^ x);
        Add {
            to: (self.at + 1) % 4,
            by: self.seen % 7,
        }
    }
}

/// A part after a tally, with state of its own: it doubles every third change it is handed.
struct Every {
    handed: u32,
}

impl machines_measure::Machine for Every {
    type Clock = Audio;
    type In = Add;
    type Out = Add;
    fn step(&mut self, _: machines_measure::Tick<Audio>, add: Add) -> Add {
        self.handed += 1;
        Add {
            by: add.by << u32::from(self.handed.is_multiple_of(3)),
            ..add
        }
    }
}

/// The product with its second part stepped first, to show the order of stepping does not reach the store.
struct Backwards<A, B>(A, B);

impl<A: machines_measure::Machine<Clock = Audio>, B: machines_measure::Machine<Clock = Audio>>
    machines_measure::Machine for Backwards<A, B>
{
    type Clock = Audio;
    type In = (A::In, B::In);
    type Out = (A::Out, B::Out);
    fn step(&mut self, t: machines_measure::Tick<Audio>, (a, b): Self::In) -> Self::Out {
        let b = self.1.step(t, b);
        (self.0.step(t, a), b)
    }
}

/// The owner of the store: each tick it lends the parts one version, then folds their changes in the product's
/// order.
struct Owner<M> {
    counts: Counts,
    parts: M,
}

impl<M> Owner<M>
where
    M: machines_measure::Machine<
            Clock = Audio,
            In = ((Counts, u32), (Counts, u32)),
            Out = (Add, Add),
        >,
{
    fn step(&mut self, runner: &mut Runner<Audio>, (x, y): (u32, u32)) -> Counts {
        let (first, second) = runner.step(&mut self.parts, ((self.counts, x), (self.counts, y)));
        for Add { to, by } in [first, second] {
            self.counts[to] = self.counts[to].wrapping_add(by);
        }
        self.counts
    }
}

#[test]
fn a_lent_store_keeps_interchange_and_ignores_the_order_of_stepping() {
    use machines_measure::Pipe;
    let tally = |at| Tally { at, seen: 0 };
    let every = || Every { handed: 0 };
    let mut piped_products = Owner {
        counts: [0; 4],
        parts: Pipe((tally(0), tally(2)), (every(), every())),
    };
    let mut product_of_pipes = Owner {
        counts: [0; 4],
        parts: (Pipe(tally(0), every()), Pipe(tally(2), every())),
    };
    let mut backwards = Owner {
        counts: [0; 4],
        parts: Backwards(Pipe(tally(0), every()), Pipe(tally(2), every())),
    };
    let mut runners = [(); 3].map(|()| Runner::<Audio>::default());
    for n in 0..10_000u32 {
        let x = (n.wrapping_mul(2_654_435_761), n % 13);
        let counts = piped_products.step(&mut runners[0], x);
        assert_eq!(counts, product_of_pipes.step(&mut runners[1], x));
        assert_eq!(counts, backwards.step(&mut runners[2], x));
    }
}
