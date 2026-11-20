# Sums and failure

How alternatives, failure and suppressions are written. The rules are the
root hub's: a closed sum is matched in full, there is no panic and no
`unsafe`, and a suppression names its lint and its reason in place. The lints
that hold them are in `[workspace.lints]` of the root `Cargo.toml`.

## Alternatives are a sum

When a value is one of several kinds, write an `enum` with a case for each,
and give each case only the fields it holds. Never a flag beside a value, and
never a `bool` parameter: `clippy::fn_params_excessive_bools` refuses one,
with the threshold of `clippy.toml` at zero.

- `crates/cli/cli/src/form.rs`: `Form` is `Json` or `Human`, where a flag
  would have said `human: bool`.
- `crates/contexts/plane/domain/kernel/src/shape/task.rs`: `Task` is one case
  for each position, and each case is a struct of its own fields.
- `crates/wire/src/exit.rs`: `ExitClass` is closed for good, and its doc
  comment says why.

## Reading a sum

```rust
pub const fn number(self) -> u8 {
    match self {
        Self::Success => 0,
        Self::Generic => 1,
        // … one arm for each case, and no `_`
    }
}
```

That is `ExitClass::number` in `crates/wire/src/exit.rs`. A case added later
then stops the build at every `match` that must say what becomes of it.

- `clippy::wildcard_enum_match_arm` refuses a `_` arm over an enum, and
  `clippy::match_wildcard_for_single_variants` a `_` that stands for one case.
- In the kernel, `SUM-001` refuses more forms on the sums of positions, as
  `crates/contexts/plane/domain/kernel/AGENTS.md` says. Its cases are in
  `tools/xtask/src/rules/ast-grep/tests/sum-001-test.yml`.
- A sum that a later version may grow on the wire is open there and closed in
  code: `crates/wire/AGENTS.md` says how, and `crates/wire/src/open.rs` is the
  type.

## Failure is a value

No `unwrap`, `expect`, `panic!`, `todo!`, `unimplemented!` or `unreachable!`,
no indexing by `[]` and no slicing of a string: each is denied outside tests.
Write instead:

| Instead of | Write |
|---|---|
| `x.unwrap()` | `x?`, or a `match` that says what the other case means |
| `v[i]` | `v.get(i)`, and handle `None` |
| `&s[..n]` | a method that cannot split a character, such as `s.chars().take(n)` |
| `panic!("cannot happen")` | a type in which it cannot happen, or a case that says what failed |

A function that returns `Result` says when it fails under `# Errors` in its
doc comment; Clippy's pedantic group asks for it. Read `Tree::read` in
`tools/xtask/src/stages/guides/tree.rs`.

Keep each kind of failure apart, with a type for each:

- In `xtask`, a finding is the change's fault and a tool failure never is.
  `tools/xtask/src/finding.rs` holds `Finding`, `ToolFailure` and the
  `Outcome` that carries both; a stage returns an `Outcome` and never exits.
- In `cli`, a refusal is data that the output carries, and an `Error` is a
  fault of the program. `crates/cli/cli/src/error.rs` says so in its first
  lines, and each member of `Error` is a condition whose message names no
  value.

Never discard a result that can fail: return it, or say in code what its
failure means.

Tests may unwrap, expect, panic and index: `clippy.toml` allows it, since a
test's failure is its panic.

## A suppression, when one is right

A lint that fires on code that is right is suppressed on the one item, with
its reason:

```rust
#[expect(
    clippy::disallowed_methods,
    reason = "OUT-001: this is the one writer of the one output, and of the one note of a fault"
)]
pub fn main(
```

That is `crates/cli/cli/src/write.rs`. `#[expect]` fails once the lint no
longer fires (`unfulfilled_lint_expectations`), so a stale suppression is
found. The reason names the rule it serves, in a sentence.

What is refused, and by what:

| Form | Refused by |
|---|---|
| `#[allow(…)]`, or one under `cfg_attr` | `clippy::allow_attributes` |
| `#[expect(…)]` with no reason | `clippy::allow_attributes_without_reason` |
| `#![allow(…)]` on a module or a crate | `LINTS-002` |
| a comment that opens `ast-grep-ignore` | `LINTS-002` |
| a row added to `known.toml` | `KNOWN-001`, until a commit's trailer names it |

A copy of code that is meant is marked in place for `jscpd`, with a reason;
`tools/AGENTS.md` gives the marker.

## `unsafe`

`unsafe_code` is forbidden in every crate, and `forbid` cannot be lifted by
an `#[expect]`. Write safe code, or stop and ask.
