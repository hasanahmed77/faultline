//! Repeatable random numbers. The lesson is in `docs/lessons/FL-101-seeded-rng.md`.

/// A random number generator that always gives the same numbers for the same seed.
///
/// It uses SplitMix64, which is fast and simple but **not** safe for passwords or keys.
#[derive(Debug, Clone)]
pub struct Rng {
    #[allow(dead_code)] // FL-101: remove this line once `next_u64` uses the state.
    state: u64,
}

impl Rng {
    /// Creates a generator that starts from `seed`.
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    /// Returns the next random number and moves the generator forward.
    pub fn next_u64(&mut self) -> u64 {
        todo!("FL-101: follow the five SplitMix64 steps in the lesson")
    }

    /// Returns a random number from 0 up to, but not including, `limit`.
    ///
    /// # Panics
    ///
    /// Panics with "limit must be greater than zero" if `limit` is 0.
    pub fn below(&mut self, limit: u64) -> u64 {
        todo!("FL-101: return a number below {limit}")
    }

    /// Returns `true` about `percent` times out of 100.
    ///
    /// 0 is never true, and 100 is always true.
    pub fn chance(&mut self, percent: u64) -> bool {
        todo!("FL-101: be true {percent}% of the time")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_generator_starts_from_its_seed() {
        assert_eq!(Rng::new(7).state, 7);
    }
}
