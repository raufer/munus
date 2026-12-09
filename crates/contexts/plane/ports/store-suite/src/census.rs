// SPDX-License-Identifier: Apache-2.0
//! The census of a store's tests that run each clause of a group alone, so that each is timed
//! alone: read from the text of the module that holds them, each member of the group's closed sum
//! has its test there, named as its clause, its doc opening with the clause's sentence, and its
//! body one form, which makes places named by the clause's word, runs the clause by its member
//! through the group's runner and asserts that it held.
//!
//! A store's tests say how they write that form, a [`Form`], and which group a module runs, a
//! [`Sum`]. The [`Group`] made of both and of the module's text says each member that has no test,
//! each test that names no member or breaks the form, and each doc that does not open with its
//! clause's sentence, each in a sentence that names its fix.
//!
//! A test is a function under an attribute that opens a line and whose path ends in `test`, with
//! the `///` lines above it. Bodies compare with no white space and no comma before a closing
//! parenthesis, so that the layouts `rustfmt` gives one body compare equal.

use std::fmt::Debug;

/// A function of a sum of clauses that gives one of its words for a member: its name or its
/// sentence.
pub type Words<C> = fn(C) -> &'static str;

/// How a store's tests write the one form, and where a sentence says they run.
///
/// The form is `let factory = <factory>(word(Clause::<member>)); let ran =
/// <drive>(<runner>(Clause::<member>, &factory)); assert_eq!(ran, Ok(Ran::Held));`, the member as
/// its sum calls it and the runner its [`Sum`]'s.
#[derive(Clone, Copy, Debug)]
pub struct Form {
    /// Where the clauses run, as a sentence says it: `on Postgres`.
    pub on: &'static str,
    /// The call that makes a factory of places from the clause's word: `Schemas::named`.
    pub factory: &'static str,
    /// The call that drives the runner's future to its end: `runtime().block_on`.
    pub drive: &'static str,
}

impl Form {
    /// Returns the body of the test that runs a member, as its sum calls it, through a runner.
    fn body(self, runner: &str, called: &str) -> String {
        format!(
            "let factory = {}(word(Clause::{called})); let ran = {}({runner}(Clause::{called}, &factory)); assert_eq!(ran, Ok(Ran::Held));",
            self.factory, self.drive
        )
    }
}

/// A group of the suite, as a module of a store's tests runs its clauses alone.
#[derive(Clone, Copy, Debug)]
pub struct Sum<C: 'static> {
    /// What the group holds, in the suite's words: `a step`.
    pub group: &'static str,
    /// The suite's runner of one clause of the group, as a test calls it: `ledger::run`.
    pub runner: &'static str,
    /// Every member of the group's closed sum, in its order: `ledger::Clause::ALL`.
    pub all: &'static [C],
    /// The clause's name, which is its function's: `ledger::Clause::name`.
    pub name: Words<C>,
    /// The sentence the clause holds: `ledger::Clause::holds`.
    pub holds: Words<C>,
}

/// Holds a member of a group's closed sum, with the body of its test.
#[derive(Debug)]
struct Member {
    /// The member, as the sum calls it.
    called: String,
    /// The clause's name, which is its function's.
    name: &'static str,
    /// The sentence the clause holds.
    holds: &'static str,
    /// The body of the clause's test.
    body: String,
}

/// Holds a test as a module's text writes it.
#[derive(Debug)]
struct Written {
    /// The test's name.
    name: String,
    /// Its body, with no white space.
    body: String,
    /// Its doc's first paragraph, its lines joined by a space.
    opens: String,
}

/// A group as a module of a store's tests runs it: where it runs, what it holds, the module's
/// file, each member with the body its test must have, and each test the module writes.
#[derive(Debug)]
pub struct Group {
    /// Where the clauses run, as a sentence says it.
    on: &'static str,
    /// What the group holds, in the suite's words.
    holds: &'static str,
    /// The module's file, as the store's tests name it.
    file: &'static str,
    /// Every member of its sum, in the sum's order.
    members: Vec<Member>,
    /// Every test the module writes, in the module's order.
    tests: Vec<Written>,
}

impl Group {
    /// Returns the group of `sum` as the store's tests in `form` run it, with each test that
    /// `text`, the text of their module `file`, writes.
    #[must_use]
    pub fn new<C: Copy + Debug>(form: Form, sum: Sum<C>, file: &'static str, text: &str) -> Self {
        let members = sum
            .all
            .iter()
            .map(|clause| {
                let called = format!("{clause:?}");
                Member {
                    body: form.body(sum.runner, &called),
                    called,
                    name: (sum.name)(*clause),
                    holds: (sum.holds)(*clause),
                }
            })
            .collect();
        Self {
            on: form.on,
            holds: sum.group,
            file,
            members,
            tests: written(text),
        }
    }

    /// Returns the member a test runs, if the test is named as its clause and its body is the one
    /// form.
    fn tested(&self, test: &Written) -> Option<&Member> {
        self.members
            .iter()
            .find(|member| member.name == test.name && bare(&member.body) == test.body)
    }

    /// Returns a sentence for each member that no test runs under its clause's name.
    #[must_use]
    pub fn untested(&self) -> Vec<String> {
        let tested: Vec<&str> = self
            .tests
            .iter()
            .filter_map(|test| self.tested(test))
            .map(|member| member.called.as_str())
            .collect();
        self.members
            .iter()
            .filter(|member| !tested.contains(&member.called.as_str()))
            .map(|member| {
                format!(
                    "The clause `{}` of the group of {} has no test {}: no test of `{}` under its name runs `Clause::{}` — fix: Add the test `{}`, whose body is `{}` and whose doc opens with the clause's sentence",
                    member.name, self.holds, self.on, self.file, member.called, member.name, member.body
                )
            })
            .collect()
    }

    /// Returns a sentence for each test that is named as no clause of the group, or that does not
    /// run its clause in the one form.
    #[must_use]
    pub fn unnamed(&self) -> Vec<String> {
        self.tests
            .iter()
            .filter(|test| self.tested(test).is_none())
            .map(|test| {
                self.members
                    .iter()
                    .find(|member| member.name == test.name)
                    .map_or_else(
                        || {
                            format!(
                                "The test `{}` of `{}` names no member of the group of {} — fix: Name the test as the clause its body runs, or remove it",
                                test.name, self.file, self.holds
                            )
                        },
                        |member| {
                            format!(
                                "The test `{}` of `{}` does not run its clause in the one form: its body is `{}` — fix: Make its body `{}`",
                                test.name, self.file, test.body, member.body
                            )
                        },
                    )
            })
            .collect()
    }

    /// Returns a sentence for each test whose doc does not open with its clause's sentence.
    #[must_use]
    pub fn unsaid(&self) -> Vec<String> {
        self.tests
            .iter()
            .filter_map(|test| {
                let said = sentence(self.tested(test)?.holds);
                (test.opens != said).then(|| {
                    format!(
                        "The doc of the test `{}` of `{}` opens with `{}`, not its clause's sentence — fix: Open it with `{said}`",
                        test.name, self.file, test.opens
                    )
                })
            })
            .collect()
    }
}

/// Returns each test of a module's text: a function under an attribute whose path ends in `test`,
/// with the doc above its attributes and its body.
fn written(text: &str) -> Vec<Written> {
    let lines: Vec<&str> = text.lines().collect();
    lines
        .iter()
        .enumerate()
        .filter(|(_, line)| line.starts_with("#[") && line.ends_with("test]"))
        .map(|(at, _)| {
            let above: Vec<&str> = lines
                .get(..at)
                .unwrap_or_default()
                .iter()
                .rev()
                .map_while(|line| line.strip_prefix("///"))
                .collect();
            let opens: Vec<&str> = above
                .iter()
                .rev()
                .map(|line| line.trim())
                .take_while(|line| !line.is_empty())
                .collect();
            let mut below = lines
                .get(at + 1..)
                .unwrap_or_default()
                .iter()
                .take_while(|line| **line != "}");
            let name = below
                .next()
                .and_then(|line| line.strip_prefix("fn "))
                .and_then(|line| line.split_once('('))
                .map_or("", |(name, _)| name);
            Written {
                name: name.to_owned(),
                body: bare(&below.copied().collect::<String>()),
                opens: opens.join(" "),
            }
        })
        .collect()
}

/// Returns code with no white space and no comma before a closing parenthesis, so that the
/// layouts `rustfmt` gives one body compare equal.
fn bare(code: &str) -> String {
    let bare: String = code
        .chars()
        .filter(|letter| !letter.is_whitespace())
        .collect();
    bare.replace(",)", ")")
}

/// Returns a clause's sentence as a test's doc opens with it: a capital first, a full stop last.
fn sentence(holds: &str) -> String {
    let mut letters = holds.chars();
    letters.next().map_or_else(String::new, |first| {
        format!("{}{}.", first.to_uppercase(), letters.as_str())
    })
}

#[cfg(test)]
mod tests;
