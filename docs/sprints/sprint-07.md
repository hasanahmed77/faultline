# Sprint 7: the website

**Goal:** the same Rust code runs in a web page, where visitors crash servers and watch the others recover.

**Demo:** send someone a link. They crash the leader and see their value survive, without installing anything.

| Story | Points | Order |
|---|---|---|
| FL-601 Crash a server in a web page | 5 | 1 |
| FL-602 See the messages, and save a value | 5 | 2 |
| FL-603 Cut the network and rewind time | 5 | 3 |
| FL-605 Explain the page in three steps | 3 | 4 |
| FL-604 Put it online, and share a run as a link | 3 | 5 |

**Added during the sprint:** FL-605. The first person who tried the page didn't know what was going on, or what the dots were. There's no point in
putting a page online that needs someone next to it to explain it.

**Main risk:** 18 points is more than the 13 of the last sprint. FL-603 can move to the next one, because the demo works without it.

## Review

**Goal met.** The page is at https://hasanahmed77.github.io/faultline/, and a link replays exactly what someone did. All five stories are done, 21
points.

## Retrospective

- **Keep:** looking at pictures of the page as a visitor would. That showed problems which no test was looking for, such as a guide that talked about
  blue squares before there were any.
- **Change:** show a page to someone who doesn't know it after the first story, and not after the third.
- **Try:** test in the same place as real life. The browser tests served the page at the top of a site until the last story, although it's
  published in a folder.
