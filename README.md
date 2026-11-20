# munus

[![ci](https://github.com/reveal-hub/munus/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/reveal-hub/munus/actions/workflows/ci.yml)

munus is built from one text, the kernel specification, which aims to state "the kernel of an agent network exactly enough to be implemented twice and checked by a model". The machine it describes is called the plane: "The plane admits, records, serves, keeps time and projects. It never chooses who does what, and it never reads what is said."

Its page, [`docs/spec/index.md`](docs/spec/index.md), says:

<!-- begin generated notice -->
This is version 5 of the specification, and it is under revision. A rebuild of the kernel from this text alone found two errors, both in its wording on budgets, and 36 places that can be read in two ways; and the reference model beside it differs from the text in places. The next version is being prepared: it says which rules the reference model runs, and it defines conformance by that model and a kit of its scenarios.
<!-- end generated notice -->

## What exists

The repository holds:

- the kernel specification, version 5, under revision, in [`docs/spec/kernel.md`](docs/spec/kernel.md), and what is known to be wrong in it in [`docs/spec/index.md`](docs/spec/index.md);
- three executable models of the kernel, in Python: [`models/reference`](models/reference), and two rebuilt from the text alone, [`models/rebuild-1`](models/rebuild-1) and [`models/rebuild-2`](models/rebuild-2);
- a Rust workspace, [`Cargo.toml`](Cargo.toml), whose crates are [`crates/wire`](crates/wire), the shapes that the command line speaks, published as `munus-wire`, [`crates/cli/cli`](crates/cli/cli), the command tree, published as `munus-cli`, [`crates/hosts/munus`](crates/hosts/munus), the program, published as `munus`, [`crates/contexts/plane/domain/kernel`](crates/contexts/plane/domain/kernel), the kernel's nouns and how it is asked, published as `munus-kernel`, and the repository's own tools, [`tools/xtask`](tools/xtask) and [`tools/replay`](tools/replay), which are never published, and [`crates/map.toml`](crates/map.toml), which says what each row and layer may import. The program and `munus-wire` carry the program's version, `version` of the root `Cargo.toml`; the internal crates, `munus-cli` and `munus-kernel`, carry one `0.0.N` of their own (`packaging/release.toml` lists which is which).

## Build

`cargo xtask verify` judges a change. It checks the format, the compiler's and Clippy's lints, the documentation and every file's licence, and runs the Rust tests, the doc tests and each model's tests, each only as far as the change against `main` (or `--base REF`) affects it; outside a git repository it runs everything. It exits 0 when it finds nothing, 1 with one finding a line, and 2 when a tool that it runs has failed. It needs [cargo-nextest](https://nexte.st) and [uv](https://docs.astral.sh/uv/), at the versions that `cargo xtask doctor` checks.

```sh
cargo build --workspace   # the product's crates and the tools
cargo install --path crates/hosts/munus   # the program, as `cargo install munus` will build it
cargo run -q -p munus -- describe   # the program's one command today: it describes itself
cargo xtask verify
cargo xtask gen
cargo xtask doctor
```

Each model also runs its own tests with uv:

```sh
(cd models/reference && uv run pytest -q)
(cd models/rebuild-1 && uv run pytest -q)
(cd models/rebuild-2 && uv run pytest -q)
```

## Releases

A release puts the program on crates.io, PyPI and npm, and makes a release on GitHub that holds its archives and proofs; [`docs/release.md`](docs/release.md) says each step. Each artefact can be checked:

```sh
gh release verify v<version> --repo reveal-hub/munus
gh attestation verify <file> --repo reveal-hub/munus --signer-workflow reveal-hub/munus/.github/workflows/release.yml --source-ref refs/heads/main
uvx pypi-attestations verify pypi --repository https://github.com/reveal-hub/munus pypi:<wheel's file name>
npm audit signatures   # in a project that installed @munus/munus
```

## Licence

Apache License 2.0: [`LICENSE`](LICENSE) and [`NOTICE`](NOTICE), which each published crate's package carries. Each file states its licence in an SPDX line, or in [`REUSE.toml`](REUSE.toml).

What the project depends on is under a licence of `allow` in [`deny.toml`](deny.toml). The project makes one exception: MPL-2.0 for pathspec, which hatchling needs to write the release's wheels, since it runs only at build time and none of its code is in anything the project ships; [`packaging/release.toml`](packaging/release.toml) names it, and no other package is admitted so.

<!-- The smoke test of the gate changed this line. -->
