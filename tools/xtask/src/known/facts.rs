// SPDX-License-Identifier: Apache-2.0
//! What `TEST-016` knows of the tests in a file: each test's name, its line,
//! how many oracles it holds, and whether it is marked to be skipped. The
//! facts come from ast-grep, the tree's one reader of syntax, run with the
//! rules of [`RULES`] over the base's and the change's copy of each file.
//!
//! - **A test** is a Rust function under an attribute `#[test]` or
//!   `#[<path>::test]`, with or without arguments, which may span lines, as
//!   `TEST-017` reads one; or a Python function named
//!   `test…` at a module's top level or in a class named `Test…`, as pytest
//!   collects them. Its name is the enclosing modules or classes and its own
//!   name, joined with `::`.
//! - **An oracle** is what a test asserts with. In Rust: an `assert!`,
//!   `assert_eq!`, `assert_ne!` or `assert_matches!` (or its `debug_` form) in
//!   its body, as `TEST-017` counts them; `#[should_panic]`; and its
//!   `expected`. In Python: an `assert` statement; a call to `raises`,
//!   `warns` or a name opening with `assert`; and the `match` of `raises` or
//!   `warns`.
//! - **A skip** in Rust is an attribute `#[ignore]`, `#[cfg_attr(…, ignore)]`
//!   or `#[cfg(…)]` other than `#[cfg(test)]` on the test or a module around
//!   it.
//! - **An attribute** is read by its syntax, not its text: its own name, or a
//!   name among the arguments of `cfg_attr`, and `expected` among the
//!   arguments of `should_panic`. So each is read on one line or several,
//!   with a reason or not, and under `cfg_attr` with any number of arguments;
//!   and a name inside a string, a comment or a longer word is none. In Python it is a decorator `skip`, `skipif`, `skipIf`, `skipUnless`,
//!   `xfail` or `expectedFailure` on the test or its class; a call of `skip`,
//!   `xfail`, `importorskip` or `skipTest` in its body; or a `pytestmark` that
//!   names a skip at the module's top level.

use std::collections::BTreeMap;

use serde_json::Value;

/// The rules that ast-grep runs to read the facts, each `<language>-<fact>`.
pub const RULES: &str = r"id: rust-test
language: Rust
rule:
  kind: function_item
  has:
    field: name
    pattern: $NAME
  follows:
    stopBy:
      not:
        any: [{ kind: attribute_item }, { kind: line_comment }, { kind: block_comment }]
    kind: attribute_item
    regex: ^#\[([A-Za-z0-9_]+::)*test(\((?s:.*)\))?\]$
---
id: rust-scope
language: Rust
rule:
  kind: mod_item
  has:
    field: name
    pattern: $NAME
---
id: rust-skip
language: Rust
rule:
  any: [{ kind: function_item }, { kind: mod_item }]
  follows:
    stopBy:
      not:
        any: [{ kind: attribute_item }, { kind: line_comment }, { kind: block_comment }]
    kind: attribute_item
    has:
      kind: attribute
      any:
        - has: { kind: identifier, regex: ^ignore$ }
        - all:
            - has: { kind: identifier, regex: ^cfg_attr$ }
            - has: { field: arguments, has: { kind: identifier, regex: ^ignore$ } }
        - all:
            - has: { kind: identifier, regex: ^cfg$ }
            - has: { field: arguments, kind: token_tree }
    not:
      regex: ^#\[cfg\(test\)\]$
---
id: rust-oracle
language: Rust
rule:
  any:
    - kind: macro_invocation
      has:
        field: macro
        regex: ^(debug_)?assert(_eq|_ne|_matches)?$
    - kind: function_item
      follows:
        stopBy:
          not:
            any: [{ kind: attribute_item }, { kind: line_comment }, { kind: block_comment }]
        kind: attribute_item
        has:
          kind: attribute
          any:
            - has: { kind: identifier, regex: ^should_panic$ }
            - all:
                - has: { kind: identifier, regex: ^cfg_attr$ }
                - has: { field: arguments, has: { kind: identifier, regex: ^should_panic$ } }
---
id: rust-expected
language: Rust
rule:
  kind: function_item
  follows:
    stopBy:
      not:
        any: [{ kind: attribute_item }, { kind: line_comment }, { kind: block_comment }]
    kind: attribute_item
    has:
      kind: attribute
      any:
        - all:
            - has: { kind: identifier, regex: ^should_panic$ }
            - has: { field: arguments, has: { kind: identifier, regex: ^expected$ } }
        - all:
            - has: { kind: identifier, regex: ^cfg_attr$ }
            - has:
                field: arguments
                has:
                  kind: token_tree
                  follows: { kind: identifier, regex: ^should_panic$ }
                  has: { kind: identifier, regex: ^expected$ }
---
id: python-test
language: Python
rule:
  kind: function_definition
  has:
    field: name
    regex: ^test
    pattern: $NAME
---
id: python-scope
language: Python
rule:
  kind: class_definition
  has:
    field: name
    pattern: $NAME
---
id: python-skip
language: Python
rule:
  any:
    - kind: decorated_definition
      has:
        kind: decorator
        regex: ^@(\w+\.)*(skip|skipif|skipIf|skipUnless|xfail|expectedFailure)\b
    - kind: call
      has:
        field: function
        regex: (^|\.)(skip|xfail|importorskip|skipTest)$
---
id: python-skip-file
language: Python
rule:
  kind: expression_statement
  regex: \b(skip|skipif|xfail)\b
  inside:
    kind: module
  has:
    kind: assignment
    has:
      field: left
      regex: ^pytestmark$
---
id: python-oracle
language: Python
rule:
  any:
    - kind: assert_statement
    - kind: call
      has:
        field: function
        regex: (^|\.)(assert\w*|raises|warns)$
    - kind: keyword_argument
      has:
        field: name
        regex: ^match$
      inside:
        stopBy: end
        kind: call
        has:
          field: function
          regex: (^|\.)(raises|warns)$
";

/// Holds what one test promises.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Test {
    /// Its name in its file: the enclosing modules or classes and its own
    /// name, joined with `::`.
    pub name: String,
    /// The line of its `fn` or `def`, counted from 1.
    pub line: u32,
    /// How many oracles it holds.
    pub oracles: usize,
    /// Whether it is marked to be skipped.
    pub skipped: bool,
}

/// One match of a rule.
#[derive(Clone, Debug)]
struct Match {
    rule: String,
    start: u64,
    end: u64,
    line: u32,
    name: String,
}

impl Match {
    fn holds(&self, other: &Self) -> bool {
        self.start <= other.start && other.end <= self.end
    }

    fn overlaps(&self, other: &Self) -> bool {
        self.start < other.end && other.start < self.end
    }

    fn is(&self, fact: &str) -> bool {
        self.rule
            .split_once('-')
            .is_some_and(|(_, own)| own == fact)
    }
}

/// Returns the tests of each file that `ast-grep scan --json=stream` printed
/// matches for, by the file as ast-grep printed it, in the order of their
/// lines.
#[must_use]
pub fn tests(stdout: &str) -> BTreeMap<String, Vec<Test>> {
    let mut files: BTreeMap<String, Vec<Match>> = BTreeMap::new();
    for found in stdout
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
    {
        if let Some((file, found)) = matched(&found) {
            files.entry(file).or_default().push(found);
        }
    }
    files
        .into_iter()
        .map(|(file, matches)| (file, of_file(&matches)))
        .collect()
}

/// Reads one match, with the file it is in.
fn matched(found: &Value) -> Option<(String, Match)> {
    let text = |at: &[&str]| {
        at.iter()
            .try_fold(found, |value, key| value.get(key))
            .and_then(Value::as_str)
            .map(str::to_owned)
    };
    let number = |at: &[&str]| {
        at.iter()
            .try_fold(found, |value, key| value.get(key))
            .and_then(Value::as_u64)
    };
    let line = number(&["range", "start", "line"])?;
    Some((
        text(&["file"])?,
        Match {
            rule: text(&["ruleId"])?,
            start: number(&["range", "byteOffset", "start"])?,
            end: number(&["range", "byteOffset", "end"])?,
            // ast-grep counts lines from 0.
            line: u32::try_from(line + 1).unwrap_or(u32::MAX),
            name: text(&["metaVariables", "single", "NAME", "text"]).unwrap_or_default(),
        },
    ))
}

/// The tests of one file, from its matches.
fn of_file(matches: &[Match]) -> Vec<Test> {
    let tests: Vec<&Match> = matches.iter().filter(|found| found.is("test")).collect();
    let whole_file = matches.iter().any(|found| found.is("skip-file"));
    let mut found: Vec<Test> = tests
        .iter()
        .filter_map(|test| {
            let python = test.rule.starts_with("python");
            let mut scopes: Vec<&Match> = matches
                .iter()
                .filter(|scope| scope.is("scope") && scope.holds(test))
                .collect();
            scopes.sort_by_key(|scope| scope.start);
            let nested = tests.iter().any(|outer| {
                outer.holds(test) && (outer.start, outer.end) != (test.start, test.end)
            });
            if python && (nested || scopes.iter().any(|scope| !scope.name.starts_with("Test"))) {
                return None;
            }
            let mut names: Vec<&str> = scopes.iter().map(|scope| scope.name.as_str()).collect();
            names.push(&test.name);
            Some(Test {
                name: names.join("::"),
                line: test.line,
                oracles: matches
                    .iter()
                    .filter(|oracle| {
                        (oracle.is("oracle") || oracle.is("expected")) && test.holds(oracle)
                    })
                    .count(),
                skipped: whole_file
                    || matches
                        .iter()
                        .any(|skip| skip.is("skip") && skip.overlaps(test)),
            })
        })
        .collect();
    found.sort_by_key(|test| test.line);
    found
}
