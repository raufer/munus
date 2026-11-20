# Releasing munus

A release puts one version of the program `munus` on three registries: its four crates on crates.io, a wheel for each platform on PyPI, and a package for each platform with one that chooses among them on npm. Every artefact carries the version of `[workspace.package]` in the root `Cargo.toml`, and a release is one run of the workflow `.github/workflows/release.yml`, started by hand from `main` and approved by the maintainer who owns the environment `release`. This page is for that maintainer, and for an agent that prepares a release or reads a dry run.

## What a release holds

The program is built once for each platform, and that one binary goes into the platform's archive, wheel and npm package.

| Platform | Rust target | Runner |
|---|---|---|
| macOS, arm64 | `aarch64-apple-darwin` | `macos-15` |
| macOS, x64 | `x86_64-apple-darwin` | `macos-15-intel` |
| Linux, arm64 | `aarch64-unknown-linux-musl` | `ubuntu-24.04-arm` |
| Linux, x64 | `x86_64-unknown-linux-musl` | `ubuntu-24.04` |

Linux is built against musl and linked statically, so one binary runs with glibc (Debian, Ubuntu, Fedora) and with musl (Alpine). Its wheel carries both tags, `manylinux_2_17` and `musllinux_1_1`, and its npm package names no C library. Windows is not built.

| Registry | What it receives | How a person runs it |
|---|---|---|
| crates.io | `munus-wire`, `munus-kernel`, `munus-cli`, `munus`, in the order of their dependencies | `cargo install munus` |
| PyPI | the project `munus`: one wheel for each platform, whose only content is the program | `uvx munus describe` |
| npm | `@munus/darwin-arm64`, `@munus/darwin-x64`, `@munus/linux-arm64`, `@munus/linux-x64`, each with the program, and `@munus/munus`, which depends on them optionally and runs the one npm installed | `npx @munus/munus describe` |

Nothing downloads at install time, and no package runs an install script. `npx munus` would run a package that is not ours: the scoped name is the command.

The names live in `packaging/release.toml`: the project on PyPI, the scope on npm, and each platform's target, runner, npm word and wheel tags. To change the scope, change `npm-scope` there; the stage `release` of `cargo xtask verify` fails when any other file of `packaging/` or the workflow spells the scope or the version, or when an artefact's name or the npm package that chooses carries another version.

## What the workflow does

It starts in two ways. By hand (`workflow_dispatch`), with the input `publish` unticked, it is a dry run; ticked, from `main`, it publishes once approved. A pull request that changes the workflow or `packaging/` runs the dry run, and never publishes. Every job runs on GitHub's own runners, states its least permissions, has a time limit, and uses actions pinned by commit.

| Job | What it does | Permissions |
|---|---|---|
| `plan` | reads `packaging/release.toml` into the matrices of the other jobs, and lists every file the release holds | read the repository |
| `review` | writes the summary a maintainer reads before approving (below) | read the repository |
| `build` | one for each platform: builds `munus` with `cargo build --release --locked`; `packaging/package.py platform` checks that the binary meets its wheel's tags (the oldest macOS it states, no C library on Linux) and packs the archive `munus-<version>-<target>.tar.gz`, the wheel and the npm package; `npm pack` | read the repository |
| `crates` | `cargo package --locked --offline` of the four crates, in the order of their dependencies, verifying each from its package | read the repository |
| `chooser` | packs `@munus/munus`, and writes its bill of materials with `npm sbom` | read the repository |
| `boms` | installs `cargo-cyclonedx` at its pin, checks it with `cargo xtask doctor --release`, and writes a CycloneDX bill of materials for the program on each platform and for each crate | read the repository |
| `digests` | checks that the run made every file `packaging/package.py files` names and nothing else, and lists each with its size and SHA-256 | read the repository |
| `attest` | one for each bill of materials: GitHub's attestation of build provenance for the artefacts it describes, and an attestation that binds the bill to them | `id-token`, `attestations` |
| `prove` | one for each platform, on its own runner: `uvx --offline --no-index` runs the program from the wheel, and `npx --offline` from the two npm packages, with npm's registry set to an address that nothing listens on; each answer must be one JSON line with `ok` true | read the repository |
| `prove-musl` | the same on Alpine, in a container on each Linux runner | read the repository |
| `publish-crates` | with the environment `release`: packages the crates again and checks each is byte for byte the one attested, asks crates.io for a short-lived token by trusted publishing, and publishes each crate crates.io does not hold | `id-token` |
| `publish-pypi` | with the environment `release`: uploads the four wheels by trusted publishing, which also makes PyPI's own attestations | `id-token` |
| `publish-npm` | with the environment `release`: stages each platform's package, then `@munus/munus`, that npm does not hold, by trusted publishing, with provenance; each staged version waits for a maintainer's second factor | `id-token` |

The three publishing jobs run only when the run was started by hand, with `publish` ticked, on `main`, and after `review`, `attest`, `prove` and `prove-musl` have passed. A version that a registry already holds with the same content is left out, so a run can be started again after a failure; one it holds with other content stops the job.

## What a maintainer sets up once

In the organisation's infrastructure stack, which declares the repository:

1. An environment named `release` on the repository, whose required reviewer is the maintainer who approves releases, with self-review allowed (that maintainer also starts the run), administrators not allowed to bypass it, and deployments limited to the branch `main`.
2. Immutable releases and the rest of the repository's settings, as the stack declares them.

In each registry, with the values the workflow presents: the repository `reveal-hub/munus`, the workflow file `release.yml`, the environment `release`.

1. **PyPI.** Before the first release: a pending publisher for the project `munus`, from the account's publishing page. It does not reserve the name, and someone else who registers `munus` first voids it; the first trusted upload creates the project.
2. **npm.** Before the first release: the organisation `@munus` and a granular token that may only stage (or a signed-in session), held by the maintainer alone. On the first release, the first version of each of the five packages is staged by hand (below), since npm creates a package only from a person's sign-in. Then, on each package's settings: a trusted publisher with the values above, and "Require two-factor authentication and disallow tokens". Publishing access is left at staging only, so every version waits for the maintainer's approval.
3. **crates.io.** On the first release, the first version of each crate is published by hand (below), since crates.io takes a crate's first version only from a person's token. Then, on each crate's settings: a trusted publisher with the values above, "Trusted Publishing only", and the organisation's team as an owner. The token is then revoked.

## The first release

1. Merge the release's change to `main`, and start the workflow from `main` with `publish` unticked. Read the dry run as below.
2. **crates.io**, from a clean checkout of that commit, with a token that may publish new crates and expires within the day:

   ```sh
   cargo publish --locked -p munus-wire -p munus-kernel -p munus-cli -p munus
   ```

   Cargo publishes the four in the order of their dependencies. The workflow later compares each published crate with the one it built, so publish from that same commit, unchanged. Revoke the token, then set up trusted publishing on each crate as above.
3. **npm**: download the dry run's artefacts, and stage the five packages from its files, each platform's first, then `@munus/munus`:

   ```sh
   npm stage publish munus-darwin-arm64-<version>.tgz   # and the three others
   npm stage publish munus-munus-<version>.tgz
   npm stage list
   npm stage approve <stage-id>   # for each stage that the list shows
   ```

   Then set up trusted publishing on each package as above.
4. Start the workflow from `main` with `publish` ticked, read the review, and approve the environment `release`. It publishes the wheels to PyPI; it finds the crates and the npm packages already held, as built, and leaves them out.
5. Tag the commit `v<version>`, so that the next release's review starts from it.

## Every later release

1. A pull request moves `version` of `[workspace.package]` in the root `Cargo.toml`; nothing else states the version. The command that writes this change is a later piece of work.
2. Once it is on `main`, start the workflow from `main` with `publish` ticked.
3. Read the review and the dry run's parts of the run, then approve the environment `release` for its three jobs.
4. Approve the five staged npm versions: `npm stage list`, then `npm stage approve <stage-id>` for each, with the second factor.
5. Tag the commit `v<version>`.

## Reading a dry run

- **plan** lists every file of the release; **digests** checks the run made exactly those, and its summary is the table of each file, its size and its SHA-256.
- **crates** prints `Packaging munus-wire`, `munus-cli`, `munus`, `munus-kernel` and a `Verifying` line for each: a crate that does not build from its package fails here.
- **build** prints each artefact's SHA-256 beside the binary's. The binary in the archive, the wheel and the npm package of a platform is the same file.
- **prove** and **prove-musl** print what `munus describe` answered through `uvx` and `npx`, and the line `one line, ok true, command describe` for each.
- **attest** names, for each bill of materials, the artefacts it describes and their digests, and attests them. On a private repository it names them and skips the attestation (below).
- Every job green, with the publishing jobs skipped, is a dry run that passed.

## What is shown before a release is approved

The job `review` writes into the run's summary:

- the last release, the newest tag `v*` that `main` holds, and every commit since it;
- every path those commits change, with each path that `.github/CODEOWNERS` names marked as held;
- each crate of `Cargo.lock` added, removed or moved to another version, which is what changed in the bills of materials, since each bill lists the crates of the lockfile that its artefact is built from.

With the job `digests`, the summary also holds each artefact's SHA-256, which is the digest that its attestations name. The bills of materials themselves are among the run's artefacts. Before the first tag, the review says that everything is new and lists every crate the lockfile holds.

## What differs on the day the repository is public

- **Attestations.** GitHub attests artefacts of a private repository only on the Enterprise Cloud plan. Asked on this private repository, it answered: "Feature not available for the reveal-hub organization. To enable this feature, please upgrade the billing plan, or make this repository public." So the job `attest` skips both attestations while the repository is private, and makes them in every run once it is public, dry runs included. A public repository's attestations go to Sigstore's public instance and its transparency log, which anyone can read and nobody can rewrite.
- **npm's provenance** is made only for a public package published from a public repository.
- **A pull request from a fork** runs the dry run without attestations, since GitHub gives it no `id-token`.

Check an artefact's attestation with `gh attestation verify <file> -R reveal-hub/munus`, and its bill of materials with `--predicate-type https://cyclonedx.org/bom`.

## What cannot be undone

- A version published on crates.io is there for ever. It can be yanked, which stops new projects from choosing it; its content stays.
- A version used once on npm can never be used again, even after it is unpublished. A package can be unpublished only within 72 hours of its publication, and only when no other package depends on it; once every version is unpublished, no new version may be published for 24 hours. A staged version that is rejected was never published.
- A file uploaded to PyPI cannot be replaced: the same file name is refused for ever, even after a deletion. A release may be yanked; its files stay.
- An attestation on a public repository is written to a public transparency log, and stays there.
- A tag `v<version>` that others have fetched is part of the record; it is never moved.
