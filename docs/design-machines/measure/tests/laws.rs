//! The claims the note's numbers rest on: each composite computes what the hand-written loop computes, bit for bit,
//! and stepping allocates nothing after start.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use machines_measure::chain::{Chain, Hand, run_wired, tone, wired};
use machines_measure::combinators::Arrow;
use machines_measure::{Audio, Runner};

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
fn ten_thousand_steps_allocate_nothing() {
    let before = taken();
    let counted = vec![0u8; 1];
    assert_eq!(taken() - before, 1, "the counter sees an allocation");
    drop(counted);

    let input = tone(10_000);
    let mut output = vec![0.0; input.len()];
    let mut chain = Box::new(Chain::new());
    let mut audio = Runner::<Audio>::default();
    let before = taken();
    audio.run(&mut *chain, &input, &mut output);
    assert_eq!(taken() - before, 0);
}
