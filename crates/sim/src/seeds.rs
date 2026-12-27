//! Lets the same tests run with other seeds.

use std::env;
use std::ops::Range;

/// If this environment variable holds a number, tests add it to all their seeds.
pub const SEED_OFFSET: &str = "FAULTLINE_SEED_OFFSET";

/// Returns the seeds that a test should run. Normally that's `usual`, so that every run is the same. The
/// nightly runs move it, to try seeds that nobody has tried before.
///
/// # Panics
///
/// Panics if [`SEED_OFFSET`] isn't a number. Ignoring it would run the usual seeds and look like a success.
pub fn seeds(usual: Range<u64>) -> Range<u64> {
    match env::var(SEED_OFFSET) {
        Ok(offset) => shift(usual, &offset),
        Err(_) => usual,
    }
}

fn shift(usual: Range<u64>, offset: &str) -> Range<u64> {
    let offset: u64 = offset
        .parse()
        .unwrap_or_else(|_| panic!("{SEED_OFFSET} must be a whole number, not '{offset}'"));
    usual.start + offset..usual.end + offset
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_offset_moves_every_seed() {
        assert_eq!(shift(200..400, "7000000"), 7_000_200..7_000_400);
    }

    #[test]
    #[should_panic(expected = "must be a whole number, not '12x'")]
    fn an_offset_that_is_not_a_number_is_not_ignored() {
        shift(0..1, "12x");
    }
}
