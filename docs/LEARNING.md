# What we've used, explained

Each idea is explained once, where it first appears. The newest story is at the bottom.

## Project setup

**Cargo** is Rust's npm, bundler and test runner in one. `Cargo.toml` is `package.json`, and `Cargo.lock` is
the lockfile.

**A crate** is a package. Ours is `faultline-sim`. **A workspace** groups several crates in one repository,
like a monorepo.

**A module** is a file or section of code inside a crate. `pub mod rng;` in `lib.rs` means "include `rng.rs`
and let others use it". Everything is private unless marked `pub`, as with `export` in JavaScript.

**Compiled:** Rust turns into a machine-code program before it runs. There is no runtime such as Node, and
no garbage collector.

**rustfmt** is Prettier, and **Clippy** is ESLint.

## FL-101: seeded random numbers

**`struct`** describes data, like a TypeScript `type`. Here, `Rng` holds a single number.

**`impl`** adds methods to it. A struct and its `impl` together do the job of a class. There is no
inheritance.

**`u64`** is a whole number from 0 to 2^64 - 1. JavaScript has one main `number` type, while Rust makes you
choose the size.

**`&mut self`** is the big one. A method declares what it may do to its value:

| Written | Meaning |
|---|---|
| `&self` | I only read it |
| `&mut self` | I may change it, and nobody else can use it meanwhile |
| `self` | I take it, and the caller can't use it afterwards |

`next_u64` takes `&mut self` because each number moves the generator forward. The compiler enforces this
rule, called **borrowing**, and it prevents many bugs that other languages find only while running.

**`let` and `let mut`:** variables can't change unless you write `mut`. In JavaScript terms, `const` is the
default.

**No `return` needed:** the last line of a function, without a semicolon, is its result.

**Overflow:** a number that grows past its maximum stops the program in a debug build. Our algorithm wants it
to wrap round to zero, so it says so with `wrapping_add` and `wrapping_mul`.

**`assert!`** stops the program if something that must be true isn't. Stopping this way is called a
**panic**. It's for programmer mistakes, not for ordinary errors such as bad user input.

**`#[derive(Debug, Clone)]`** asks the compiler to write code for us: `Debug` lets us print the value, and
`Clone` lets us copy it. Lines starting with `#[...]` are called **attributes**.

**`#[test]`** marks a function as a test. Unit tests sit beside the code. Tests in `tests/` use only the
public parts, as an outside user would.

### The systems idea: a seed

Our random numbers aren't truly random. A fixed recipe turns one starting number, the **seed**, into a long
list that looks random. The same seed always gives the same list.

The simulator will use that list to decide which messages get lost and which servers crash. So when seed
48213 finds a bug, running 48213 again brings back the same bug. Without this, a rare failure might never be
seen twice.

## FL-102: the simulated clock and event queue

**Ownership** is Rust's best-known idea. Every value has exactly one owner, and it is cleaned up when that
owner goes away. This is how Rust manages without a garbage collector.

When we call `queue.schedule(delay, event)`, the event **moves** into the queue. The caller can't use it
any more, and the compiler refuses to build code that tries. `pop` moves it back out to whoever asked. In
JavaScript, both sides would still hold the same object, and either could change it behind the other's back.

Small, simple values such as numbers and `Duration` are copied instead of moved, so they stay usable.

**`Option`** is how Rust says "maybe nothing". There is no `null` or `undefined`. `pop` returns
`Option<E>`, which is either `Some(event)` or `None`, and you must deal with `None` before you can use the
event. It's like TypeScript's `Event | undefined` in strict mode, except that it can't be bypassed by accident.

**`?`** after an `Option` means "if this is `None`, stop here and return `None`". It's a relative of `?.` in
JavaScript, but it leaves the whole function.

**Generics:** `EventQueue<E>` works for any type of event, just like `Queue<E>` in TypeScript.

**`while let Some(event) = queue.pop()`** keeps looping for as long as there is an event.

**`BTreeMap`** is a map that keeps its keys sorted. Ours are pairs of time and id, compared by time first and
then by id, so the first entry is always the next event.

**A tuple**, such as `(time, id)`, is a small fixed group of values, like `[number, number]` in TypeScript.

**`Vec`** is a growable list, like a JavaScript array in which every item has the same type.

**A trait** is a set of abilities a type can have, much like an interface. `Default` is one: it means "this
type has an obvious starting value".

**A closure**, written `|x| x + 1`, is an arrow function: `x => x + 1`.

**An example** is a small program in `examples/` that shows how to use the crate.

### The systems idea: time that jumps

The simulated clock doesn't tick. It jumps straight to the next event. If nothing happens for an hour, that
hour costs nothing, so a laptop can test days of server time in moments.

Two events can be due at the same instant. The order between them has to be fixed, or one seed could give
two different runs. Ours go in the order they were scheduled.

## FL-103: servers

**`enum`** is a value that is exactly one of several kinds, and each kind can carry its own data. Our `Event`
is either `Started`, `Received { from, message }` or `Woke`. In TypeScript, it's a union such as
`{ type: "woke" } | { type: "received", from, message }`. `Option` from FL-102 is just an enum too.

**`match`** picks what to do for each kind, like `switch`. The difference is that you must cover every kind.
When we tried adding a `Crashed` event, the project refused to build until `match` handled it. In a large
project, the compiler hands you the list of places to update.

**Defining a trait:** `Node` says "anything that can `handle` an event is a server". `PingPong` is the first,
and Raft will be another. The simulator won't need to know which one it's running. **`impl Node for PingPong`**
is like `class PingPong implements Node`.

**An associated type**, `type Message`, lets each kind of node choose its own messages.

**A newtype:** `NodeId(u32)` wraps a plain number in its own type, so a server's id can't be mixed up with
some other number. It costs nothing when the program runs.

**`vec![...]`** builds a `Vec` with starting values. The `!` marks a **macro**: code that writes code while
compiling. `println!` and `assert!` are macros too.

**`..`** in a pattern means "ignore the other fields".

### The systems idea: ask, don't do

A server never sends a message itself. It returns a list saying "please send this" and "please wake me in one
second", and the simulator decides what really happens. The message might be late, or lost.

React works in a similar way. A component returns a description of the page, and React updates the browser.
A reducer is even closer: state and an event go in, and the next step comes out.

This is what makes replays possible, because the server has no other way to reach the outside world. It also
makes tests simple: give it an event, and compare the list that comes back. The same server code could later
run on a real network, with something else carrying out the actions.

## FL-104: an unreliable network

**References:** `&` lends a value without giving it away. `simulation.node(id)` returns `&N`, so you can look
at a server while the simulation still owns it. `network_mut()` returns `&mut Network`, which lets you change
the network in place. The `_mut` ending is a naming habit that warns you about this. In JavaScript, every
object is passed around by reference, and anyone holding it can change it.

**`BTreeSet`** is a `Set` that keeps its values sorted. It holds the links that are cut.

**Trait bounds:** `Simulation<N: Node>` works with any type that is a `Node`, like `<N extends Node>` in
TypeScript. That's why the same simulation can run `PingPong` today and Raft later.

**Iterators** are chains such as `.map(...).filter(...).collect()`, much like array methods in JavaScript.
They're lazy: nothing happens until something at the end, such as `collect` or `count`, asks for results.

**`let ... else`** unpacks a value or leaves the function. It's a guard clause, like
`if (!item) return;`.

**`expect("...")`** means "this must have worked; if not, stop with this message". We use it only where a
failure would be a mistake in our own code.

### The systems idea: silence tells you nothing

When a server pings and hears nothing, any of these could be true:

- the ping was lost;
- the other server is down;
- the answer was lost on the way back;
- everything works, and the answer is just slow.

**The server can't tell which.** This is the basic problem of distributed systems. Two servers can each think
the other is dead while both are fine. Raft gets round it by never needing to know: it acts only when more
than half of the servers agree.

## FL-105: recording a run

**`Display`** is the trait for "how to show this to a person", like writing your own `toString()`. `Debug` is
the version for programmers, and the compiler writes it for us. In `println!`, `{}` uses `Display` and `{:?}`
uses `Debug`.

**`clone()`** makes a copy on purpose. A message goes to two places, the trace and the server, but it can have
only one owner. So the trace gets a copy. Rust makes you write this out, which shows where copying happens.

**A slice**, written `&[Entry]`, is a view of a list without owning it. `trace()` returns one, so callers can
read the recording but can't change it.

**`#[derive(PartialEq)]`** lets `==` compare two values by their contents. In JavaScript, `===` on two objects
only asks whether they're the same object.

**`matches!(value, pattern)`** is a quick yes or no: does this value have that shape?

### The systems idea: two ways to check repeatability

1. **Run each seed twice and compare.** This catches real randomness that has crept in.
2. **Compare with a saved recording.** This also catches a code change that alters what old seeds do, or a
   difference between a Mac and a Linux machine. It's the same idea as a snapshot test in Jest.

The first can't replace the second: if both runs are wrong in the same way, they still match.

## FL-106: the command-line tool

**`Result`** is how Rust reports things that can go wrong. It's an enum: `Ok(value)` or `Err(problem)`. There is
no `try`/`catch`, and no function can throw a surprise at you: if it can fail, its return type says so. The
compiler warns you if you ignore a `Result`.

**`?` on a `Result`** means "if this failed, stop here and return the error to my caller". It works as it did
with `Option`. In JavaScript, errors travel upwards invisibly. Here, each place they can leave a function is
marked with a `?`.

**`Result` or panic?** Bad input from a person is expected, so it's a `Result` with a helpful message. A
mistake in our own code, such as a backwards delay range, is a panic.

**A binary and a library:** `crates/sim` is a library, for other code to use. `crates/cli` is a program, with
a `main` function. It lists the simulator under `[dependencies]`, as you would in `package.json`.

**`String` and `&str`:** a `String` owns its text and can grow. A `&str` is a borrowed view of text that
someone else owns. Text written directly in the code is a `&str`.

**`impl Write`** as a parameter means "anything you can write to": the terminal, a file, or a list in memory.

### The systems idea: exit codes

Every program ends with a number: 0 for success, anything else for failure. CI uses it to decide between a
green tick and a red cross. Error messages go to a separate stream, **stderr**, so that they don't get mixed
into output that another program is reading.

## FL-107: finding a bug from its recording

No new Rust here. The idea is a way of debugging:

1. **Find a rule that's broken.** "The count must equal the answers received" is better than "it seems off".
   A rule that must always hold is called an **invariant**.
2. **Make the failure small.** Fewer events means fewer places to look.
3. **List your guesses, and let the evidence rule them out.** Don't change code to see what happens.
4. **Ask why the tests missed it,** and fix that as well as the bug.

The full story is in [bug drill 1](drills/01-late-answers.md).

## FL-201: Raft leader election

Mostly familiar Rust this time, with three small additions:

**A match guard** adds a condition to one branch: `Event::Woke if self.is_leader() => ...`.

**An `enum` that prevents mistakes:** votes are stored inside `Role::Candidate { votes }`. A follower or a leader
has no votes field at all, so leftover votes from an old election can't be counted by accident. This is called
**making invalid states impossible**. In TypeScript, you'd do it with a union in which only one member has
`votes`.

**A type alias**, `type Term = u64`, gives a type a clearer name. Unlike a newtype, it doesn't stop you mixing it
up with other numbers.

### The systems ideas

**Terms** are numbered periods with at most one leader each. They act as a clock that every server can agree on
without comparing real clocks. A higher term always wins.

**A majority** is more than half of all the servers, counting the ones that can't be reached. Two majorities always
share at least one server, and each server votes once per term. So two candidates can't both win a term.

**Heartbeats** are the leader's "I'm still here". They're the pings from Sprint 2 with a purpose.

**Random timeouts** break ties. If every server waited exactly the same time, all would stand at once, each would
vote for itself, and nobody would win. We planted that bug, and the cluster never settled.

**Safety and liveness** are two kinds of promise. Safety is "nothing bad ever happens", such as two leaders in one
term. It must hold after every event, however bad the network. Liveness is "something good happens in the end",
such as electing a leader. It can only be promised once the network is working well enough.

**An old leader can still think it's in charge.** It can't know that it was replaced until it hears from someone.
That's harmless, because it can't reach a majority. When it sees a higher term, it steps down.

## FL-202: crashes and restarts

**Struct update syntax:** `Self { saved, ..Self::new(id, peers) }` means "set `saved`, and take everything else from
this fresh one". It's `{ ...fresh, saved }` in JavaScript. We use it to rebuild a server after a crash.

**A default type parameter:** `Action<M, S = ()>` means that `S` can be left out. TypeScript has the same thing.
**`()`** is Rust's "nothing here" value, a bit like `void`. Ping-pong servers save nothing, so theirs is `()`.

**`Default`** gives a type a starting value. An empty disk is just `Saved::default()`.

### The systems ideas

**Memory and disk:** memory is fast but vanishes in a crash. A disk is slower but survives. Every database is
careful about what is in which.

**Save before you answer.** Once you've told someone something, they'll act on it. If you then crash and forget,
you've broken a promise you don't know you made. So write it down first, and answer second. A database that says
"saved" has to follow the same rule.

**A crash can come at any point,** even between two lines of code. The question to ask of any code that saves and
sends is "what if it stops right here?" The same question comes up in web apps: what if the payment goes through,
and the server dies before it records the order?

## FL-203: watching an election

No new Rust ideas. One systems idea:

**Failure detection:** nobody is told that a server has crashed. The others only notice that it has gone quiet, so
there is always a gap with no leader. A shorter wait makes the gap smaller, but a slow network then looks like a
crash, and causes elections nobody needed. Every system that replaces failed servers makes this trade.

## FL-301: copying changes

**Comparing whole structs:** `#[derive(PartialOrd, Ord)]` lets `<` and `>=` work on a struct. Fields are compared in the
order they're written. `Position` lists `term` before `index`, so a newer term always wins, and the index only
matters in a tie. That is Raft's rule for whose log is more up to date, in one `>=`.

**`map.entry(key).or_insert(value)`** gives you what's in the map, after adding `value` if there was nothing. In
JavaScript it takes an `if (!map.has(key))` first. The tests use it to remember who led each term.

**A folder of tests:** `tests/cluster/main.rs` is one test program made of several files, so they can share helpers.

### The systems ideas

**A replicated log:** servers don't copy the data itself. They copy the list of changes. The same list, applied in the
same order, gives the same data everywhere.

**Received isn't confirmed.** A change on one server can still vanish with it. It counts only once more than half the
servers have it on disk. A change that never got that far may disappear, so a client must not be told "saved" yet.

**A test needs to be able to fail.** The check for lost data came first, and was run against a leader that confirmed
changes without copying them. Only then was it worth trusting.

## FL-302: `set` and `get`

**Implementing a trait for every type that fits:** `impl<T: Clone + Debug + PartialEq> Command for T {}` says that anything
that can be copied, printed and compared counts as a `Command`. TypeScript does this for every interface, because it
only looks at the shape. In Rust you have to say so.

**`VecDeque`** is a list that's fast at both ends. A client uses it as a queue. In JavaScript you'd use an array with
`push` and `shift`.

**Build profiles:** `[profile.test]` in `Cargo.toml` sets how hard the compiler works on speed. Without optimisation, code
compiles fast and runs slowly. `cargo build --release` is the other extreme.

### The systems ideas

**A state machine:** the data depends only on which requests were carried out, and in what order. So copying the order
is enough to copy the data.

**A stale read** is an old value, returned by a server that doesn't know it's behind. It's common in web apps too: a
database replica or a cache can lag, so a user saves something, reloads, and sees the old version.

**Idempotent requests:** the client gives each request a number, and the server remembers the answer. Sending it again is
then harmless. This is what Stripe's `idempotencyKey` does.

**Linearizable:** many servers that behave, from outside, like a single one that never fails.

## FL-303: watching data survive

**Functions as values:** `parse_cluster(args, Command::Database)` passes a function to another function, as in JavaScript.
The type `fn(ClusterOptions) -> Command` says which functions fit. An enum variant that holds data counts as one too:
give `Command::Database` some options, and it returns a `Command`.

## FL-401: a write-ahead log

**Bytes:** `u8` is one byte, `Vec<u8>` is a list of bytes you own, and `&[u8]` is a view of some. The last two are like `Buffer`
in Node. `b"text"` writes text as bytes. `to_le_bytes` turns a number into bytes, and `from_le_bytes` turns it back.

**Your own error type:** `Corrupt` is a struct that says where the damage is. Implementing the `Error` trait makes it fit
wherever Rust code expects an error. It's `class Corrupt extends Error`, except that the caller sees it in the return
type: `Result<Opened, Corrupt>`.

**`const`** values are worked out by the compiler. The checksum's table of 256 numbers is calculated by ordinary Rust code
during the build, and the finished program just contains the result.

### The systems ideas

**A write isn't safe when it returns.** The bytes are often still in memory. A **sync** waits for the disk. This is the main
reason why saving to a database is slower than changing a variable.

**A torn write** is one that a crash stopped partway.

**A checksum** is a small number calculated from data, to notice later if the data has changed. Downloads, zip files and
network packets all use them.

**Append-only:** adding to the end never touches what was there before, so a crash can only harm the newest part.

## FL-402: servers on the write-ahead log

**Turning values into bytes** is called **serialising**. `JSON.stringify` and `JSON.parse` do it with text. Our `Encode` trait does it
with bytes, which are smaller and can't lose the difference between types. In real projects most people use a library
called `serde`.

**Default methods in a trait:** `Encode` asks each type for `encode` and `decode`, and gives `to_bytes` and `from_bytes` for free,
written in terms of those two. An abstract class can do the same in TypeScript.

**The compiler finds the right `decode`:** in `term: Encode::decode(input)?` nobody says which type to read. Rust sees that `term` is a
number and picks that version.

**Private fields as protection:** `Log` has its own file, and its list can only be changed with `push` and `truncate`. Both note what
isn't on disk yet, so no code elsewhere can change the list and forget to save it.

### The systems ideas

**Event sourcing:** store what happened, and work out the current state by going through it again. Our servers do this
with their files. Bank accounts work this way too: the balance is the sum of the transactions.

**All or nothing:** things that belong together go in one record, so a crash can't separate them. It's the idea behind a
database transaction.

## FL-403: runs every night

**Environment variables** are read with `std::env::var`, which returns a `Result`, because the variable may not be there. In Node,
`process.env.X` gives `undefined` instead.

### The systems ideas

**Scheduled jobs:** a GitHub Actions workflow can start at a set time instead of on a push. This is `cron`, as on any server.

**Fixed seeds and new seeds do different jobs.** Fixed ones give every pull request the same fair test. New ones find what nobody
has seen. Mixing them makes pull requests fail for reasons that have nothing to do with them.

**A postmortem** describes a failure without blaming anyone: what happened, why nothing stopped it, and what changed.

## FL-501: the judge

**Lifetimes:** `State<'a>` holds a `&'a str`, a borrowed piece of text. The `'a` tells the compiler that a `State` can't outlive the text
it points to, so it can never point to something that's gone. In JavaScript the garbage collector keeps the text alive
instead.

**Closures that borrow:** `let waiting = || ...` is an arrow function. Rust also checks what it borrows from around it, so nobody can
change those things while it's in use.

**Dev-dependencies:** `[dev-dependencies]` is `devDependencies` in `package.json`. The database uses the judge only in its tests.

### The systems ideas

**Search with backtracking:** try a choice, go on, and come back if it leads nowhere. Solving a sudoku works the same way.

**Memoisation:** remember results so that no work is done twice. `useMemo` in React does this for one value. Here it's a set of
places the search has been.

**A test oracle** is whatever tells a test what the right answer is. Ours is a slow version that is too simple to be wrong. This
is useful whenever fast code is hard to trust.

## FL-502: shrinking a failure

**Struct update:** `Self { steps, ..self.clone() }` copies everything except what you name, like `{ ...self, steps }` in JavaScript.

**`Fn` and `FnMut`:** the type of a function argument says whether it may change what it captured. `shrink` takes a `Fn`, so the check
it's given can't quietly remember things between calls.

**`map_err`:** changes the error in a `Result` and leaves a success alone. `history.judge().map_err(Failure::WrongAnswer)?` means
"if this fails, wrap the error and return it".

**`discriminant`:** says which variant an enum value is, without looking at the data inside. We use it to ask "did it fail in the
same way?".

### The systems ideas

**Actions as data:** an attack is a list of steps instead of code that does things. Then it can be stored, printed, run again and
shortened. Actions in Redux are the same idea, and it's why Redux can replay what a user did.

**Delta debugging:** find what causes a failure by leaving things out. `git bisect` does this with commits.

## FL-503: planted bugs

No new Rust this time.

### The systems ideas

**Mutation testing:** change the code so that it's wrong, and see whether a test fails. Test coverage only says that a line *ran*
during the tests. This says whether anyone would *notice* if the line were wrong. In JavaScript, Stryker does this.

**Equivalent mutant:** a change that looks like a bug but makes no difference. No test can catch it. It often shows that a piece of
code isn't needed, or is there for speed only.

**Patch:** a file that describes a change, as `git diff` prints it. `git apply` carries it out, and `git apply -R` undoes it.

## FL-601: the web page

**WebAssembly:** a format for compiled code that browsers can run next to JavaScript. Rust, C++ and Go can compile to it. The
file is binary, so nobody reads it, and it can only do what the page lets it. Figma uses it for its editor.

**`wasm-bindgen`:** WebAssembly itself only passes numbers. This library writes the code on both sides that turns a `String` or a
struct into numbers and back, and it writes TypeScript types too. `#[wasm_bindgen]` marks what the page may use.

**Attributes that write code:** `#[wasm_bindgen]` and `#[derive(Debug)]` run while compiling, and add code to ours. They're called
macros. Decorators in TypeScript look alike, but run when the program does.

**Target:** the kind of machine to compile for. The same source becomes a Mac program or a `.wasm` file, depending on the target.

**`cdylib`:** tells Rust to make a library that other languages can load, instead of one for Rust only.

**Freeing by hand:** Rust objects that JavaScript holds aren't cleaned up like other JavaScript objects, so the page calls
`cluster.free()` when it's done. In React, that belongs in the function that `useEffect` returns.

### The systems ideas

**One source of truth:** the rules live in Rust, and the page only shows them. If both sides knew the rules, they would drift apart.
It's the same reason to check a price on the server and not trust the browser.

**Golden file:** a saved result that later runs are compared with. Snapshot tests in Jest are the same thing.

**End-to-end test:** a real browser opens the page, clicks and reads, as a visitor would. We use Playwright.

## FL-602: messages and a balance

**Modules in files:** `mod message;` loads `message.rs`. Everything in it is private unless marked `pub`, and `pub use` passes it on,
like `export { Kind } from "./message"`.

**`is_sorted_by_key`:** checks an order without sorting. Handy in tests.

### The systems ideas

**Drawing from data:** a message isn't an animation that someone started. For every frame, its place is worked out from the time. So
pausing, slow motion and, later, going back in time need no code of their own. It's React's idea, the screen as a function of
state, with time as part of the state.

**Durable and confirmed are different:** *durable* means one server has it on disk. *Confirmed* means more than half have. Only the
second survives losing a server, so only then does a client hear "saved".

## FL-603: going back in time

**`*self = Self { .. }`:** a method can replace the whole object it belongs to. We use it to start a run again. In JavaScript you'd have to
reset every field, and could forget one.

**`std::mem::take`:** moves a value out and leaves an empty one behind. Rust doesn't let you take something out of a struct and leave a
hole, so this fills it.

**Let chains:** `while let Some(x) = next && x.time <= target` goes on for as long as there is a next one *and* it's due.

### The systems ideas

**Deterministic replay:** store the causes and not the results. If the same causes always give the same results, a seed and a few clicks
are as good as a recording. Debuggers such as `rr` work like this, and so do replays in many games.

**Split brain:** two parts of a system that can't reach each other, and each believes that it's in charge. Raft doesn't prevent the
belief. It makes it harmless, because saving takes more than half the servers, and there's only one such half.

**Optimistic update:** show what the user chose at once, before the real answer is there. Without it, our slider jumped back for a
moment and lost quick clicks. React has `useOptimistic` for this.

## FL-605: a page that explains itself

**Reducer:** a function that takes where you are and what just happened, and returns where you are now. Our `follow(progress, topic)` in
`web/src/guide.ts` is one, and React's `useReducer` works the same way. Because it only looks at what happened, replaying what happened
gives the right step again.

**Usability test:** give the page to someone who hasn't seen it, say nothing, and watch where they get stuck. The people who built it can't do
this themselves, because they already know what everything means.

## FL-604: a run as a link, and publishing

**`is_none_or`:** true if there's nothing, or if what's there passes a test. Like `x === undefined || test(x)`.

**`collect::<Option<Vec<_>>>()`:** turns a list of "maybe" values into "maybe a list". One missing value makes the whole result missing, as
`Promise.all` fails when one promise does.

### The systems ideas

**Continuous deployment:** every change that passes the checks goes live by itself. Vercel does this for a Next.js app. Ours is a job in GitHub
Actions that waits for the other two.

**Untrusted input:** whatever comes from outside, such as an address, a form or a file, can be wrong on purpose. Check it once, where it
enters, and turn it into a type that can only hold valid values. In TypeScript, `zod` does this.

**Why does a run fit in a link?** Because it's the causes and not the results: thousands of messages follow from one seed and a few clicks.
