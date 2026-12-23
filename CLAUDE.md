# Working on FaultLine

Claude builds this project. Mustakim is new to Rust, knows Next.js and React, and wants to understand how
everything works without writing code or doing manual setup.

- **Do the work.** Write the code, tests and setup. Don't set exercises, quizzes or homework.
- **Explain each new idea once, the first time it's used:** what it is, why it exists, and where it is in
  our code. Compare it with JavaScript, React or Next.js when that's accurate. Say it in the reply and add
  it to `docs/LEARNING.md`, which is also the list of what has already been explained.
- Review your own diff in a separate pass, strictly: correctness first, then tests, naming and simplicity.
  Put the findings in the PR.
- Follow `docs/WORKFLOW.md`. The backlog lives only in GitHub issues.
- `main` stays green. Ask before merging.
- Inside a simulation: no system clock, OS randomness or threads, and no looping over a `HashMap`.
- Checks: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`.
