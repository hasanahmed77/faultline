# How we work

This keeps what worked in ketjet: stories, sprints, a definition of done, retrospectives and honest
results. It changes what the evidence says was missing.

## What changes from ketjet

| In ketjet | Here | Why |
|---|---|---|
| The last 60 merged PRs had 0 reviews, and half merged within about 50 minutes | Every PR gets a written review, and every comment gets a fix or a reasoned reply | Giving and taking review is daily work on a team |
| All 17 sprints were planned at the start | Two sprints in detail, later work as rough milestones | Early plans go stale, and replanning is a skill |
| Sprint reports grew to 15–19 KB | One page per sprint | A page nobody reads isn't documentation |
| Outreach and the write-up waited for the last sprint | Something to show outsiders after each milestone | Feedback is most useful while it can change the design |
| "Done" meant tested and documented | "Done" also means you can explain it with the code closed | This project is for understanding, not only shipping |

## Who does what

| Mustakim | Claude |
|---|---|
| Owns the design, estimates and priorities | Asks questions and challenges the reasoning |
| Writes all simulator, Raft and storage code | Writes lessons and exercise tests, never the solution unless asked |
| Writes extra tests for each story | Reviews every PR like a strict senior engineer |
| Decides what merges | Handles chores such as CI, on request |

**When stuck:** try for 30 minutes, then ask for a hint. Hints go in order: a question, then the concept,
then a similar example, then the answer.

## A story, start to finish

1. **Pick** one story. Only one is in progress at a time.
2. **Predict.** Before coding, comment on the issue: your approach in 3 to 5 sentences, your estimate in
   hours, and what you expect to be hard.
3. **Branch:** `feat/FL-101-seeded-rng`.
4. **Red:** remove `#[ignore]` from the story's tests and watch them fail.
5. **Green:** make them pass with the simplest code that works.
6. **Refactor**, then add at least one test of your own.
7. **Read your own diff** and comment on anything you'd question in someone else's.
8. **Open the PR.** Ask for a review. Reply to every comment.
9. **Explain back**, with the code closed: answer the story's questions in `docs/notes/FL-101.md`.
10. **Merge**, then record actual hours against the estimate.

## Definition of ready

The story has a user, testable acceptance criteria, explain-back questions, and is 5 points or fewer.

## Definition of done

- [ ] Acceptance criteria met, and CI is green
- [ ] The right tests exist (see below), including one you designed
- [ ] Review comments are all resolved
- [ ] Explain-back is written in your own words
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
- The first two sprints measure your pace. Don't judge the estimates before then.
- **Bug drill:** once per sprint, Claude plants a bug on a branch and you find it from the failing test.
- **Retrospective:** one thing to keep, one to change, and one experiment with an owner.

## Writing things down

- **Design note:** before any change that is hard to undo, write one page with the problem, two or more
  options, the choice, and what it costs.
- **Postmortem:** when a bug reaches `main`, write what happened, why the tests missed it, and what now
  catches it. No blame.
