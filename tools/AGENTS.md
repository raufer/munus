The repository's own tools: `xtask` judges a change, writes the generated files and checks the pinned tools; `replay` replays the kit's vectors.
Members outside the rows: `xtask` imports nothing of the workspace, `replay` only what `crates/map.toml` lets it, and nothing imports either.

## Rules

- **`cargo xtask verify` is the one way a change is judged,** on a laptop, in a hook and in CI, so that each place gives the same verdict. Held by `xtask/tests/verify/`.
- **Exit `0` is clean, `1` findings, `2` a tool itself failed, and a finding outranks a failed tool,** so that a caller reads one number. Findings go to standard output, one a line; a failed tool's line and the notes, to standard error. Held by `xtask/tests/verify/`.
- **A finding is one line, `[LINT-ID] path:line: what — fix: how`,** so that people, agents and tools read one shape. A tool's own code is its id (`E0425`, cargo's lint as its note names it); `--format json` and `--format github` render the same fields. Held by the tests of `xtask/src/finding.rs` and `xtask/src/report/render.rs`.
- **`verify` runs what the change affects and no more, and a laptop never runs a whole tier,** so that a change is judged in seconds; CI runs the rest, dependents too (`xtask/src/stages/mod.rs`). A changed file runs all tests of the crates holding or reading it (`xtask/src/change/affected.rs`). Held by `xtask/tests/verify/selection.rs`.
- **A stage that did not run says so, with why, in its note,** so that a skipped stage is never taken for a passed one; a stage that ran adds what it chose and why, where it chose. `xtask/src/change/changed.rs` says the base, and what runs outside git.
- **A stage only decides, and `verify` alone prints and exits.**
- **Every stage is reached from `stages::standard`, and from nowhere else,** so that one list is what `verify` runs.
- **A stage reaches programs, files and the clock only through the one `System` value,** so that no test of the crate starts a program, touches a file or reads the time. Held by the fake of `xtask/tests/verify/` and `clippy::disallowed_methods`.
- **The workspace's lints are set once, in `[workspace.lints]` of the root `Cargo.toml`, and each is denied,** so that `cargo clippy` alone gives `verify`'s verdict. Every crate inherits them: `cargo::missing_lints_inheritance` refuses a manifest with no `[lints]`, and `LINTS-001` one whose `[lints]` lack `workspace = true`.
- **A suppression is `#[expect(lint, reason = "…")]` on the item where the lint fires,** so that it is judged where it sits and fails once stale. `allow` is refused (`clippy::allow_attributes`; `LINTS-002` for an inner `#![allow]` and any `ast-grep-ignore` comment).
- **The known findings only shrink:** a finding in `known.toml` is not reported; a stale entry is `[known]`, an added entry or a raised `size` `KNOWN-001` until a commit's trailer names it; only `sizes`, `ast-grep` and `map` are listed. Held by `xtask/tests/verify/known.rs`.
- **A test removed, skipped or loosened is `TEST-016` until a commit's trailer names it,** so that coverage never falls in silence; a rename is a removal. Held by `weakened.rs`. A configured switch is too for pytest, refused elsewhere (`xtask/src/stages/nextest/switched.rs`).
- **A lint enters with a case that must fail,** replayed from a real run by `xtask/tests/verify/`, so that it is known to bite; `xtask/tests/verify/main.rs` states where each kind keeps its case.
- **The map lint judges a crate by its folder and the dependencies its manifest declares, never by its source,** so that what may import what is a fact of the manifests. `xtask/src/map/mod.rs` states what it reads and each rule. Held by `xtask/tests/verify/map.rs`.
- **The dependencies meet `deny.toml`,** so that a licence, a source or a second way to a supplier never enters in silence: the stage `deny` runs cargo-deny's licences, sources and bans offline, where a supplier is one line of `[bans] deny`, wrapped by its one adapter (`MAP-006`). `shear` finds a declared dependency that nothing uses, tests' too; `package` packages every published crate offline, a dry run of publishing, refusing one whose package lacks `LICENSE` or `NOTICE`.
- **A member outside `crates/` states `publish = false`,** so that a tool is never published. Held by `package`.
- **A new exact copy of code fails, and one the base holds does not** (`jscpd`, outside each `tests/` folder), so that pasted code never enters in silence. A meant copy is marked in place: `// jscpd:ignore-start: <reason>` above it, `// jscpd:ignore-end` below.
- **Every hub holds its class's allowance, its fixed form and its generated lines, and what it names resolves,** so that what agents read stays short and true. Held by GUIDE-001 to GUIDE-003, the stage `guides` of `xtask/src/stages/guides/`, whose `class.rs` lists the classes.
- **Rust code is held by the compiler and Clippy first, by an ast-grep rule where a syntax pattern holds it, and by a stage of `xtask/src/rules/` only where neither can,** so that each rule has the cheapest holder that bites.
- **A test may run 4 seconds (`TEST-027`),** so that a slow test is found when it lands (`xtask/src/rules/time.rs`).
- **Each tool that `verify` runs has one pin, in one home,** so that a laptop and CI run one version: the compiler's and its targets', `channel` and `targets` of the root `rust-toolchain.toml`; Node's and pnpm's, `engines` of `site/package.json`; the rest, `[package.metadata.pins]` of `xtask/Cargo.toml`, and CI's checksums beside them. Held by `cargo xtask doctor` (`PIN-001`); the release's own, by `doctor --release`.
- **`cargo xtask gen` alone writes the generated files,** so that one command mends a stale one. The stage `gen` finds a stale file (`[gen]`), and one that breaks a client written against its copy at the base (`OUT-003`), by the generator's own rules. Held by `xtask/tests/verify/gen.rs`.
- **`verify` rewrites no file, and writes into the tree only what `site/.gitignore` names,** so that a run leaves the checkout as it was: all else lives under `<target>/xtask/`.
- **`replay` follows the kit's page:** a vector passes, fails at its first difference, or is out of scope where the driver answers not built; only a failure fails a run. `replay/src/kernel.rs` holds the kernel's driver. Held by `replay/tests/replay/`.
- **`cargo xtask ci` makes every decision of `.github/workflows/ci.yml`** (`xtask/src/ci/`; cases `xtask/tests/ci/`); `main`'s run judges no change; a held path enters `xtask/src/ci/held.rs` with its owners' line.
- **A message says what happened, and its fix what to do, each in full sentences with identifiers in backticks,** so that a finding needs nothing beside it. No "please", "sorry", "illegal", "bad", "soon", "new" or "currently".

## Map

<!-- begin generated map -->
- `replay/`: replays the conformance kit's vectors against a driver of three calls.
- `xtask/`: judges a change to the repository with `cargo xtask verify`, writes every generated file with `cargo xtask gen`, and checks the pinned tools with `cargo xtask doctor`.
<!-- end generated map -->

## Language

Owns:

- **finding**: one thing wrong with a change: a lint's id, a path and a line, what happened, and the fix.
- **tool failure**: a tool that could not do its work, which is never the change's fault.
- **stage**: one part of `verify`, a lint or a run of tests.
- **outcome**: what a stage or a run found, and which tools failed.
- **note**: a line on standard error that moves no exit code.
- **pin**: the version of a tool, as its one home states it.
- **known finding**: a finding that `known.toml` records with its reason; `verify` does not report it.
- **changed set**: every path that differs from the base, committed or not, and every untracked file that git does not ignore.
- **generator**: a crate's example that writes files the repository commits, one entry of `GENERATORS`.
- **generated file**: what a generator writes, never edited by hand.

Translates at: each module under `xtask/src/stages/`, `xtask/src/gen/report.rs`, `xtask/src/rules/structural.rs` and `xtask/src/map/workspace.rs`, where a tool's own report becomes findings.

Never says: error, for a finding; gate, for a stage.

Synonyms to avoid: check, for stage; problem and violation, for finding.

## Commands

```sh
cargo xtask verify [--all]  # what the change affects; `--all`: every stage
cargo xtask verify --base REF  # the change measured against REF
cargo xtask verify --fast  # the lints alone
cargo xtask verify --tests  # the tests alone
cargo xtask verify --format json  # the same findings as JSON, one a line; or `github`
cargo xtask gen  # every generated file; `--check` writes none
cargo nextest run -p xtask  # this crate's tests
.github/ci-smoke.sh  # after a CI change: `ci-ok` bites and passes
cargo run -q -p replay -- PATH...  # against the kernel's driver
cargo nextest run -p xtask -E 'test(/^(lints|map|site|guides|dependencies|jscpd|kernel)::/)'  # the cases of the planted faults
git commit -m '<subject>' -m 'Known-Finding: <LINT> "<key>" <reason>'  # admits one entry; KNOWN-001's fix prints it
git commit -m '<subject>' -m 'Test-Change: <path>::<test> <reason>'  # answers for one test; TEST-016's fix prints it
ast-grep test --config tools/xtask/src/rules/ast-grep/sgconfig.yml --skip-snapshot-tests  # the structural rules' cases
```

## Pointers

- [`xtask/src/lib.rs`](xtask/src/lib.rs), the contract
