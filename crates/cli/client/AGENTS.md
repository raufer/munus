<!-- begin generated line -->
The client of munus: it speaks the wire over HTTP to a munus server, an act, a signal, a read or a wait at a time.
<!-- end generated line -->
A crate of the row `cli`. It imports `wire` alone of the workspace, and never a context; its words are the `### client` block of `../AGENTS.md`.

## Rules

- **The client speaks the wire and nothing else:** it sends one of the wire's shapes, reads one back or a problem, and holds no rule of the plane, so that a server's answer is never the client's guess. What a call is made as is the caller's, filled from the session's seat only where it states nothing (`Client::made_as`).
- **The status of an answer's line alone says which shape it is read as:** 200 the call's, 401 none, 400 to 599 a problem that says the same status; anything else is not the shape (`src/attempt.rs`), so that a problem is never read as an answer. A receipt is an act's only with its id and digest.
- **Every attempt of a call sends the same bytes, and only no answer or the code `transient` is tried again** (`src/retries.rs`), so that an act is retried under its id and a refusal never is. A dropped wait asks again for the seconds left, so that none is cut while the server holds it.
- **An act is sure only of what an answer says of it, over every attempt** (§9, clause 3): the table of `src/lib.rs` is the rule, `src/verdict.rs` its code and `tests/client/verdict.rs` what holds it, so that an act that may have landed is never called decided.
- **A literal retry names its server and its principal, is written and read back, and holds no token** (`src/retry.rs`), so that a later process sends it, and no other author does. Held by `tests/client/retry.rs`.
- **Its tests run against a scripted server on the loopback address** (`tests/client/scripted.rs`), which answers fixed values of the wire and holds no machine.

## Commands

```sh
cargo nextest run -p munus-client     # each route, each class of failure, what a call is made as, the retries, the verdict on an act and its retry
cargo test --doc -p munus-client      # every public item's example
```

## Pointers

- [`../AGENTS.md`](../AGENTS.md), the client's words
- [`../../wire/AGENTS.md`](../../wire/AGENTS.md), the shapes it sends and reads
- [The specification](../../../docs/spec/kernel.md), §9
