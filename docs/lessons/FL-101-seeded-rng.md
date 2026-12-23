# Lesson FL-101: random numbers you can repeat

**You'll build** a random number generator that gives the same numbers every time for the same seed.
**Why it matters:** the simulator asks it every "does this message get lost?" question. If it repeats
exactly, so can every bug.

## The idea

Computers don't need true randomness here. We keep one number, the *state*. Each call changes the state
by a fixed rule, then scrambles it into an output. Same starting state, same outputs, forever.

## Just enough Rust

Here is a different type, so you can see the shapes without seeing the answer:

```rust
pub struct Counter {
    count: u64,              // private: only this module can touch it
}

impl Counter {
    pub fn new(start: u64) -> Self {
        Self { count: start }
    }

    pub fn bump(&mut self) -> u64 {
        self.count += 1;
        self.count           // no semicolon: this value is returned
    }
}

let mut c = Counter::new(5); // without `mut`, bump() won't compile
let x = c.bump();            // 6
```

| You see | It means |
|---|---|
| `u64` | A whole number from 0 to 2^64 - 1 |
| `struct` | Data grouped under a name, like a class with only fields |
| `impl` | The methods that belong to it |
| `&self` | The method may read the value |
| `&mut self` | The method may change the value |
| `let mut` | A variable that may change. Plain `let` may not |
| `x ^ y`, `x >> 30` | Exclusive or, and shift right by 30 bits |

**A trap to meet on purpose:** in a debug build, `u64` arithmetic that goes past the maximum stops the
program. This algorithm *wants* to wrap round to zero, so look up `wrapping_add` and `wrapping_mul`.

## The algorithm: SplitMix64

In plain steps, where all adding and multiplying wraps:

1. Add `0x9E3779B97F4A7C15` to the state, and keep that as the new state.
2. Copy the state into `z`.
3. `z` becomes (`z` xor `z` shifted right 30) times `0xBF58476D1CE4E5B9`.
4. `z` becomes (`z` xor `z` shifted right 27) times `0x94D049BB133111EB`.
5. Return `z` xor `z` shifted right 31.

## Do it

1. Make the branch: `git switch -c feat/FL-101-seeded-rng`
2. Open `crates/sim/src/rng.rs` and `crates/sim/tests/rng.rs`. Read the tests first.
3. Delete the `#[ignore]` line above the first test, run `cargo test`, and read the failure.
4. Implement `next_u64` until it passes. Then do `below`, then `chance`, one test at a time.
5. Remove the `#[allow(dead_code)]` line from `rng.rs`.
6. Add a test of your own. One idea: what should happen if you `clone()` a generator halfway through?
7. Run `cargo fmt`, then `cargo clippy --all-targets`, then `cargo test`.

Compiler errors are long but unusually helpful. Read the first one from the top and ignore the rest.

## Explain back

Close the code and answer in `docs/notes/FL-101.md`:

1. Why does `next_u64` need `&mut self` when a method that only reads needs `&self`?
2. What would go wrong in the simulator if we used the operating system's randomness?
3. Using `%` in `below` makes some results very slightly more likely. Why? Does it matter here?
4. Why must nobody use this generator for passwords?
