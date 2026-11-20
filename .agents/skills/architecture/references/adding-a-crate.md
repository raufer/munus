# Adding a crate, and a dependency

The steps that add a crate to the workspace, once `placement.md` has given its
place and its word. Each step names the file on `main` to copy the form from.
`crates/AGENTS.md` states the rules on a crate's folder and its name; the
root `Cargo.toml` says, in its comments, how a crate is listed and named.

## The files of a crate

For a crate whose word is `<word>`, in the folder that its place gives
(`crates/<row>/<word>`, or `crates/contexts/<context>/<layer>/<word>`):

| File | Copy the form of | What to write |
|---|---|---|
| `Cargo.toml` | `crates/cli/cli/Cargo.toml` | the licence line; `name = "munus-<word>"`; a `description` that is the crate's first doc line; every other key of `[package]` from the workspace; `[lints] workspace = true` |
| `lib.rs`, under `src` | `crates/contexts/plane/domain/kernel/src/lib.rs` | the licence line, then `//!` whose first line says what the crate is |
| `README.md` | `crates/cli/cli/README.md` | what the crate is, what it promises, where its documentation is |
| `AGENTS.md` | `crates/hosts/munus/AGENTS.md` | the generated line's markers, one line by hand on where it stands, then the sections that apply |

Then, in the root `Cargo.toml`:

1. add the folder to `members`, once;
2. if another crate will depend on it, add its one line to
   `[workspace.dependencies]`, in the form of the `cli` and `wire` lines
   there, and let each dependent write `<word>.workspace = true`, as
   `crates/hosts/munus/Cargo.toml` does.

Then run the generator and the judge:

```sh
cargo xtask gen      # the crate's LICENSE and NOTICE, its hub's line, and the map of the hub above
cargo xtask verify   # the map, the inheritance of lints, the package, the hubs, the licences
```

`cargo xtask gen` copies the root's `LICENSE` and `NOTICE` into a crate that
may be published (`tools/xtask/src/gen/copies.rs`), and writes the generated
lines of the hubs on the way (`tools/xtask/examples/hubs.rs`). Never write
either by hand.

A hub is required at the crate and at each folder above it that has none:
write each in the change that puts the crate there (`GUIDE-003`). The
`guides` skill says how a hub is written.

## What each stage asks of the crate

| Stage or id | It refuses |
|---|---|
| `MAP-002` | a folder that is not the crate's place, a package not named for its folder, a crate missing from `members` or listed twice |
| `cargo::missing_lints_inheritance`, `LINTS-001` | a manifest with no `[lints]`, or with `[lints]` that lack `workspace = true` |
| `package` | a published crate whose package lacks `LICENSE` or `NOTICE` |
| `reuse` | a file that states no licence; a file that cannot carry a comment is listed in a `REUSE.toml`, as `crates/wire/REUSE.toml` lists the crate's JSON |
| `missing_docs`, `missing_crate_level_docs` | a crate or a public item with no documentation |

A crate of `tools/` states `publish = false`, and has no hub of its own: the
tools' hub speaks for it.

## A dependency on a crate of the workspace

Check `crates/map.toml` first: the importer's row and layer must list the
imported crate's row or layer. Then add `<word>.workspace = true` under
`[dependencies]`, or under `[dev-dependencies]` when only tests need it, as
`crates/hosts/munus/Cargo.toml` takes `wire` for its tests alone.

## A third-party crate

Decide first whether it is a library or a supplier (`crates/AGENTS.md`).

- **A library:** take the fewest features the code needs, with
  `default-features = false`, and say in a comment above it why each feature
  is on. Read the `[dependencies]` of `crates/wire/Cargo.toml`. A dependency
  that only tests need goes under `[dev-dependencies]`, as `jsonschema` does
  in `crates/cli/cli/Cargo.toml`, with the reason in a comment.
- **A supplier:** it is added to its one adapter or connector, and to the
  list `[bans] deny` of `deny.toml`, with that adapter as its one wrapper; the
  comment there gives the form of the line, and `MAP-006` is the finding
  when any other crate depends on it.

Every third-party crate must carry a licence that `[licenses] allow` of
`deny.toml` lists, and come from crates.io (`[sources]`). The stage `deny`
finds the rest, and `shear` a dependency that nothing uses.

## Never

- Never add a dependency or a feature that the change does not use: `shear`
  finds an unused crate, and no stage finds an unused feature.
- Never take a git dependency, or one from another registry.
- Never write a crate's `[lints]` as anything but `workspace = true`. A crate
  that holds itself to a lint beyond the workspace's denies it in its root,
  with a comment that says why and where its case is, as
  `crates/contexts/plane/domain/kernel/src/lib.rs` denies
  `clippy::rest_pattern_accessible_field`.
