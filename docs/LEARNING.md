# Learning map

Each story teaches a little Rust and one systems idea, and you use both straight away. Read only what the
current story needs. The main reference is [The Rust Book](https://doc.rust-lang.org/book/) (free).

| Story | Rust | Systems idea | Book chapters |
|---|---|---|---|
| FL-001 | `cargo`, crates, modules, tests | Why builds are reproducible | 1, 7, 11 |
| FL-101 | Variables, integers, structs, `impl`, `&mut self` | Pseudo-random numbers and seeds | 3, 5 |
| FL-102 | Ownership, `Option`, traits such as `Ord`, `BinaryHeap` | Simulated time and event ordering | 4, 6, 10 |
| FL-103 | Enums, `match`, defining traits | State machines without side effects | 6, 10 |
| FL-104 | Borrowing, `Vec`, `BTreeMap`, iterators | Unreliable networks | 4, 8, 13 |
| FL-105 | Generics, comparing values, property tests | Determinism as a testable rule | 10, 11 |
| FL-106 | `Result`, the `?` operator, a binary | Errors and exit codes | 9, 12 |

Lifetimes, async, threads and macros can wait. This design doesn't need them yet.

## How to know you understand something

1. Predict what the code will do before you run it.
2. Change one line and predict what breaks.
3. Explain it aloud, with the code closed, to someone who doesn't know it.
4. Come back a week later and do number 3 again.

If number 3 fails, the story isn't done, even when CI is green.

## Skills that carry into your job

| At work | Practised here by |
|---|---|
| Turning a vague request into a plan | Predict step, design notes |
| Estimating and saying early when you're wrong | Estimated against actual hours |
| Reviewing and being reviewed | Every PR |
| Debugging code you didn't write | Bug drills |
| Owning problems after release | Postmortems and regression seeds |
