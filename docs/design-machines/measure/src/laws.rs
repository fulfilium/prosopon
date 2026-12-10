//! The laws a machine keeps, as functions a test calls with its own machines and inputs. Rust cannot state an
//! equation in a trait bound, so a machine shows it is one by passing these.

use std::fmt::Debug;

use crate::{Machine, Reset, Runner};

/// After any steps, `reset` gives a machine that answers as one just made: the same outputs, and the same
/// observation (its reading, or `()`) after each step.
pub fn reset_is_fresh<M, R>(
    make: impl Fn() -> M,
    observe: impl Fn(&M) -> R,
    before: &[M::In],
    after: &[M::In],
) where
    M: Machine + Reset,
    M::In: Copy,
    M::Out: PartialEq + Debug,
    R: PartialEq + Debug,
{
    let (mut used, mut fresh) = (make(), make());
    let mut runner = Runner::default();
    for x in before {
        runner.step(&mut used, *x);
    }
    used.reset();
    let mut again = Runner::default();
    for x in after {
        assert_eq!(runner.step(&mut used, *x), again.step(&mut fresh, *x));
        assert_eq!(observe(&used), observe(&fresh));
    }
}
