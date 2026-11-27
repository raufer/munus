# The case that must fail

Every lint here comes with its case, as `tools/AGENTS.md` requires, and so
does a rule of the map, a check of the census and a property of a model. This file says where each kind keeps its
case and how the case is made. `tools/xtask/tests/verify/main.rs` is the one
list of where each kind of lint keeps its case; read it first.

## Make the case from a real run

A case is never imagined. Plant the fault in a real tree, run the real tool,
and keep what it printed:

1. Plant the one fault the lint must find, and nothing else.
2. Run the lint, and read the finding it prints. It must name the planted
   line, with its id and its fix.
3. Keep that output as the case's expected text.
4. Take the fault out and run again: the same lint must pass. That is the
   control, and a case without one proves only that the lint fails.

## Where each kind keeps its case

| The lint | Its case | Read |
|---|---|---|
| a lint of `[workspace.lints]`, or a method of `clippy.toml` | a line of the planted crate, `tools/xtask/tests/verify/cases/planted.txt`, and its finding in `lints.rs`, which fails while a lint has none | `tools/xtask/tests/verify/lints.rs` |
| an ast-grep rule, `rules/<id>.yml` | an entry under `invalid:` of `tests/<id>-test.yml`, beside entries under `valid:` | `tools/xtask/src/rules/ast-grep/tests/port-001-test.yml` |
| a stage of `tools/xtask/src/rules/` | a test in `rules.rs` | `tools/xtask/tests/verify/rules.rs` |
| the map, the known findings, the trailers, the site, the generated files, the guides, the dependencies, the dry run of publishing, code written twice | a run replayed from `cases/<stage>/`, beside a control | `tools/xtask/tests/verify/guides.rs` and `tools/xtask/tests/verify/cases/guides/` |
| what holds the kernel alone | a run replayed from `tools/xtask/tests/verify/cases/kernel/`, beside a control | `tools/xtask/tests/verify/kernel.rs` |
| a check of `cli`'s census | a leaf made wrong for it | `crates/cli/cli/tests/cli/planted.rs` |
| a property of a model | a deliberate mistake that the model's checker must catch | `models/reference/tests/test_deliberate_mistakes.py` |
| a switch of a model | the property holding with the switch on, and failing with it off | `models/reference/tests/test_switches.py` |

The paths of the first five rows are under `tools/xtask/tests/verify/`, or
under `tools/xtask/src/rules/ast-grep/` for the rules.

## An ast-grep rule

A rule's file states its id, its message and its note, which is the fix
that the finding prints. Its test file holds code that must not match under
`valid:` and code that must match under `invalid:`:

```yaml
id: PORT-001
valid:
  - |
    const LIMIT: usize = 500;
invalid:
  - |
    static mut LAST: u32 = 0;
```

The stage `ast-grep` fails a rule that has no case under `invalid:`. Run the
cases alone:

```sh
ast-grep test --config tools/xtask/src/rules/ast-grep/sgconfig.yml --skip-snapshot-tests
```

## A replayed run

A stage that reads git, cargo or a tool is proved on a scratch git
repository with no remote: the tree, a branch with the plant committed,
measured against `main` with `cargo xtask verify`. The case file keeps what
git, cargo and the tools answered, the files the stage read, and what the run
printed, in sections that open `=== `; `recorded` in
`tools/xtask/tests/verify/known.rs` states the form. The test replays it over
the fake machine, holds that the run prints what the real one printed, and
asserts the start of each finding:

```rust
#[test]
fn guide_002_a_hub_that_the_change_grew_ends_two_percent_under_its_allowance() {
    assert_eq!(
        replayed(include_str!("cases/guides/grown.txt")),
        ["[GUIDE-002] crates/hosts/munus/AGENTS.md:1"]
    );
}
```

The control is a case that prints nothing: `control.txt` beside the others,
replayed to `NONE`. Run one module's cases:

```sh
cargo nextest run -p xtask -E 'test(/^guides::/)'
```

## A deliberate mistake in a model

A model's checker is shown to fail (`models/AGENTS.md`). Each case of
`models/reference/tests/test_deliberate_mistakes.py` puts one mistake into
the model, runs a short scenario, and asserts that the property it breaks is
caught. A rule that is a switch is tested on both sides instead, with
`@pytest.mark.parametrize("on", [True, False])`, as
`models/reference/tests/test_switches.py` does: the property holds when the
switch is on, and fails when it is off.

## Never

- Never write a tool's answer or a run's output into a case by hand. A case
  that the tool never printed proves nothing about the tool.
- Never add a lint without its case: `lints.rs` and the stage `ast-grep` fail
  until it has one.
- Never let one planted fault stand for two lints. Each finding must be
  traced to its one cause.
