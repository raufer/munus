// SPDX-License-Identifier: Apache-2.0
//! The census, over a sum of two clauses of its own and a module's text written by hand: a whole
//! module gives nothing to fix, and each way a module can fall short of the one form is found in
//! the sentence that names its fix.

use super::{Form, Group, Sum};

/// A sum of two clauses, as the suite's sums are written.
#[derive(Clone, Copy, Debug)]
enum Clause {
    /// The first clause.
    TheFirstHolds,
    /// The second clause, whose sentence runs over two lines of a doc.
    TheSecondHolds,
}

/// Returns a clause's name.
const fn name(clause: Clause) -> &'static str {
    match clause {
        Clause::TheFirstHolds => "the_first_holds",
        Clause::TheSecondHolds => "the_second_holds",
    }
}

/// Returns a clause's sentence.
const fn holds(clause: Clause) -> &'static str {
    match clause {
        Clause::TheFirstHolds => "the first holds (§1.1)",
        Clause::TheSecondHolds => "the second holds, whatever the first did before it",
    }
}

/// The group of the two clauses.
const SUM: Sum<Clause> = Sum {
    group: "two clauses",
    runner: "two::run",
    all: &[Clause::TheFirstHolds, Clause::TheSecondHolds],
    name,
    holds,
};

/// How the module below writes the one form.
const FORM: Form = Form {
    on: "on a test's store",
    factory: "Places::named",
    drive: "drive",
};

/// A module whose every member has its test in the one form, its doc opening with its clause's
/// sentence, one body laid out as `rustfmt` lays out a long call.
const WHOLE: &str = "
/// The first holds (§1.1).
///
/// Scenario: the first.
#[test]
fn the_first_holds() {
    let factory = Places::named(word(Clause::TheFirstHolds));

    let ran = drive(two::run(Clause::TheFirstHolds, &factory));

    assert_eq!(ran, Ok(Ran::Held));
}

/// The second holds, whatever the first
/// did before it.
///
/// Scenario: the second.
#[test]
fn the_second_holds() {
    let factory = Places::named(word(Clause::TheSecondHolds));

    let ran = drive(two::run(
        Clause::TheSecondHolds,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}
";

/// Returns the findings of the census over a module's text: the untested, the unnamed and the
/// unsaid.
fn found(text: &str) -> [Vec<String>; 3] {
    let group = Group::new(FORM, SUM, "clauses/two.rs", text);
    [group.untested(), group.unnamed(), group.unsaid()]
}

/// A module whose every member has its test in the one form gives nothing to fix.
///
/// Scenario: a sum of two clauses, and a module that writes a test for each, named as its clause,
/// its doc opening with its clause's sentence over one line and over two, and its body the one
/// form, laid out on one line a call and as `rustfmt` breaks a long call.
///
/// Expected behavior:
/// - no member is untested, no test is unnamed, and no doc is unsaid.
#[test]
fn a_module_whose_every_member_has_its_test_in_the_one_form_gives_nothing_to_fix() {
    let none: [Vec<String>; 3] = [Vec::new(), Vec::new(), Vec::new()];

    assert_eq!(found(WHOLE), none);
}

/// A member with no test, a test that names no member, a body out of the form and a doc that
/// opens with another sentence are each found, in the sentence that names the fix.
///
/// Scenario: the whole module changed in one way each: the second test removed; renamed as no
/// clause; asserting another answer than that the clause held; and its doc opening with another
/// sentence.
///
/// Expected behavior:
/// - with the test removed, the second member is untested, and its fix gives the one body;
/// - renamed, the second member is untested and the test names no member;
/// - out of the form, the second member is untested and the test is told the body it must have;
/// - with another sentence, its doc is unsaid, and its fix gives the clause's sentence.
#[test]
fn each_way_a_module_falls_short_of_the_one_form_is_found_with_its_fix() {
    let (removed, _) = WHOLE.split_once("/// The second").unwrap();
    let renamed = WHOLE.replace("fn the_second_holds()", "fn the_second()");
    let (before, after) = WHOLE.rsplit_once("Ok(Ran::Held)").unwrap();
    let lacked = format!("{before}Ok(Ran::Lacked){after}");
    let other = WHOLE.replace("did before it.", "did.");
    let body = "let factory = Places::named(word(Clause::TheSecondHolds)); let ran = drive(two::run(Clause::TheSecondHolds, &factory)); assert_eq!(ran, Ok(Ran::Held));";
    let untested = format!(
        "The clause `the_second_holds` of the group of two clauses has no test on a test's store: no test of `clauses/two.rs` under its name runs `Clause::TheSecondHolds` — fix: Add the test `the_second_holds`, whose body is `{body}` and whose doc opens with the clause's sentence"
    );

    assert_eq!(found(removed), [vec![untested.clone()], vec![], vec![]]);
    assert_eq!(
        found(&renamed),
        [
            vec![untested.clone()],
            vec![
                "The test `the_second` of `clauses/two.rs` names no member of the group of two clauses — fix: Name the test as the clause its body runs, or remove it".to_owned()
            ],
            vec![],
        ]
    );
    assert_eq!(
        found(&lacked),
        [
            vec![untested],
            vec![format!(
                "The test `the_second_holds` of `clauses/two.rs` does not run its clause in the one form: its body is `letfactory=Places::named(word(Clause::TheSecondHolds));letran=drive(two::run(Clause::TheSecondHolds,&factory));assert_eq!(ran,Ok(Ran::Lacked));` — fix: Make its body `{body}`"
            )],
            vec![],
        ]
    );
    assert_eq!(
        found(&other),
        [
            vec![],
            vec![],
            vec![
                "The doc of the test `the_second_holds` of `clauses/two.rs` opens with `The second holds, whatever the first did.`, not its clause's sentence — fix: Open it with `The second holds, whatever the first did before it.`".to_owned()
            ],
        ]
    );
}
