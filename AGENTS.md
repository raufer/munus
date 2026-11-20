munus is built from one text, the kernel specification of an agent network, and checked against its models.
The root hub: read it first; the hub nearest the file you change adds to it.

## Rules

- **The specification is the source.** `docs/spec/kernel.md` and `models/` change in one pull request, because the code is tested against both.
- **Every file states its licence, and every published crate's package holds `LICENSE` and `NOTICE`:** an SPDX line where a file can carry a comment, `REUSE.toml` for the rest, and copies that `cargo xtask gen` writes; so that the licence travels with each. Held by `reuse lint` and `package`.
- **Cite only what is in this repository.** Code, hubs and pull requests cite the specification and this repository's documents, so that every citation resolves. Held in the hubs by GUIDE-001.
- **Dependencies run in one direction.** Each row and layer imports only what `crates/map.toml` allows, held by `verify`'s stage `map` (MAP-001 to MAP-005, MAP-007 and MAP-012). Each lint's failure prints its id and the fix, and each lint ships cases that must fail, so that a lint is known to bite.
- **A suppression names its lint and its reason, in place,** so that it is judged where it sits; the list of known findings only shrinks. Held by `allow_attributes`, `allow_attributes_without_reason`, LINTS-002, KNOWN-001 and `[known]`.
- **A closed sum is matched in full, with no wildcard arm,** so that a new case fails where it is not handled. Held by `wildcard_enum_match_arm`, `match_wildcard_for_single_variants` and, on the kernel's positions, SUM-001.
- **No panic and no `unsafe`,** so that a failure is a value its caller sees. `unsafe_code` is forbidden, and `unwrap_used`, `expect_used` and `panic` are denied.
- **A file holds at most 500 lines, a function 80, a folder 15 modules,** so that each is read in one sitting. Held by STRUCT-001, `too_many_lines` and STRUCT-006.
- **A unit test does no input or output and is deterministic:** the clock is a parameter, randomness is seeded, nothing sleeps; so that a failure repeats. Held by TEST-002 and the disallowed clocks and `sleep`.
- **Each test has a time allowance,** so that a slow test is found when it lands. Held by TEST-027.
- **Ports arrive as one value, and there is no global slot** (PORT-001), so that a test sees every port it uses. The fakes of the door and of the callouts each pass their port's suite. The store has no fake: a test that needs a store runs on the embedded store opened in memory, behind a wrapper that injects faults.
- **No test is removed, skipped or loosened without a trailer, and every test asserts something** (TEST-016, TEST-017), so that coverage never falls in silence.
- **Nothing prints but the one output** (OUT-001), so that output parses and a log carries no content. An event's name is fixed, and what varies is a field. A log holds ids, counts and states only.
- **Hubs are `AGENTS.md` files, and no `CLAUDE.md` sits beside one,** because Claude Code then skips the hub beside it.
- **Every crate, every folder between a crate and the root, and every member has a hub,** written in the change that first puts a file under it. Held by GUIDE-003.
- **A hub keeps its order and its allowance:** a header, then `## Rules`, `## Map`, `## Language`, `## Commands`, `## Pointers`, each left out when it does not apply. No notes, no history, no dates. Held by GUIDE-002 and GUIDE-003.
- **Change this file in the change that adds or drops a member or a rule.**

## Map

<!-- begin generated map -->
- [`crates/`](crates/AGENTS.md): the Rust workspace: every crate of the product, in the folder of its row, its context and its layer.
- [`docs/`](docs/AGENTS.md): the one copy of the public prose. It holds the kernel specification, version 5.
- [`models/`](models/AGENTS.md): the three executable models of the kernel, in Python: the oracle that the code is tested against.
- [`site/`](site/AGENTS.md): the portal: it publishes `docs/` as a website, with each page's Markdown at its own address.
- [`tools/`](tools/AGENTS.md): the repository's own tools: `xtask` judges a change, writes the generated files and checks the pinned tools; `replay` replays the kit's vectors.
<!-- end generated map -->

## Commands

```sh
cargo xtask verify  # judges a change: exit 0 clean, 1 findings, 2 a tool failed
cargo xtask gen  # writes every generated file; `--check` names a stale one
cargo xtask doctor  # every pinned tool against the version in use
gh pr checks <n> --watch  # until `ci-ok`, the one required check (.github/workflows/ci.yml), answers
gh run view <id> --log-failed  # a red run's failed steps; each job's summary says what to read
```

## Pointers

- [Releases](docs/release.md)
