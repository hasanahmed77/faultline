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
