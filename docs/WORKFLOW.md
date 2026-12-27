# How we work

This keeps what worked in ketjet: stories, sprints, a definition of done, retrospectives and honest
results. It changes what the evidence says was missing.

## What changes from ketjet

| In ketjet | Here | Why |
|---|---|---|
| The last 60 merged PRs had 0 reviews, and half merged within about 50 minutes | Every PR gets a written review, and every finding gets a fix or a reason | Review catches what tests miss |
| All 17 sprints were planned at the start | Two sprints in detail, later work as rough milestones | Early plans go stale, and replanning is a skill |
| Sprint reports grew to 15–19 KB | One page per sprint | A page nobody reads isn't documentation |
| Outreach and the write-up waited for the last sprint | Something to show outsiders after each milestone | Feedback is most useful while it can change the design |
| "Done" meant tested and documented | "Done" also means every new idea has been explained in plain words | This project is for understanding, not only shipping |

## Who does what

| Mustakim | Claude |
|---|---|
| Sets priorities and makes the product decisions | Designs, writes and tests the code |
| Asks "why?" until the answer makes sense | Explains each new Rust or systems idea the first time it's used |
| Decides what merges | Reviews every PR in a separate pass and writes down what it found |

## A story, start to finish

1. **Pick** one story. Only one is in progress at a time.
2. **Branch:** `feat/FL-101-seeded-rng`.
3. **Red, green, refactor:** a failing test, the simplest code that passes, then a clean-up.
4. **Review** the diff separately from writing it, and record what was found in the PR.
5. **Explain:** add each new idea to [LEARNING.md](LEARNING.md), and tell Mustakim about it in plain words.
6. **Merge** once CI is green and Mustakim agrees.

## Definition of ready

The story has a user, testable acceptance criteria, and is 5 points or fewer.

## Definition of done

- [ ] Acceptance criteria met, and CI is green
- [ ] The right tests exist (see below)
- [ ] Review findings are all resolved
- [ ] New ideas are in LEARNING.md and have been explained
- [ ] Docs that the change made wrong are fixed

## Which test, when

| Test | Use it for | From |
|---|---|---|
| Unit | One function or type | Sprint 1 |
| Integration | Parts working together through the public API | Sprint 1 |
| Property | Rules that hold for every seed, such as "same seed, same trace" | Sprint 2 |
| Simulation | A whole cluster under faults, over many seeds | M2 |
| Regression | Every bug we fix: its seed joins the suite for good | From the first bug |
| End to end | The web page in a real browser | M4 |

Checks on every PR should finish within 5 minutes. Longer fault runs go in a nightly job.

## Sprints

- Two weeks, one goal, and a demo that shows the goal working.
- Unfinished work goes back to the backlog. A sprint isn't stretched to fit it.
- **Bug drill:** once per sprint, plant a few bugs that no test was written for, and note how many are caught at the first try.
  Real bugs join [bugs/](../bugs), and each one that got away gets a test.
- **Retrospective:** one thing to keep, one to change, and one experiment with an owner.

## Writing things down

- **Design note:** before any change that is hard to undo, write one page with the problem, two or more
  options, the choice, and what it costs.
- **Postmortem:** when a bug reaches `main`, write what happened, why the tests missed it, and what now
  catches it. No blame.
