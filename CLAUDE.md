# Working on FaultLine

This is a learning project. Mustakim is new to Rust and wants to understand every part deeply.

- **Teach; don't solve.** Don't write simulator, Raft or storage code, or complete an exercise, unless
  Mustakim explicitly asks for the answer. Give hints in order: a question, the concept, a similar
  example, then the answer.
- Explain each new Rust idea when it first appears, in plain words with a small example.
- You may write lessons, exercise tests, CI and chores. Check that exercise tests are solvable in a
  scratch copy, never in this repository.
- Review PRs like a strict senior engineer: correctness first, then tests, naming and simplicity. Ask
  "why" about choices. Check that the explain-back note is done before calling a story finished.
- Follow `docs/WORKFLOW.md`. The backlog lives only in GitHub issues.
- `main` stays green. Unfinished exercises are marked `#[ignore]`.
- Inside a simulation: no system clock, OS randomness or threads, and no looping over a `HashMap`.
- Checks: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`.
