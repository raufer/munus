# Releasing munus

A release puts one version of the program `munus` on three registries, its four crates on crates.io, a wheel for each platform on PyPI, and a package for each platform with one that chooses among them on npm, and then makes a release on GitHub that holds the archives and every proof. Every artefact carries the program's version, `version` of `[workspace.package]` in the root `Cargo.toml`, but the internal crates, which carry their own `0.0.N` (below); a release is one run of the workflow `.github/workflows/release.yml`, started by hand from `main` and approved by the maintainer who owns the environment `release`. This page is for that maintainer, and for an agent that prepares a release or reads a dry run.

## What a release holds

The program is built once for each platform, and that one binary goes into the platform's archive, wheel and npm package.

| Platform | Rust target | Runner |
|---|---|---|
| macOS, arm64 | `aarch64-apple-darwin` | `macos-15` |
| macOS, x64 | `x86_64-apple-darwin` | `macos-15-intel` |
| Linux, arm64 | `aarch64-unknown-linux-musl` | `ubuntu-24.04-arm` |
| Linux, x64 | `x86_64-unknown-linux-musl` | `ubuntu-24.04` |

Linux is built against musl and linked statically, so one binary runs with glibc (Debian, Ubuntu, Fedora) and with musl (Alpine). Its wheel carries both tags, `manylinux_2_17` and `musllinux_1_1`, and its npm package names no C library. Windows is not built.

| Channel | What it receives | How a person runs it |
|---|---|---|
| crates.io | `munus-wire` and `munus` at the program's version, `munus-kernel` and `munus-cli` at `0.0.N`, in the order of their dependencies | `cargo install munus` |
| PyPI | the project `munus`: one wheel for each platform, whose only content is the program | `uvx munus describe` |
| npm | `@munus/darwin-arm64`, `@munus/darwin-x64`, `@munus/linux-arm64`, `@munus/linux-x64`, each with the program, and `@munus/munus`, which depends on them optionally and runs the one installed | `npx @munus/munus describe` |
| GitHub | the release `v<version>`: each platform's archive, `SHA256SUMS`, every CycloneDX bill of materials and every attestation's Sigstore bundle | download the archive |

Nothing downloads at install time, and no package runs an install script. `npx munus` would run a package that is not ours: the scoped name is the command. The launcher of `@munus/munus` finds its platform's package under npm, pnpm and Yarn's plug-and-play alike. When that package is missing, it says so, names what leaves an optional dependency out (`--no-optional`, `--omit=optional`, or a lockfile written on another platform), gives the repair for npm (`npm install --include=optional`), pnpm (`pnpm install --force`) and Yarn (`yarn install --check-files`), and exits 1; `MUNUS_BINARY` names a program to run in its place. `packaging/npm/check.js` holds each of these, and that it asks no network, and the stage `release` runs it.

The names live in `packaging/release.toml`: the project on PyPI, the scope on npm, and each platform's target, runner, npm word and wheel tags. To change the scope, change `npm-scope` there. The stage `release` of `cargo xtask verify` fails when another file of `packaging/` or the workflow spells the scope or the version; when an artefact's name, an npm package or the wheels' metadata carries another version or scope; when the version takes no form of a release; when a publishing job stands outside the gate (below), or the checks before an upload, npm's order or PyPI's attestations leave the workflow; when the gate or the check of what a registry holds gives a wrong answer to the cases it is handed; and when a case of the producer (`package.py check`) or of the launcher (`npm/check.js`) fails.

## The two numbers

The program's version, `X.Y.Z`, promises what the program does and what `munus-wire`, the published language, says: the program and each stable crate carry it. An internal crate (`munus-cli`, `munus-kernel`) promises nothing, and is numbered `0.0.N` so that nobody floats onto a break: Cargo reads each `0.0.N` as incompatible with every other, so `munus` 0.1.0 depends on `munus-cli` at exactly `0.0.1`.

`packaging/release.toml` lists each published crate as stable (`stable-crates`) or as internal (`internal-crates`). N is one number for every internal crate, and it rises by one at every release, whether a crate changed or not; the first release publishes the internal crates as `0.0.1`.

The program's version is `X.Y.Z`, or a pre-release `X.Y.Z-alpha.N`, `X.Y.Z-beta.N` or `X.Y.Z-rc.N`, never with build metadata (`+…`): one string that crates.io, npm and PyPI all read, and order alike. crates.io and npm take it as it is. PyPI spells a pre-release its own way, and the wheels carry that spelling: `1.2.3-alpha.1` is `1.2.3a1`, `1.2.3-beta.1` is `1.2.3b1`, `1.2.3-rc.1` is `1.2.3rc1`. The wheel and every npm package carry the program's version; only an internal crate's own package and bill carry `0.0.N`.

A bump moves both numbers in one change, and writes:

- the program's version, `version` of `[workspace.package]` in the root `Cargo.toml`, which the program, `munus-wire` and the tools inherit (`version.workspace = true`);
- N + 1 in each internal crate's own `version = "0.0.N"`;
- the `version` of each entry of `[workspace.dependencies]` that names a `path`: the program's for `wire`, `0.0.N` for `cli`;
- the published crates' entries in `Cargo.lock`, which `cargo update --workspace` rewrites.

The stage `release` names each of these places that disagrees, and refuses a change that moves one number and not the other, or N by more than one. The command that writes the bump is later work.

## What the workflow does

It is started by hand alone (`workflow_dispatch`), and the stage `release` refuses any other trigger: with the input `publish` unticked it is a dry run; ticked, it publishes once approved, and refuses at its first step when it was started on any ref but `refs/heads/main` or the repository is private. A pull request that changes the release's files is judged by the stage `release` of `verify`, offline. Every job runs on GitHub's own runners, states its least permissions, has a time limit, runs its shell with `-euo pipefail`, and uses actions pinned by commit; no job uses an Actions cache.

| Job | What it does | Permissions |
|---|---|---|
| `plan` | refuses to publish from another ref or a private repository; reads `packaging/release.toml` into the matrices of the other jobs, and lists every file the release holds | read the repository |
| `review` | writes the summary a maintainer reads before approving (below), and says whether the environment `release` is a gate | read the repository and its environments |
| `build` | one for each platform: builds `munus` with `cargo build --release --locked`; `packaging/package.py platform` checks that the binary meets its target and its wheel's tags (its processor, the oldest macOS it states, no C library on Linux) and packs the archive `munus-<version>-<target>.tar.gz`, the wheel and the npm package, the same bytes on any machine (each gzip is written with one fixed header, at level 6, not as the runner's Python would write it). hatchling writes the wheel, from an environment installed from `packaging/wheel/build.txt` with every hash required, whose licences `package.py build-licences` checks first; it is built twice, refused unless both builds are the same bytes, and checked against the one list (below) with the binary | read the repository |
| `crates` | `cargo package --locked --offline` of the four crates, in the order of their dependencies, verifying each by compiling it from its package against the packages before it; it queries no registry, where `cargo publish --dry-run` would query crates.io's index | read the repository |
| `chooser` | packs `@munus/munus`, and writes its bill of materials with `npm sbom`, listing the four platforms' packages | read the repository |
| `boms` | installs `cargo-cyclonedx` at its pin, checks the release's tools with `cargo xtask doctor --release`, and writes a CycloneDX bill of materials for the program on each platform and for each crate | read the repository |
| `digests` | checks that the run made every file `packaging/package.py files` names and nothing else, and lists each with its size and SHA-256 in the summary and in `SHA256SUMS` | read the repository |
| `attest` | one for each bill of materials: names its artefacts and their digests; in a release, and only then, GitHub's attestation of build provenance for them, and one that binds the bill to them, each kept as a Sigstore bundle | `id-token`, `attestations` |
| `prove` | one for each platform, on its own runner: checks the wheel against the one list and PyPI's tag rule (`package.py check-wheel`), then with `twine check --strict`, `check-wheel-contents` and `wheel unpack` (each file against its `RECORD`, and the program executable); `uvx --offline --no-index` runs the program from the wheel, and `npx --offline` from the two npm packages, with npm's registry set to an address that nothing listens on; each answer must be one JSON line with `ok` true | read the repository |
| `prove-musl` | the same runs on Alpine, in a container on each Linux runner, with `uv` installed from `packaging/musl/uv.txt` with every hash required | read the repository |
| `publish-crates` | refuses unless the gate holds; packages the crates again, without building them, and checks each is byte for byte the one attested; asks crates.io which it holds; for the rest, asks crates.io for a short-lived credential by trusted publishing, and publishes them without building them | `id-token`, read environments |
| `publish-pypi` | refuses unless the gate holds; asks PyPI which wheels it holds; checks the rest against the one list and PyPI's tag rule again; uploads them by trusted publishing with PyPI's own action, which makes a PEP 740 attestation for each wheel. It stays in this workflow: PyPI's attestations are refused from a reusable one | `id-token`, read environments |
| `publish-npm` | refuses unless the gate holds; stages each platform's package, then `@munus/munus`, in the order `package.py npm-order` gives, those that npm does not hold, by trusted publishing, with provenance; each staged version waits for a maintainer's second factor | `id-token`, read environments |
| `publish-github` | refuses unless the gate holds; after the three registries: makes the release `v<version>` as a draft, attaches each asset it does not hold, and publishes it | write the repository's contents, read environments |
| `verify` | checks every channel as a person will (below), after the release; until each staged npm version is approved it fails, and is run again once they are | read the repository and its attestations |

The publishing jobs run only when the run was started by hand, with `publish` ticked, from `main`, on a public repository, after `review`, `attest`, `prove` and `prove-musl` have passed, and after the environment's approval. In them nothing but the upload and what asks the registry runs beside the credential: the crates are not compiled there (`--no-verify`), since the job `crates` built each from its package and the bytes are checked equal.

Each publishing job can be run again. Before uploading a version it asks its registry: a version the registry holds with the same digest is left out; one it holds with other bytes stops the job (below); the rest is uploaded. A failure in transit is mended by running the failed job again, never by a new version. The stage `release` hands the check a registry's three answers on each of the four channels and holds each outcome.

A release that stops half published is finished, never started over: run its failed jobs again, and each registry keeps what it holds. The order is fixed: crates.io, PyPI and npm, each platform's npm package before `@munus/munus`, and the release on GitHub last, once the three hold the version; the stage `release` holds npm's order and that the release on GitHub waits on the three. PyPI shows a release's wheels one by one, as each is uploaded, so for a moment it can offer some platforms' wheels and not others.

PyPI's wheels carry PyPI's own attestations, which `pypa/gh-action-pypi-publish` makes at the upload; the stage `release` holds that the job uploads with that action and does not turn them off. A dry run uploads nothing, so it makes none.

## What a wheel may hold

A wheel of the release holds six files and nothing else: the program, executable, under `munus-<version>.data/scripts/`, and in `munus-<version>.dist-info/` the two licence files, `METADATA`, `WHEEL` and `RECORD`. `RECORD` gives each other file once with its hash and size, `WHEEL` gives the platform's tags and `Root-Is-Purelib: false`, and `METADATA` names the project at the version. `package.py check-wheel` holds that list, and each tag against PyPI's own rule, when the wheel is written, in `prove` on the wheel that was downloaded, and in `publish-pypi` before the upload. The rule is PyPI's `is_valid_platform_tag`, in `warehouse/utils/wheel.py` of `github.com/pypi/warehouse`, read at commit `27a1542` on 2026-11-20, for the macOS and Linux tags this release uses. The validators that run beside it hold less: `twine check` reads the description, and `check-wheel-contents` refuses a wheel that holds only a program (its `W007`, ignored here).

hatchling writes the wheel, through the build hook `packaging/wheel/hatch_build.py`, which hands it the program, kept byte for byte, and the tag; `package.py` writes the project it builds and keeps the archives and the npm packages. hatchling and the five packages it needs are locked in `packaging/wheel/build.txt`, each at one version with its hashes, and installed with every hash required; the stage `release` holds that each lock pins one version a package with a hash, and that `build` and `prove-musl` install nothing but from a lock. pathspec, one of the five, is MPL-2.0, which `deny.toml`'s `allow` does not list: `packaging/release.toml` admits it for that one package, as a tool that runs at build time and whose code is in no artefact, and `package.py build-licences` refuses any other package under it, and any exception wider than one package.

## The gate

GitHub enforces an environment's required reviewers only where its plan offers them (on this organisation's plan, on a public repository), and a workflow that names an environment that does not exist creates it, with no rule. So the environment is not trusted to exist or to be strict, and each publishing job checks it first: its first step after the checkout runs `packaging/gate.py`, which reads the environment `release`, its branch policies and this run's approvals through GitHub's API, and refuses unless:

- the environment has at least one required reviewer;
- its deployments are limited to chosen branches, and the one branch allowed is `main`;
- it says that administrators may not bypass it;
- a reviewer approved this run for it.

An answer that cannot be read is a refusal. A refusal fails the job before any credential is asked for, and the step's log gives each reason, as ``gate.py: the environment `release` is no gate: it names no required reviewer.`` The job `review` prints the environment's part of the verdict in every run, without failing, so a maintainer sees it before approving. The stage `release` holds that each job bound to the environment has this shape, and asks the gate about an approved run of an environment that is a gate and an unapproved run of one that is not.

"Prevent self-review" stays off: one maintainer both starts a release and approves it, and with that option on no one could approve.

## What a maintainer sets up once

In the organisation's infrastructure stack, which declares the repository:

1. An environment named `release` on the repository, whose required reviewer is the maintainer who approves releases, with "prevent self-review" off, administrators not allowed to bypass it, and deployments limited to the branch `main`. The job `review` says whether GitHub holds it so.
2. Immutable releases and the rest of the repository's settings, as the stack declares them.

In each registry, a trusted publisher names the repository `reveal-hub/munus`, the workflow's file `release.yml` and the environment `release`, all three.

1. **PyPI.** Before the first release: a pending publisher for the project `munus`, from the account's publishing page. It does not reserve the name, and someone else who registers `munus` first voids it; the first trusted upload creates the project.
2. **npm.** Before the first release: the organisation `@munus`. On the first release, the first version of each of the five packages is staged by hand from the publishing run's own files (below), since npm creates a package only from a person's sign-in, never by trusted publishing. Staging a new package makes a placeholder version, `0.0.0-stage`, which is public at once; the staged version stays hidden until approved. Then, on each package's settings: a trusted publisher as above, and "Require two-factor authentication and disallow tokens", with publishing access left at staging only, so that every version waits for the maintainer's approval.
3. **crates.io.** On the first release, the first version of each crate is published by hand (below), since crates.io takes a crate's first version only from a person's credential. Then, on each crate's settings: a trusted publisher as above, "Trusted Publishing only", and the organisation's team as an owner. The credential is then revoked.

## The first release

1. **TestPyPI, before anything else**: PyPI's rule admits each of a Linux wheel's tags, and other projects' wheels on PyPI carry a glibc and a musl tag in one name; this release has not uploaded one yet, and the check costs a minute. Upload one Linux wheel of a dry run to TestPyPI, with a TestPyPI account's credential:

   ```sh
   uvx --from twine==<twine's pin> twine upload --repository-url https://test.pypi.org/legacy/ munus-<version>-py3-none-manylinux_2_17_x86_64.manylinux2014_x86_64.musllinux_1_1_x86_64.whl
   ```

   `twine`'s pin is in `[package.metadata.pins]` of `tools/xtask/Cargo.toml`. If TestPyPI accepts it, go on. If it refuses the name, each Linux platform needs two wheels, one tagged `manylinux_2_17` and one `musllinux_1_1`, holding the same binary: a change to `packaging/release.toml` and the producer, made before the first release.
2. Make the repository public, and declare the environment `release` (above). Merge the release's change to `main`, start the workflow from `main` with `publish` unticked, and read the dry run as below; its `review` must say that the environment is a gate.
3. **crates.io**, from a clean checkout of that commit, with a credential that may publish new crates and expires within the day:

   ```sh
   cargo publish --locked -p munus-wire -p munus-kernel -p munus-cli -p munus
   ```

   Cargo publishes the four in the order of their dependencies. The workflow later compares each published crate with the one it built, so publish from that same commit, unchanged. Revoke the credential, then set up trusted publishing on each crate as above.
4. Start the workflow from `main` with `publish` ticked, read the review, and approve the environment `release`. `publish-crates` finds the four crates held as built and publishes nothing; `publish-pypi` uploads the wheels; `publish-npm` stops at the first package npm does not hold yet, and names it; `publish-github` and `verify` wait on it.
5. **npm**: download that run's artefacts, and stage the five packages from them, each platform's first, then `@munus/munus`:

   ```sh
   npm stage publish munus-darwin-arm64-<version>.tgz   # and the three others
   npm stage publish munus-munus-<version>.tgz
   npm stage list
   npm stage approve <stage-id>   # each platform's first, `@munus/munus` last
   ```

   Then set up trusted publishing on each package as above, and re-run the run's failed jobs: `publish-npm` finds the five held as built and passes, `publish-github` makes the release and tags `v<version>`, and `verify` checks every channel.

## Every later release

1. A pull request bumps the version (above). Once it is on `main`, start the workflow from `main` with `publish` ticked.
2. Read the review and the dry run's parts of the run, then approve the environment `release` for its four jobs.
3. Approve the five staged npm versions: `npm stage list`, then `npm stage approve <stage-id>` for each platform's package first and `@munus/munus` last, with the second factor: approved first, `@munus/munus` would install with no platform's package to run.
4. Re-run the job `verify` once the npm versions are approved, if it failed before.

Do not start another publishing run while staged npm versions wait: the workflow cannot see a staged version, and what npm does with a version staged twice is not known here.

## When a registry holds a version with other content

The publishing jobs stop when a registry holds this release's version with bytes other than the run's, which happens when a version was published by hand from another commit or a changed tree. That version is spent on that registry, and nothing republishes it: yank it (crates.io, PyPI) or deprecate it (npm) if it is wrong, bump the version, and release again.

## Reading a dry run

- **plan** lists every file of the release; **digests** checks the run made exactly those, and its summary is the table of each file, its size and its SHA-256.
- **crates** prints `Packaging munus-wire`, `munus-cli`, `munus`, `munus-kernel` and a `Verifying` line for each: a crate that does not build from its package fails here.
- **build** prints each artefact's SHA-256 beside the binary's. The binary in the archive, the wheel and the npm package of a platform is the same file.
- **prove** and **prove-musl** print the validators' verdicts on the wheel, what `munus describe` answered through `uvx` and `npx`, and the line `one line, ok true, command describe` for each.
- **review** prints whether the environment `release` is a gate.
- **attest** names, for each bill of materials, the artefacts it describes and their digests; a dry run attests nothing.
- Every job green, with the publishing jobs and `verify` skipped, is a dry run that passed.

## What is shown before a release is approved

The job `review` writes into the run's summary:

- the last release, the newest tag `v*` that `main` holds, and every commit since it;
- every path those commits change, with each path that `.github/CODEOWNERS` names marked as held;
- each crate of `Cargo.lock` added, removed or moved to another version, which is what changed in the bills of materials, since each bill lists the crates of the lockfile that its artefact is built from;
- whether the environment `release` is a gate.

With the job `digests`, the summary also holds each artefact's SHA-256, which is the digest that its attestations name. Before the first tag, the review says that everything is new and lists every crate the lockfile holds.

## Verifying a release

The job `verify` runs each of these after a release, and a person can run them on any artefact:

```sh
gh release verify v<version> --repo reveal-hub/munus
gh attestation verify <file> --repo reveal-hub/munus \
  --signer-workflow reveal-hub/munus/.github/workflows/release.yml \
  --source-ref refs/heads/main
uvx pypi-attestations verify pypi --repository https://github.com/reveal-hub/munus pypi:<wheel's file name>
npm audit signatures   # in a project that installed @munus/munus
```

The second refuses an attestation that a pull request or another branch made; add `--predicate-type https://cyclonedx.org/bom` to check an artefact's bill of materials. Each attestation's bundle is also an asset of the release, for a check offline (`--bundle`).

## On the day the repository is public

- **Attestations** are made in a release, and never in a dry run. A public repository's attestations go to Sigstore's public instance and its transparency log, which anyone can read and nobody can rewrite.
- **The gate**: no publishing job runs while the repository is private.
- **npm's provenance** is made only for a public package published from a public repository; the job `publish-npm` runs only then.

## Risks of the first day

Checked by no one before the first release:

- that PyPI takes this release's own wheel with both sets of tags, which its rule and other projects' wheels say it does (the TestPyPI step above settles it; `uv` installs the wheel on glibc and on musl);
- what npm does with a version staged a second time;
- the gate against the environment as GitHub will hold it: before the repository was public, GitHub held the environment `release` with deployments limited to `main`, no required reviewer and administrators allowed to bypass it, and the gate refused it;
- `publish-github` and `verify`, which no dry run reaches.

The launcher was run under pnpm and under Yarn's plug-and-play from local files with no registry, on macOS arm64 only.

## What cannot be undone

- A version published on crates.io is there for ever. It can be yanked, which stops new projects from choosing it; its content stays.
- A version used once on npm can never be used again, even after it is unpublished. A package can be unpublished only within 72 hours of its publication, and only when no other package depends on it; once every version is unpublished, no new version may be published for 24 hours. A staged version that is rejected was never published. The placeholder `0.0.0-stage` of a new package is public.
- A file uploaded to PyPI cannot be replaced: the same file name is refused for ever, even after a deletion. A release may be yanked; its files stay.
- A release on GitHub, once published with immutable releases on, cannot be changed, nor can its tag move.
- An attestation on a public repository is written to a public transparency log, and stays there.
