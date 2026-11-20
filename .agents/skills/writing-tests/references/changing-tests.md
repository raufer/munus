# Changing a test

A test that exists is a claim that someone relied on. Changing it costs a
reason that a reviewer reads. This file says what counts as weakening a
test, how a change answers for it, and how snapshots, generated files and a
model's tests are changed.

## What `TEST-016` reads as weakened

`tools/xtask/src/known/weakened.rs` and `tools/xtask/src/known/facts.rs`
state it. In short, against the base:

- **removed:** the base holds a test that the change does not, by its name
  in its file. A rename, or a move to another file, is a removal there.
- **skipped:** in Rust, `#[ignore]`, a `cfg_attr` that gives it, or a
  `#[cfg(…)]` other than `#[cfg(test)]` around it; in a model, a `skip` or
  `xfail` decorator, call or `pytestmark`.
- **loosened:** a test that remains holds fewer oracles, the assertions that
  `facts.rs` lists for each language.

A change to a model's `pyproject.toml` that deselects, ignores or filters
tests, and a `conftest.py` that skips or deselects one, are read the same
way (`tools/xtask/src/known/configured.rs`). A manifest key that switches a
crate's tests off is refused unless the held list `ADMITTED` of
`tools/xtask/src/stages/nextest/switched.rs` names it, and that list is
empty: no trailer admits one.

## How a change answers for it

First ask whether the test is wrong. Most often it is the code. Change a test
only when its claim no longer holds by the specification or a hub, and say
which.

A commit of the branch answers for one test with a `Test-Change` trailer in
the last paragraph of its message: the test's path, `::`, its name in the
file, then the reason in a sentence. `TEST-016`'s fix prints the trailer
with the path and the name filled in, and `tools/AGENTS.md` gives the
command. For a test in a module's `mod tests`, the name includes the module,
in the form of the example in the first lines of `weakened.rs`:
`<path>::tests::<name>`.

A rename needs a trailer for the old name, and its reason says where the
test went.

## Snapshots

The host's tests compare the program's streams and exit class with files in
`crates/hosts/munus/tests/munus/snapshots/`. `crates/hosts/munus/AGENTS.md`
says when they are written again; this is how:

```sh
SNAPSHOTS=overwrite cargo nextest run -p munus   # writes the snapshots again from the program
git diff --stat crates/hosts/munus/tests/munus/snapshots/
```

Read every changed snapshot before you commit it: the diff is the change a
reader of the program will see. Never edit a snapshot by hand. `verify`
starts its tests without `SNAPSHOTS`, so it never writes one, and an entry of
the tree's cargo configuration that sets it is the finding `[rewrite]`
(`tools/xtask/src/stages/nextest/rewrite.rs`).

## Generated files

A schema, the registry, the words of `cli` and a hub's generated lines are
written by `cargo xtask gen` from their sources, and a test may compare with
them. When such a test fails after a change to the source, run the generator
and read its diff:

```sh
cargo xtask gen --check   # names each stale file, and writes none
cargo xtask gen           # writes them
```

A generator refuses a change to a published shape that an older client
could not read (`OUT-003`). That refusal is the answer: change the shape so
that an older client reads it, as `crates/wire/AGENTS.md` says. Never write
the file by hand to get past it: the stage `gen` finds that too (`OUT-003`).

## A model's tests

`verify` runs each model's suite through pytest with the model's
`pyproject.toml` as its one configuration (`tools/xtask/src/stages/pytest.rs`).
So:

- configure pytest in `[tool.pytest.ini_options]` of the model's
  `pyproject.toml` and nowhere else; a `pytest.ini`, `tox.ini` or
  `setup.cfg` that configures it is refused;
- every test function of the suite must run: a skipped, deselected or
  uncollected test fails the stage, and so does a test expected to fail
  (`tools/xtask/src/stages/pytest/held.rs`, `tools/xtask/src/stages/pytest/expected.rs`).
