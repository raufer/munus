---
name: architecture
description: >-
  Where code goes: which row, context and layer, a crate or a module, and
  what may import what; how a crate is added, how a dependency enters, how a
  port turns a dependency around. Use when planning a change that adds a
  crate, a module or a dependency, moves code, crosses a row or a context,
  or when verify reports MAP-001 to MAP-007, MAP-012 or LINTS-001.
metadata:
  globs: "crates/map.toml Cargo.toml crates/**/Cargo.toml tools/*/Cargo.toml deny.toml"
---

# Architecture

Where code goes in this repository, and what it may depend on. The rules are
stated in `crates/AGENTS.md`, and `crates/map.toml` says what each row,
context and layer holds and may import. The map lint holds every crate to the
map, from what its manifest declares; `tools/xtask/src/map/mod.rs` lists its
rules by id. This skill says how to decide a place, and how to add what the
place needs.

## Before writing

1. Read the root hub, [`AGENTS.md`](../../../AGENTS.md), then
   [`crates/AGENTS.md`](../../../crates/AGENTS.md) and
   [`crates/map.toml`](../../../crates/map.toml), whole.
2. Name the thing you add in the words of the hub where it will live. If no
   word fits, the place is likely wrong.
3. Decide whether it is a module of a crate that exists, or a crate of its
   own. It is a module unless `crates/AGENTS.md` says what earns a crate.
4. For a crate, decide its row, and in a context its layer
   ([`placement.md`](references/placement.md)); then add it
   ([`adding-a-crate.md`](references/adding-a-crate.md)).
5. Then write the code, with [`coding-style`](../coding-style/SKILL.md).

## Which reference

| You are | Load |
|---|---|
| deciding where a crate or a module goes; reading a `MAP-` finding | [`placement.md`](references/placement.md) |
| a crate needs what a lower one may not import: a port | [`placement.md`](references/placement.md) |
| adding a crate, a workspace dependency or a third-party crate | [`adding-a-crate.md`](references/adding-a-crate.md) |

## Seeing what is there

```sh
cargo metadata --format-version 1 --no-deps   # the workspace's members and what each declares
cargo tree -p munus-cli --edges normal --depth 1   # what one crate depends on
cargo xtask verify --fast                       # among the lints, `map`: every crate against the map
```

## The crates on `main`

| Crate | Its place | Read in it |
|---|---|---|
| `munus` | the row `hosts` | `crates/hosts/munus/src/main.rs`: a host composes and decides nothing |
| `munus-cli` | the row `cli` | `crates/cli/cli/Cargo.toml`: it imports `wire` alone of the workspace |
| `munus-kernel` | the context `plane`, the layer `domain` | `crates/contexts/plane/domain/kernel/Cargo.toml`: no dependency at all |
| `munus-wire` | the row `wire`, which is this one crate | `crates/wire/Cargo.toml`: libraries alone, nothing of the workspace |
| `xtask`, `replay` | `tools/`, outside the rows | `tools/AGENTS.md` |

## Never

- Never change `crates/map.toml` to pass a `MAP-` finding. The map is the
  architecture; a finding means the code is in the wrong place, or needs a
  port. A change to the map is a decision of its own, made and argued apart.
- Never add a dependency to see whether the map lint allows it. Find the
  answer in `crates/map.toml` first: the lint reads every manifest, tests'
  dependencies too.
- Never add a crate that a module could be. A crate costs a hub, a manifest,
  a package and a place in the map.
