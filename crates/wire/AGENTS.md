<!-- begin generated line -->
The published language: the shapes that the command line speaks, with their schemas.
<!-- end generated line -->
The row `wire`, which is this one crate.

## Rules

- **`wire` imports nothing of the workspace, `utils` included,** because the server's side and the clients' side both read it, and neither may reach the other through it. Held by MAP-005.
- **A published shape changes only in a way that an older client can read (OUT-003).** A field that is added is optional, every field keeps its type and its constraints, the required fields stay, and a member enters a sum only where it is open on the wire, with a name the older catch-all reads. The registry never loses a reason or a code, and keeps each reason's code and declared keys, gaining none, and each code's exit class. The rules fail safe: they also refuse some narrowings that an older client could read, and such a refusal of a change that alters no value is taught with a case in `tests/wire/breaks.rs`. Held by `tests/wire/schemas.rs`, `tests/wire/breaks.rs` and `verify`'s stage `gen`.
- **`schemas/<shape>.v1.json` is the schema its type derives, and `registry.v1.json` the registry as data, rewritten only by `cargo xtask gen`,** which runs the example `schemas` and refuses a change that an older client could not read. A file rewritten by hand escapes the crate's tests, and `verify` judges it against its copy at the base (OUT-003): never write one. Only a decided break raises the number. `OUTPUT_SCHEMA` and `DESCRIPTION_SCHEMA_V1` give the committed text.
- **A sum is closed in code and open on the wire where a newer version adds members:** a name travels as `Open<T>`, whose `Unknown<T>` only a read for `T` makes, so it enters no other sum; `Description` keeps an unknown key, an `Unknown<Description>` that names none of its members, and its value. `Reason`, `Effect` and `Description` are `#[non_exhaustive]`, and another crate asks what it needs through their methods (`ALL`, `code`, `details`, `read_only`, `destructive`). `Code` and `ExitClass` are closed for good, because a ninth exit class would change what every script that reads the exit status sees.
- **Every reason is a member of `Reason`, in `src/reason.rs` and nowhere else,** with its one code, its message, its causes, its fix and the keys of its details, so that no two crates name one reason. It is added by an edit there, a member, its place in `ALL` and an arm in each `match`, and its constructor on `Refusal`, beside the others in `src/refusal.rs`.
- **A known reason travels with its code and its declared keys, each always present as text that is not empty;** its declared keys are fixed when it is added, because a reader refuses a known reason without one, so a key added later would refuse every older writer's line. A reader accepts a key that the reason does not declare, the one way a reason carries more. The schema's clauses and the reader hold it, from `src/pairing.rs`. A refusal is made by its reason's constructor, so its message and its fix are the plane's text; one read from the wire carries what the line carried.
- **A leaf never makes `internal_error`;** only the program's outermost writer does, for a fault of the program itself, so that it still prints its one line, with no text of the fault in `details`. A setting's value it does not take is `invalid_setting`, never `invalid_value`, which is an option's.
- **A text the wire binds is a type that holds no other:** `Text` (not empty), `Path`, `Name`, `Section` (`§4.6`, or `Appendix B`). The reader and every writer use them, and a writer that gives one wrongly meets `Error`. A pattern binds the whole text, so a newline at its end is refused, though some languages' usual search would pass it.
- **`Output::new` makes a line no deeper than 127 arrays and objects, the line itself counted,** which is as deep as a reader reads. A `Description` written alone is not held to it; the crate prints none alone.
- **The reader says what it expected and what came, in a reader's words,** `expected a leaf, which is a JSON object, not a list`, naming no type of Rust; what the JSON library says of text that is not JSON stays its own. Each of the crate's objects is read from an object alone, never from a list by position.
- **A reader ignores a field that it does not know, and does not write it back.** A key given twice is refused in the crate's own objects; inside a free value, `args`, `details`, `result` or `parameters`, the last one wins.
- **A line is written in one form, by `Output::line` and nothing else,** then one `\n`: no space between tokens; a shape's keys in its schema's order, a free value's in the order they came; in a string, `"`, `\` and the control characters escaped (`\n`, `\r`, `\t`, `\b`, `\f`, the rest as `\u00XX`), and as `\u` and four lower-case hexadecimal digits delete, U+0080 to U+009F, U+2028, U+2029 and the bidirectional controls (U+061C, U+200E, U+200F, U+202A to U+202E, U+2066 to U+2069), so that every reader of lines sees one line and a terminal is sent no control; all else as it is, non-ASCII and `/` among it. A reader accepts those characters raw, as `newer.json` shows. A whole number of a shape is written with no fraction and no exponent. A number of a free value keeps its value exactly, but its spelling when written again is its writer's library's, so it is no part of the written form. Half of a surrogate pair, and a number past a 64-bit float, are refused.
- **Four things a schema cannot see, which the reader refuses:** a key given twice; half of a surrogate pair or a number past a 64-bit float; a whole number written `5.0` or `1e1`; a line deeper than 127.
- **Every example in `fixtures/<shape>/` is read, and written back byte for byte, or refused,** because the SDKs read the same files. `valid.ndjson` holds one example a line, with whole numbers only; `newer.json` pairs a later writer's line with the line written back; `numbers.json` gives the numbers a line's free values hold, compared as numbers; `invalid.json` gives `because`, a plain sentence, and `rust`, what this parser says. Held by `tests/wire/fixtures.rs`.
- **`wire` turns on `preserve_order` of `serde_json` for the workspace's build of tests,** because a schema keeps its fields in their order and a value is written back byte for byte only with it, so no crate may lean on a JSON map's default order. Held by each crate's tests, run together in `verify`.
- **A number of 64 bits travels as a string,** because numbers in A2A's metadata are doubles. No field holds one.

## Language

Owns:

- **output**: the one JSON value that a command prints, as one line: `ok`, `command`, `args`, then `result`, or `error` and `fix`, then `next_actions`.
- **refusal**: what an output carries when the command did not do what was asked: its `error`, with the code, the reason, the message and the details, and its `fix`.
- **code**: the closed class of a refusal, which sets its exit class.
- **reason**: the plane's own name for a refusal, a member of the one registry. The specification's reason is an addressee's, given when it declines a task, and the plane's refusal there cites its rule.
- **exit class**: one of the eight numbers that a command exits with, each with its meaning.
- **next action**: a command that may follow, written so that it runs as it is; a template, whose parameters are written `<name>`, lives in a leaf's `template`.
- **description**: what `describe` returns: a leaf, the tree, a word, a reason or a code, under one key that names it.
- **leaf**: a command of the tree, as its description declares it: path, template, parameters, result, examples, effect, errors and its timeout.
- **effect**: what a leaf does to the plane: read, signal, act or destructive. Not what an effector performs outside the ledger, which is the specification's.
- **open on the wire**: said of a sum whose member for the unknown keeps the text of a member it does not know.
- **voice**: whose text a string is: the plane's, a rule-maker's or a party's.
- **written form**: the one form in which a line is written.

Reads from below: nothing.

Never says: envelope, for the output, since an envelope is the typed half of a fact; canonical form, for the written form, since the specification's canonical form is a name's spelling for finding the nearest one.

Synonyms to avoid: response and reply, for output; status, for exit class; error, for a whole refusal, since `error` is its part that holds the code, the reason, the message and the details.

## Commands

```sh
cargo nextest run -p munus-wire                 # the schemas, the registry, the compatibility cases and the examples
cargo test --doc -p munus-wire                  # every public item's example
cargo xtask gen                           # rewrites the schemas and the registry from the types, and refuses a break
cargo package -p munus-wire --list              # what the crate publishes
```

## Pointers

- [`src/reason.rs`](src/reason.rs), the registry of reasons; [`src/text.rs`](src/text.rs), the spelling of each text
- [`schemas/`](schemas/output.v1.json), the committed schemas, `output` and `description`; [`registry.v1.json`](registry.v1.json), the registry as data
- [`fixtures/`](fixtures/output/valid.ndjson), the examples that every language reads
- [`tests/wire/compat.rs`](tests/wire/compat.rs), the rules of the compatibility tests
