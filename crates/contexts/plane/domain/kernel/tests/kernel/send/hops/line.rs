// SPDX-License-Identifier: Apache-2.0
//! The line a guard reads from the rules in force (§6.2, §6.7): one clause of the grammar of the
//! guard's shape and effect, or a fault or a stop; and the share's exact form.

use munus_kernel::rules::guards::{self, Guard};
use munus_kernel::shape::ask::{Fault, NotBuilt, Stop};
use munus_kernel::shape::ledger::Time;
use munus_kernel::shape::rules::{Bound, Clause, Effect, Gate, Layer, Line, Modal, Reads, Share};

use crate::talk::{line, lined};

/// `clause` with its layer `layer`.
fn layered(clause: Clause, layer: Layer) -> Clause {
    Clause { layer, ..clause }
}

/// The line on hops is the one clause of the grammar of its shape and effect, or the charter's
/// beside it; two clauses of the grammar, one of another shape or one of another effect each fault
/// or stop.
///
/// Scenario: the line on hops read from: the default clause; that clause twice; a clause of
/// `hops` that reads a length of a day; one that gates on a cap; one that reads nothing; the
/// default clause beside a clause of the charter of the same name at 1, in either order (§6.2,
/// §6.7: the owner "sets another value"); and the rules with no clause of `hops`.
///
/// Expected behavior:
/// - the default clause gives a count of 4;
/// - two clauses of the grammar stop as two lines of one layer;
/// - the length and the cap each fault, as another shape and as an effect not the grammar's;
/// - the clause that reads nothing faults;
/// - beside the default clause, in either order, the charter's clause gives its count of 1;
/// - with no clause, there is no line, and no count on hops.
#[test]
fn the_line_on_hops_is_one_clause_of_the_grammar_of_its_shape_and_effect() {
    let read = |clauses: &[Clause]| guards::line(clauses, Guard::Hops).map(Option::<&Line>::cloned);
    let day = lined("hops", Bound::Length(Time(86_400)));
    let capped = Clause {
        effect: Effect::Gate(Gate::Cap),
        ..line("hops")
    };
    let nothing = Clause {
        reads: Reads::Nothing,
        ..line("hops")
    };
    let charter = layered(lined("hops", Bound::Count(1)), Layer::Charter);

    assert_eq!(
        read(&[line("hops")]),
        Ok(Some(Line {
            bound: Bound::Count(4)
        }))
    );
    assert_eq!(guards::hops(&[line("hops")]), Ok(Some(4)));
    assert_eq!(
        read(&[line("hops"), line("hops")]),
        Err(Stop::NotBuilt(NotBuilt(
            "two lines of one layer for one guard"
        )))
    );
    assert_eq!(
        read(&[day]),
        Err(Stop::Fault(Fault(
            "a guard's line of another shape than its own"
        )))
    );
    assert_eq!(
        read(&[capped]),
        Err(Stop::Fault(Fault(
            "a guard's clause whose effect is not the grammar's"
        )))
    );
    assert_eq!(
        read(&[nothing]),
        Err(Stop::Fault(Fault("a guard's clause that reads no line")))
    );
    assert_eq!(
        (
            read(&[line("hops"), charter.clone()]),
            read(&[charter, line("hops")])
        ),
        (
            Ok(Some(Line {
                bound: Bound::Count(1)
            })),
            Ok(Some(Line {
                bound: Bound::Count(1)
            }))
        )
    );
    assert_eq!(read(&[line("repeats")]), Ok(None));
    assert_eq!(guards::hops(&[line("repeats")]), Ok(None));
}

/// An owner's clause for hops is read by its layer before what it reads: a clause of the
/// conventions or the commitments stops whatever it holds, an owner's clause that is no line at the
/// grammar's effect stops as another kind of statement, and only a line of another shape faults.
///
/// Scenario: the line on hops read from: the charter's clause at 1 alone; that clause twice; a
/// clause of the charter that reads nothing; one that reads a line of 1 and gates on a cap; one
/// that reads a length of a day; the default clause in the conventions; and a clause of the
/// commitments that reads nothing (§6.2: an owner's statements; §6.7).
///
/// Expected behavior:
/// - the charter's clause alone gives its count of 1, and twice stops as two lines of one layer;
/// - the charter's clause that reads nothing, and the one that gates on a cap, stop as an owner's
///   clause that is no line at the grammar's effect, where the grammar's such clause faults;
/// - the charter's length faults as a line of another shape;
/// - the clause of the conventions, and the one of the commitments that reads nothing, stop as a
///   clause in those layers, before what they read.
#[test]
fn an_owner_s_clause_for_hops_is_read_by_its_layer_before_what_it_reads() {
    let read = |clauses: &[Clause]| guards::line(clauses, Guard::Hops).map(Option::<&Line>::cloned);
    let charter = layered(lined("hops", Bound::Count(1)), Layer::Charter);
    let owners = Err(Stop::NotBuilt(NotBuilt(
        "an owner's clause for a guard of §6.7 that is no line at the grammar's effect",
    )));
    let layers = Err(Stop::NotBuilt(NotBuilt(
        "a clause for a guard of §6.7 in the conventions or the commitments",
    )));

    assert_eq!(
        read(core::slice::from_ref(&charter)),
        Ok(Some(Line {
            bound: Bound::Count(1)
        }))
    );
    assert_eq!(
        read(&[charter.clone(), charter.clone()]),
        Err(Stop::NotBuilt(NotBuilt(
            "two lines of one layer for one guard"
        )))
    );
    assert_eq!(
        read(&[Clause {
            reads: Reads::Nothing,
            ..charter.clone()
        }]),
        owners
    );
    assert_eq!(
        read(&[Clause {
            effect: Effect::Gate(Gate::Cap),
            ..charter.clone()
        }]),
        owners
    );
    assert_eq!(
        read(&[layered(
            lined("hops", Bound::Length(Time(86_400))),
            Layer::Charter
        )]),
        Err(Stop::Fault(Fault(
            "a guard's line of another shape than its own"
        )))
    );
    assert_eq!(read(&[layered(line("hops"), Layer::Conventions)]), layers);
    assert_eq!(
        read(&[Clause {
            reads: Reads::Nothing,
            ..layered(line("hops"), Layer::Commitments)
        }]),
        layers
    );
}

/// A clause named for hops that gates the act on an approval is no line: the line read beside it
/// is the grammar's, as the guards a send meets leave such a clause to the gate.
///
/// Scenario: the line on hops read from the default clause and a clause of the charter named
/// `hops` that reads nothing and gates on an approval; and from that clause alone (§5, §6.2, §6.7).
///
/// Expected behavior:
/// - beside the default clause, the line is a count of 4;
/// - alone, there is no line.
#[test]
fn a_clause_named_for_hops_that_gates_on_an_approval_is_no_line() {
    let read = |clauses: &[Clause]| guards::line(clauses, Guard::Hops).map(Option::<&Line>::cloned);
    let gating = Clause {
        modal: Modal::Must,
        reads: Reads::Nothing,
        effect: Effect::Gate(Gate::Approval(Vec::new())),
        ..layered(line("hops"), Layer::Charter)
    };

    assert_eq!(
        read(&[line("hops"), gating.clone()]),
        Ok(Some(Line {
            bound: Bound::Count(4)
        }))
    );
    assert_eq!(read(&[gating]), Ok(None));
}

/// A share is a reduced fraction of at most one: none of nothing or past the whole, and compared
/// exactly, at the edge of a `u64` as well.
///
/// Scenario: shares made of 1 of 0, 3 of 2, 50 of 100 and 0 of 5; and `passed_by` of a count and a
/// cap at the edge: a share of `u64::MAX - 1` of `u64::MAX`, against a count and a cap of
/// `u64::MAX` (§6.7, `share`).
///
/// Expected behavior:
/// - 1 of 0 and 3 of 2 are no share;
/// - 50 of 100 is 1 of 2, equal to the share made of 1 of 2; 0 of 5 is 0 of 1;
/// - at the edge, a count of `u64::MAX - 1` is not past the share of a cap of `u64::MAX`, and a count
///   of `u64::MAX` is: the products are made exactly, never wrapped.
#[test]
fn a_share_is_a_reduced_fraction_of_at_most_one_compared_exactly() {
    let most = u64::MAX;
    let nearly = Share::new(most - 1, most).expect("a share");

    assert_eq!(Share::new(1, 0), None);
    assert_eq!(Share::new(3, 2), None);
    assert_eq!(Share::new(50, 100), Share::new(1, 2));
    assert_eq!(
        Share::new(50, 100).map(|share| (share.parts(), share.of())),
        Some((1, 2))
    );
    assert_eq!(
        Share::new(0, 5).map(|share| (share.parts(), share.of())),
        Some((0, 1))
    );
    assert!(!nearly.passed_by(most - 1, most));
    assert!(nearly.passed_by(most, most));
}

/// A share is read from a decimal's digits exactly, and a spelling that is no decimal number is no
/// share.
///
/// Scenario: `Share::decimal` of `0.25`, `1`, `1.` and `.5` (§6.7, `share`).
///
/// Expected behavior:
/// - `0.25` is 1 of 4, and `1` is 1 of 1;
/// - `1.`, a point with no digit after it, and `.5`, with none before it, are no share.
#[test]
fn a_share_is_read_from_a_decimal_s_digits_and_a_bare_point_is_none() {
    let read = |text: &str| Share::decimal(text).map(|share| (share.parts(), share.of()));

    assert_eq!((read("0.25"), read("1")), (Some((1, 4)), Some((1, 1))));
    assert_eq!((read("1."), read(".5")), (None, None));
}
