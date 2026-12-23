//! Exercises for FL-101. Remove one `#[ignore]` at a time and make that test pass.

use faultline_sim::rng::Rng;

#[test]
#[ignore = "FL-101 exercise"]
fn matches_the_published_algorithm() {
    let mut rng = Rng::new(0);

    assert_eq!(rng.next_u64(), 0xE220_A839_7B1D_CDAF);
    assert_eq!(rng.next_u64(), 0x6E78_9E6A_A1B9_65F4);
    assert_eq!(rng.next_u64(), 0x06C4_5D18_8009_454F);
}

#[test]
#[ignore = "FL-101 exercise"]
fn the_same_seed_gives_the_same_numbers() {
    let mut first = Rng::new(48213);
    let mut second = Rng::new(48213);

    for _ in 0..1_000 {
        assert_eq!(first.next_u64(), second.next_u64());
    }
}

#[test]
#[ignore = "FL-101 exercise"]
fn different_seeds_give_different_numbers() {
    assert_ne!(Rng::new(1).next_u64(), Rng::new(2).next_u64());
}

#[test]
#[ignore = "FL-101 exercise"]
fn below_stays_under_the_limit_and_reaches_every_value() {
    let mut rng = Rng::new(1);
    let mut seen = [false; 6];

    for _ in 0..1_000 {
        let roll = rng.below(6);
        assert!(roll < 6, "{roll} is not below 6");
        seen[roll as usize] = true;
    }

    assert_eq!(seen, [true; 6]);
}

#[test]
#[ignore = "FL-101 exercise"]
#[should_panic(expected = "limit must be greater than zero")]
fn below_zero_is_refused_with_a_clear_message() {
    Rng::new(1).below(0);
}

#[test]
#[ignore = "FL-101 exercise"]
fn chance_respects_its_percentage() {
    let mut rng = Rng::new(1);

    assert!((0..1_000).all(|_| !rng.chance(0)));
    assert!((0..1_000).all(|_| rng.chance(100)));

    let hits = (0..10_000).filter(|_| rng.chance(30)).count();
    assert!((2_700..=3_300).contains(&hits), "30% gave {hits} of 10,000");
}
