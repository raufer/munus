// SPDX-License-Identifier: Apache-2.0
//! The storage suite's clauses on a real Postgres, each a test of its own, so that each is timed
//! alone and nextest runs them side by side; the test that the list is whole, read from the five
//! modules' own text; the test that the kill harness's clauses are each run by the crate's kill
//! tests, read from `src/kills.rs`; and the test that no two clauses name their places alike, so
//! that tests in one process never meet.
//!
//! | Module | Its tests |
//! |---|---|
//! | `ledger` | one for each member of `store_suite::ledger::Clause`, the clauses of a step |
//! | `beside` | one for each member of `store_suite::beside::Clause`, what takes no revision |
//! | `courier` | one for each member of `store_suite::courier::Clause`, the courier |
//! | `followers` | one for each member of `store_suite::followers::Clause`, followers |
//! | `operator` | one for each member of `store_suite::operator::Clause`, the operator |
//!
//! A test of these modules is named as its clause, its doc opens with the clause's sentence, and
//! its body is one form: it runs the clause by its member through the suite's runner for one
//! clause, on places named by the clause's word, and asserts that the clause held. The kill
//! harness's clauses start children of the crate's own test binary, so they are run by its unit
//! tests, `src/kills.rs`, beside the cases that must fail.

mod beside;
mod courier;
mod followers;
mod ledger;
mod operator;

use std::collections::BTreeSet;
use std::fmt::Debug;

use store_suite::beside::Clause as Beside;
use store_suite::courier::Clause as Courier;
use store_suite::followers::Clause as Followers;
use store_suite::kills::Clause as Kills;
use store_suite::ledger::Clause as Step;
use store_suite::operator::Clause as Operator;

/// The text of the crate's kill tests, which name each clause of the kill harness they run.
const KILLS: &str = include_str!("../../src/kills.rs");

/// Holds a member of a group's closed sum of clauses, as the suite gives it.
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
struct Written {
    /// The test's name.
    name: String,
    /// Its body, with no white space.
    body: String,
    /// Its doc's first paragraph, its lines joined by a space.
    opens: String,
}

/// Holds a group: its words, the file of its tests, its members and the tests that file writes.
struct Group {
    /// What the group holds, in the suite's words.
    holds: &'static str,
    /// The file of its tests, beside this one.
    file: &'static str,
    /// Every member of its sum, in the sum's order.
    members: Vec<Member>,
    /// Every test its file writes, in the file's order.
    tests: Vec<Written>,
}

impl Group {
    /// Returns the member a test runs, if the test is named as its clause and its body is the one
    /// form.
    fn tested(&self, test: &Written) -> Option<&Member> {
        self.members
            .iter()
            .find(|member| member.name == test.name && bare(&member.body) == test.body)
    }

    /// Returns a sentence for each member that no test runs under its clause's name.
    fn untested(&self) -> Vec<String> {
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
                    "The clause `{}` of the group of {} has no test on Postgres: no test of `{}` under its name runs `Clause::{}` — fix: Add the test `{}`, whose body is `{}` and whose doc opens with the clause's sentence",
                    member.name, self.holds, self.file, member.called, member.name, member.body
                )
            })
            .collect()
    }

    /// Returns a sentence for each test that is named as no clause of the group, or that does not
    /// run its clause in the one form.
    fn unnamed(&self) -> Vec<String> {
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
    fn unsaid(&self) -> Vec<String> {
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

/// A function of a sum of clauses that gives one of its words for a member: its name or its
/// sentence.
type Words<C> = fn(C) -> &'static str;

/// Returns each member of a group's sum, in its order, with its clause's name and sentence, and
/// the body of its test, which runs it through `runner`.
fn members<C: Copy + Debug>(
    all: &[C],
    (name, holds): (Words<C>, Words<C>),
    runner: &str,
) -> Vec<Member> {
    all.iter()
        .map(|clause| Member {
            called: format!("{clause:?}"),
            name: name(*clause),
            holds: holds(*clause),
            body: format!(
                "let factory = Schemas::named(word(Clause::{clause:?})); let ran = runtime().block_on({runner}(Clause::{clause:?}, &factory)); assert_eq!(ran, Ok(Ran::Held));"
            ),
        })
        .collect()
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
            let above: Vec<&str> = lines[..at]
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
            let mut below = lines[at + 1..].iter().take_while(|line| **line != "}");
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

/// Returns the five groups whose clauses are each a test of their own, each with the tests its
/// module writes.
fn groups() -> [Group; 5] {
    [
        Group {
            holds: "a step",
            file: "clauses/ledger.rs",
            members: members(Step::ALL, (Step::name, Step::holds), "ledger::run"),
            tests: written(ledger::TEXT),
        },
        Group {
            holds: "what takes no revision",
            file: "clauses/beside.rs",
            members: members(Beside::ALL, (Beside::name, Beside::holds), "beside::run"),
            tests: written(beside::TEXT),
        },
        Group {
            holds: "the courier",
            file: "clauses/courier.rs",
            members: members(
                Courier::ALL,
                (Courier::name, Courier::holds),
                "courier::run",
            ),
            tests: written(courier::TEXT),
        },
        Group {
            holds: "followers",
            file: "clauses/followers.rs",
            members: members(
                Followers::ALL,
                (Followers::name, Followers::holds),
                "followers::run",
            ),
            tests: written(followers::TEXT),
        },
        Group {
            holds: "the operator",
            file: "clauses/operator.rs",
            members: members(
                Operator::ALL,
                (Operator::name, Operator::holds),
                "operator::run",
            ),
            tests: written(operator::TEXT),
        },
    ]
}

/// Every member of the five groups has its test on Postgres under its name, and every test of
/// theirs names one.
///
/// Scenario: the members of the storage suite's closed sums of the clauses of a step, of what
/// takes no revision, of the courier, of followers and of the operator, each with its clause's
/// name and sentence; and the tests of the modules `ledger`, `beside`, `courier`, `followers` and
/// `operator` as the crate holds them, each read as its name, its body and its doc's first
/// paragraph.
///
/// Expected behavior:
/// - each member has a test, named as its clause, whose body runs it through its group's runner
///   and asserts that it held;
/// - each test is named as a clause of its group, and its body is that one form;
/// - each test's doc opens with its clause's sentence.
#[test]
fn every_member_of_the_five_groups_has_its_test_under_its_name_and_every_test_names_one() {
    let groups = groups();

    let untested: Vec<String> = groups.iter().flat_map(Group::untested).collect();
    let unnamed: Vec<String> = groups.iter().flat_map(Group::unnamed).collect();
    let unsaid: Vec<String> = groups.iter().flat_map(Group::unsaid).collect();

    assert_eq!(untested, Vec::<String>::new());
    assert_eq!(unnamed, Vec::<String>::new());
    assert_eq!(unsaid, Vec::<String>::new());
}

/// Returns whether the crate's kill tests call a clause of the kill harness, under the suite's
/// module `kills`: by its function, or by `tallied`, which runs the one clause and gives its tally.
fn called(clause: Kills) -> bool {
    let by = |function: &str| KILLS.contains(&format!("kills::{function}("));
    match clause {
        Kills::AcknowledgedStepsOutliveTheEndOfTheirProcess => by(clause.name()) || by("tallied"),
    }
}

/// Every clause of the kill harness is run by the crate's kill tests.
///
/// Scenario: the members of the storage suite's closed sum of the kill harness's clauses, and the
/// text of the crate's kill tests, `src/kills.rs`, which start children of the crate's own test
/// binary and so are its unit tests. The harness's one clause may be run through the suite's
/// `tallied`, which runs it as its function does and gives the tally of its kills beside it.
///
/// Expected behavior:
/// - the kill tests call each member's clause under the suite's module `kills`, by its function
///   or, for the one clause, by `tallied`.
#[test]
fn every_clause_of_the_kill_harness_is_run_by_the_crate_s_kill_tests() {
    let unrun: Vec<&str> = Kills::ALL
        .iter()
        .filter(|clause| !called(**clause))
        .map(|clause| clause.name())
        .collect();

    assert_eq!(unrun, Vec::<&str>::new());
}

/// Each clause's places are named by a word that no other clause's are.
///
/// Scenario: every member of the five groups, and the word that opens the name of each schema its
/// test makes, as when every test runs in one process at once.
///
/// Expected behavior:
/// - no two members, of one group or of the five, have one word.
#[test]
fn each_clause_s_places_are_named_by_a_word_that_no_other_clause_s_are() {
    let steps = Step::ALL.iter().map(|clause| ledger::word(*clause));
    let besides = Beside::ALL.iter().map(|clause| beside::word(*clause));
    let couriers = Courier::ALL.iter().map(|clause| courier::word(*clause));
    let following = Followers::ALL.iter().map(|clause| followers::word(*clause));
    let operators = Operator::ALL.iter().map(|clause| operator::word(*clause));
    let words: Vec<String> = steps
        .chain(besides)
        .chain(couriers)
        .chain(following)
        .chain(operators)
        .collect();

    let distinct: BTreeSet<&String> = words.iter().collect();

    assert_eq!(distinct.len(), words.len(), "{words:?}");
}
