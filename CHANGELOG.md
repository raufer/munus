# Changelog

Each release of munus and what it changed on a public surface, newest first. This file is written from the data under `changes/`, and [the versioning policy](docs/versioning.md) says what a version promises.

## 0.1.0

### Added

- `munus describe` describes a command of the tree, a reason, a code or a word of the specification, as one line of JSON or, with `--human`, in a readable form. (`munus describe`)
- What `munus describe` returns is one object whose one key names what it describes: `leaf`, `tree`, `word`, `reason` or `code`. (`description.v1`)
- A command exits with 0 when it did what was asked, and with 1 to 7 for the seven codes of a refusal. (`exit-classes`)
- Every command prints one line of JSON, which says whether the command did what was asked and holds its result or its refusal, with the commands that may follow. (`output.v1`)
- The registry of reasons and codes is published as data, each reason with its code, its message, its causes, its fix and the keys of its details. (`registry.v1`)
- The repository holds the kernel specification, version 5, which is under revision. (`specification`)
- The crate `munus-wire` holds the wire's shapes in Rust, the reader that checks a line and the one writer of a line. (`munus-wire`)
