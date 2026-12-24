//! Repeatable random numbers, so that a failing run can be replayed from its seed.

use std::time::Duration;

/// A random number generator that always gives the same numbers for the same seed.
///
/// It uses SplitMix64, which is fast and simple but **not** safe for passwords or keys.
#[derive(Debug, Clone)]
pub struct Rng {
    state: u64,
}

impl Rng {
    /// Creates a generator that starts from `seed`.
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    /// Returns the next random number and moves the generator forward.
    pub fn next_u64(&mut self) -> u64 {
        // The constants are part of SplitMix64. Changing one would change every recorded run.
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Returns a random number from 0 up to, but not including, `limit`.
    ///
    /// The remainder makes some results very slightly more likely. For the small limits a simulation
    /// uses, the difference is far too small to matter.
    ///
    /// # Panics
    ///
    /// Panics if `limit` is 0.
    pub fn below(&mut self, limit: u64) -> u64 {
        assert!(limit > 0, "limit must be greater than zero");
        self.next_u64() % limit
    }

    /// Returns `true` about `percent` times out of 100.
    ///
    /// 0 is never true, and 100 is always true. Every call uses exactly one random number, whatever the
    /// percentage, so changing a percentage doesn't shift the numbers that later calls get.
    ///
    /// # Panics
    ///
    /// Panics if `percent` is more than 100.
    pub fn chance(&mut self, percent: u64) -> bool {
        assert!(percent <= 100, "percent must be 100 or less");
        self.below(100) < percent
    }

    /// Returns a random duration from `min` to `max`, both included.
    ///
    /// # Panics
    ///
    /// Panics if `min` is longer than `max`, or they are more than 500 years apart.
    pub fn duration_between(&mut self, min: Duration, max: Duration) -> Duration {
        let spread = max
            .checked_sub(min)
            .expect("min must not be longer than max");
        let spread = u64::try_from(spread.as_nanos()).expect("the range must be under 500 years");
        min + Duration::from_nanos(self.below(spread + 1))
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
