# Hubs

How an `AGENTS.md` hub is written. The rules on hubs are the root hub's; the
lints that hold them are `GUIDE-001` to `GUIDE-003`, in
`tools/xtask/src/stages/guides/`, whose `mod.rs` says what each holds.

## Where a hub is, and its class

`tools/xtask/src/stages/guides/class.rs` is the one list. It computes where
the root hub's rule requires a hub (`required`, with the members in
`MEMBERS`), and gives each hub its class (`class`). A class
sets the hub's allowance in lines and tokens, and whether it carries
`## Language`; read `Class::lines`, `Class::tokens` and `Class::speaks`.

To find a hub's class, find its folder in `LISTED`, or, for a crate, whether
its name is in `SPEAKING_CRATES`.

## Its form

A hub is a header, then the fixed sections in their order: `## Rules`,
`## Map`, `## Language`, `## Commands`, `## Pointers`. A section that does not
apply is left out; none is added. The header holds no heading and a dozen
lines at most. Read `crates/AGENTS.md`, which has all five, and
`crates/hosts/AGENTS.md`, a small one.

### The header

A hub of a crate, a row, a context or a layer opens with its generated
first line, then one or two lines by hand that say where it stands and what
it imports:

```markdown
<!-- begin generated line -->
What speaks only the wire.
<!-- end generated line -->
The row `cli`. Its crates import `wire`, `utils` and one another, and never a context.
```

That is `crates/cli/AGENTS.md`. The generated line is a crate's first `//!`
line, a folder's inside a crate from its module, or a row's, a context's or a
layer's `says` in `crates/map.toml` (`tools/xtask/src/stages/guides/tree.rs`).
To change it, change that source, then run `cargo xtask gen`.

The root hub and a member's hub (`docs/AGENTS.md`, `models/AGENTS.md`) open
with a line by hand that says what the folder is.

### `## Rules`

Each rule is one bullet: a bold clause that stands alone, its reason in one
clause, and what holds it.

```markdown
- **The clients' side never imports a context:** connectors and cli reach the server only through wire, because the two stacks split there. Held by MAP-003.
```

That is `crates/AGENTS.md`. The reason opens with "so that" or "because". The
holder is a lint id, a Clippy lint, a stage or a test file, named wherever
one holds the rule. A rule that holds in a folder belongs to that folder's
hub alone; a hub below never repeats one from above.

### `## Map`

The map is generated: one line for each child, the places and crates whose
nearest hub is this one, each with its own first line. Write the markers once,
and let `cargo xtask gen` fill them:

```markdown
<!-- begin generated map -->
<!-- end generated map -->
```

A member whose folders are not crates (`docs/AGENTS.md`, `models/AGENTS.md`)
keeps a map by hand, one line for each folder or file that matters.

### `## Language`

Required in the workspace hub and in a language hub, refused in the others.
Its parts, each left out when empty:

| Part | It holds | Read |
|---|---|---|
| `Owns:` | each word the folder owns, `- **word**: its one meaning.` | `crates/AGENTS.md` |
| `Reads from below:` | the words it uses as a lower row or crate means them | `crates/cli/AGENTS.md` |
| `Translates at:` | the modules where another tool's words become its own | `tools/AGENTS.md` |
| `Never says:` | a word it must not use, and for what | `crates/wire/AGENTS.md` |
| `Synonyms to avoid:` | the other words for one of its own | `models/AGENTS.md` |

A crate whose words its row's hub holds has a `### <crate>` block there, as
`crates/cli/AGENTS.md` has `### cli`. A word of the plane comes from the
specification, as `crates/contexts/plane/AGENTS.md` says.

### `## Commands` and `## Pointers`

Commands are one fenced `sh` block, a command a line, with what it does after
`#`. Each runs as written, from the folder the hub says. Pointers are links,
each with what it is for.

## What `GUIDE-001` resolves

`tools/xtask/src/stages/guides/claims.rs` says it at its top. In practice:

- a link resolves from the hub's folder, as a renderer reads it;
- a code span with a `/` whose first part is a file or folder at the root or
  beside the hub claims a path, tried beside the hub, then from the root; a
  span with `<`, `*`, a space and the like is prose, not a path;
- a code span like `cli::run` or `wire::Output::line()` names code, and its
  last name must be defined in that crate's sources;
- a token of the form of a lint id, capitals, a hyphen and three digits,
  whose family (the part before the hyphen) is that of an id the registry
  holds must be an id of an entry: `cargo xtask explain` lists them. A
  token of another family, such as a digest's name, is no id. So never
  write an id as an example.

Every hub is also reached from the root by links: the generated maps do it,
and a hub outside them is linked from `## Pointers` above it.

## The allowance

A token is four characters. Measure a hub:

```sh
wc -lm crates/AGENTS.md   # lines, then characters; tokens are characters / 4
```

`GUIDE-002` holds each hub within its class's lines and tokens, a hub that
the change grew 2% under both, the allowances along each chain within 7,800
tokens, and the hubs of a chain within 32 KiB (`budget.rs`). An allowance is
never a known finding. When a hub is full, move a fact to its one home: a
rule that only one crate obeys goes to that crate's hub; a how goes to a
skill; a long reason goes to the module that holds the rule.

## Reading a finding

| Finding | What it means | What to do |
|---|---|---|
| `[GUIDE-001]` a link or path names nothing | the thing moved or is gone | name its present path, or remove the line |
| `[GUIDE-001]` an id names no lint | no entry of the registry holds the id | name the lint that holds the rule, or drop the id and keep the rule |
| `[GUIDE-002]` | the hub is past its allowance | move facts to their homes, as above |
| `[GUIDE-003]` | a hub is missing, or out of form | write it, or put its sections in order |
| `[gen]` on a hub | its generated lines are stale | run `cargo xtask gen` |
