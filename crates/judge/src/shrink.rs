//! Makes a failure small enough to understand.

/// How many seeds each shorter list of steps is tried with.
const TRIES: u64 = 40;

/// Removes steps for as long as what's left still fails. Returns the steps that remain, and a seed that
/// makes them fail. `still_fails` runs some steps with a seed.
///
/// Leaving out a step changes all the luck that comes after it, such as how long messages take. So a
/// failure can disappear even though the step had nothing to do with it. That's why each shorter list is
/// tried with several seeds. Every step that remains was needed with all of them.
///
/// It starts by removing large pieces, because most steps usually don't matter, and ends with single ones.
/// This is a simple form of *delta debugging*.
pub fn shrink<T: Clone>(
    steps: &[T],
    mut seed: u64,
    still_fails: impl Fn(&[T], u64) -> bool,
) -> (Vec<T>, u64) {
    let mut steps = steps.to_vec();
    let mut size = steps.len().div_ceil(2).max(1);
    loop {
        let before = steps.len();
        let mut start = 0;
        while start < steps.len() {
            let end = (start + size).min(steps.len());
            let without = [&steps[..start], &steps[end..]].concat();
            let mut seeds = (0..TRIES).map(|more| seed.wrapping_add(more));
            if let Some(found) = seeds.find(|seed| still_fails(&without, *seed)) {
                steps = without;
                seed = found;
            } else {
                start = end;
            }
        }

        if size > 1 {
            size = size.div_ceil(2);
        } else if steps.len() == before {
            return (steps, seed);
        }
        // Otherwise go round again. A step that was needed may not be, now that others are gone.
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    /// Shrinks a failure in which luck plays no part.
    fn small<T: Clone>(steps: &[T], fails: impl Fn(&[T]) -> bool) -> Vec<T> {
        shrink(steps, 0, |steps, _| fails(steps)).0
    }

    #[test]
    fn only_the_steps_that_matter_are_left() {
        let steps: Vec<u32> = (0..100).collect();
        let left = small(&steps, |s| s.contains(&17) && s.contains(&80));
        assert_eq!(left, [17, 80]);
    }

    #[test]
    fn the_order_of_the_steps_is_kept() {
        let left = small(&[1, 2, 3, 1], |s| {
            let two = s.iter().position(|step| *step == 2);
            two.is_some_and(|two| s[two..].contains(&1))
        });
        assert_eq!(left, [2, 1]);
    }

    /// Here 1 can go only once 2 is gone, so going through the steps once isn't enough.
    #[test]
    fn a_step_that_becomes_unnecessary_is_removed_too() {
        let left = small(&[1, 2, 3], |s| {
            s.contains(&3) && (s.contains(&1) || !s.contains(&2))
        });
        assert_eq!(left, [3]);
    }

    #[test]
    fn a_failure_that_needs_no_steps_or_all_of_them_is_fine_too() {
        assert!(small(&[1, 2, 3], |_| true).is_empty());
        assert!(small(&[0; 0], |_| true).is_empty());
        assert_eq!(small(&[1, 2, 3], |s| s.len() == 3), [1, 2, 3]);
    }

    /// The failure needs only step 5, and a seed that depends on how many steps there are.
    #[test]
    fn bad_luck_does_not_keep_a_step_that_is_not_needed() {
        let fails = |s: &[u32], seed: u64| s.contains(&5) && seed % 7 == s.len() as u64 % 7;
        let steps: Vec<u32> = (0..10).collect();
        assert!(fails(&steps, 3));

        let (left, seed) = shrink(&steps, 3, fails);
        assert_eq!(left, [5]);
        assert!(fails(&left, seed));
    }

    /// Going through 1,000 steps one at a time would take 40 tries for almost every step.
    #[test]
    fn large_pieces_are_tried_first() {
        let steps: Vec<u32> = (0..1_000).collect();
        let tried = Cell::new(0);
        let left = small(&steps, |s| {
            tried.set(tried.get() + 1);
            s.contains(&500)
        });
        assert_eq!(left, [500]);
        assert!(tried.get() < 1_000, "tried {} times", tried.get());
    }
}
