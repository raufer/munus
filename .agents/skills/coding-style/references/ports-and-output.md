# Ports, the clock and the one output

How code reaches what is outside it: a program, a file, a variable, the
clock, the two streams. The rules are the root hub's, on ports (`PORT-001`),
on unit tests and on the one output (`OUT-001`). This file says how to meet
them.

## What the code reaches is a trait, passed in as one value

Name what the code needs of the outside as a trait, and take one value of it
as a parameter. The program passes the real one; a test passes a fake.

| Port on `main` | The trait | The real one | Who passes it |
|---|---|---|---|
| what a stage asks of the machine | `System` in `tools/xtask/src/system.rs` | `OsSystem` | `tools/xtask/src/main.rs` |
| how long a leaf may run | `Clock` in `crates/cli/cli/src/answer.rs` | `SystemClock` | `crates/hosts/munus/src/main.rs` |

Read `System`: one trait holds every way a stage touches the machine (run a
program, read, write, list and remove files, read a variable, read the
clock), each method documented, each failure a value. Then read
`crates/hosts/munus/src/main.rs`: the host hands the process's arguments,
its variables and the clock to the crate below, and does nothing else, as
`crates/hosts/AGENTS.md` asks.

When a crate needs a port that the plane's layers name, its place is the
layer `ports`: load [`architecture`](../../architecture/SKILL.md).

## No global slot

`PORT-001` refuses state that a caller cannot pass in: a `static mut`, a
`static` of a `Mutex`, `RwLock`, a cell, a `OnceLock`, a `LazyLock` or an
atomic, and `thread_local!`. Its cases are in
`tools/xtask/src/rules/ast-grep/tests/port-001-test.yml`. Keep such state in
a field of the value that is passed in. A constant is not state: `const` and
an immutable `static` of plain data pass.

## The clock and sleep

`clippy.toml` disallows `Instant::now`, `SystemTime::now` and
`thread::sleep`. Take the time as a value, or a port that gives it:

- the kernel takes the time as a value in each call, and keeps nothing
  between calls (`crates/contexts/plane/domain/kernel/AGENTS.md`);
- `cli` waits on its `Clock`, which a test replaces;
- `xtask` reads the time through `System::now`, only for its notes.

A place that must call one of these methods says why with `#[expect]` on the
item, as `sums-and-failure.md` shows.

## The one output

Each program has one place that writes its streams, and nothing else
writes. `print!`, `println!`, `eprint!`, `eprintln!`, `dbg!`, `std::io::stdout`
and `std::io::stderr` are refused everywhere else.

- `munus`: only `crates/cli/cli/src/write.rs` writes either stream, and its
  `#[expect]` names `OUT-001`. `crates/cli/AGENTS.md` holds the contract of
  what it writes.
- `xtask`: a stage only decides and returns an `Outcome`; `run` in
  `tools/xtask/src/lib.rs` takes the two streams as parameters and alone
  prints and exits.

So a function that would print returns what it would print, and its caller
decides. A test then reads the value, never a stream.

## A stage of `verify`

A stage is the pattern that most code of `tools/xtask` follows. Read
`tools/xtask/src/stages/reuse.rs`, a small one, then
`tools/xtask/src/stages/guides/mod.rs`:

1. `decide` says whether the change concerns the stage, and when it does
   not, `Decision::Skip` carries the sentence that the note prints.
2. `run` reaches the machine only through `system`, and returns an
   `Outcome` of findings and tool failures.
3. A tool's report is read into findings in the stage's own module.
4. The stage is one entry of `stages::standard` in
   `tools/xtask/src/stages/mod.rs`, and is reached from nowhere else.
