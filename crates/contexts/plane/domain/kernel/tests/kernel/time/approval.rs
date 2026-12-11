// SPDX-License-Identifier: Apache-2.0
//! An approval of a gated act (§5, §8.1): who may give it, in §8.1's order of an approval's checks,
//! and that it records nothing of the act where it expired on its way, refused.

use munus_kernel::admit::Admit;
use munus_kernel::shape::act::{Ended, Ending, Gated, Waits};
use munus_kernel::shape::ask::kind;
use munus_kernel::shape::ledger::{Id, Outcome, Time};
use munus_kernel::shape::parties::Author;

use crate::talk::{converse, name, principal, refused_whole, seat};
use crate::time::waits::{approval, approving, converse_at, waiting};

/// An approval's checks come in §8.1's order, whose before what state: its witness is not its
/// author's principal, then it is a witness the gate names, or the owner where it names none, and
/// only then the act still waits; one that may not see the act is never told its state.
///
/// Scenario: the gated act `gated-1`, ana's send to bo, waits on an approval, in turn naming no
/// witness and naming cy alone; then it has passed. ana, its author, bo, cy and the scope's owner
/// each approve it (§5: only the act's author and its witnesses may see it; §6.1, §6.3; §8.1's
/// table: `not_distinct`, `no_power`, `closed`).
///
/// Expected behavior:
/// - where its gate names none, ana's is refused `not_distinct` and bo's `no_power`, each whole;
/// - where it names cy, the owner's is refused `no_power` and ana's `not_distinct`, each whole,
///   and cy's is admitted;
/// - once it has passed, ana's is still refused `not_distinct` and bo's `no_power`, and only the
///   owner's, its witness, `closed`, each whole.
#[test]
fn an_approval_is_refused_not_distinct_then_no_power_then_closed() {
    let (ana, bo, cy) = (
        seat("agent", "ana"),
        seat("agent", "bo"),
        seat("agent", "cy"),
    );
    let named = || {
        let mut named = waiting();
        named.waits = Waits::Approval(vec![principal("cy")]);
        Gated::Waiting(named)
    };
    let passed = || {
        let held = waiting();
        Gated::Passed(munus_kernel::time::gated::passed(held, Time(0)))
    };
    let decide = |who: &str, at: Option<_>, gated: Gated| {
        converse::<Admit>(&approval(who, at), &approving(gated, 0)).0
    };

    let none = || Gated::Waiting(waiting());
    assert_eq!(
        decide("ana", Some(ana.clone()), none()),
        Ok(refused_whole("not_distinct", None))
    );
    assert_eq!(
        decide("bo", Some(bo), none()),
        Ok(refused_whole("no_power", None))
    );
    assert_eq!(
        decide("owner", None, named()),
        Ok(refused_whole("no_power", None))
    );
    assert_eq!(
        decide("ana", Some(ana.clone()), named()),
        Ok(refused_whole("not_distinct", None))
    );
    assert_eq!(
        decide("cy", Some(cy), named()).map(|verdict| verdict.act.map(|entry| entry.outcome)),
        Ok(Ok(Outcome::Admitted))
    );
    assert_eq!(
        decide("ana", Some(ana), passed()),
        Ok(refused_whole("not_distinct", None))
    );
    assert_eq!(
        decide("bo", Some(seat("agent", "bo")), passed()),
        Ok(refused_whole("no_power", None))
    );
    assert_eq!(
        decide("owner", None, passed()),
        Ok(refused_whole("closed", None))
    );
}

/// An approval of a gated act that has ended tells one that may not see the act only that, and
/// tells its witness the act has closed, whether it ended before the approval or on its way.
///
/// Scenario: the gated act `gated-1`, ana's send to bo, waits on an approval that names no
/// witness, so the scope's owner stands in; it has ended at its expiry, then it expires at 0, the
/// instant of the approval. ana, its author, bo and the owner approve it (§5: only the act's author
/// and its witnesses may see it; §8.1: whose before what state, what falls due on the way first).
///
/// Expected behavior:
/// - of the act that has ended, ana's approval is refused `not_distinct`, bo's `no_power` and the
///   owner's `closed`, each whole;
/// - of the act that expires on the way, bo's is refused `no_power` and the owner's `closed`, each
///   recording nothing: the act's end is the plane's own step (§8.1, "Whose before what").
#[test]
fn an_approval_of_an_act_that_has_ended_tells_whose_before_closed() {
    let expiring = || {
        let mut expiring = waiting();
        expiring.expires = Time(0);
        expiring
    };
    let ended = || {
        let held = expiring();
        Gated::Ended(Ended {
            id: held.id,
            act: held.act,
            author: held.author,
            digest: held.digest,
            waits: held.waits,
            expires: held.expires,
            admitted: held.admitted,
            opens: held.opens,
            ended: Time(0),
            ending: Ending::Expired,
        })
    };
    let decide = |who: &str, at: Option<_>, gated: Gated| {
        converse::<Admit>(&approval(who, at), &approving(gated, 0)).0
    };
    let code = |who: &str, at: Option<_>| {
        decide(who, at, Gated::Waiting(expiring())).map(|verdict| {
            (
                verdict.due.len(),
                verdict.act.map_err(|refusal| refusal.code),
            )
        })
    };

    assert_eq!(
        decide("ana", Some(seat("agent", "ana")), ended()),
        Ok(refused_whole("not_distinct", None))
    );
    assert_eq!(
        decide("bo", Some(seat("agent", "bo")), ended()),
        Ok(refused_whole("no_power", None))
    );
    assert_eq!(
        decide("owner", None, ended()),
        Ok(refused_whole("closed", None))
    );
    assert_eq!(
        code("bo", Some(seat("agent", "bo"))),
        Ok((0, Err(name("no_power"))))
    );
    assert_eq!(code("owner", None), Ok((0, Err(name("closed")))));
}

/// The scope's owner never approves an act the scope's owner authored: its witness is the act's
/// author's principal.
///
/// Scenario: the gated act `gated-1` waits on an approval that names no witness, so the scope's
/// owner stands in, and its author is the scope's owner itself; the owner approves it, then bo, as
/// `agent/bo`, does (§5: never the act's author's principal; §6.3; §8.1's table). So nobody may let
/// it pass, and it ends at its expiry.
///
/// Expected behavior:
/// - the owner's approval is refused `not_distinct`, whole: nothing fell due on its way and
///   nothing is recorded;
/// - bo's is refused `no_power`, whole.
#[test]
fn the_owner_never_approves_an_act_the_owner_authored() {
    let mut owned = waiting();
    owned.author = Author::Owner(principal("owner"));
    let decide = |who: &str, at: Option<_>| {
        converse::<Admit>(
            &approval(who, at),
            &approving(Gated::Waiting(owned.clone()), 0),
        )
        .0
    };

    assert_eq!(
        decide("owner", None),
        Ok(refused_whole("not_distinct", None))
    );
    assert_eq!(
        decide("bo", Some(seat("agent", "bo"))),
        Ok(refused_whole("no_power", None))
    );
}

/// An approval at the instant its act expires finds it expired, and is refused `closed`, recording
/// nothing: the act's end is the plane's own step.
///
/// Scenario: the gated act `gated-1` waits on an approval that names no witness and expires at 0,
/// the time the scope's owner approves it (§5: an expiry is reached at its instant; §6.2; §8.1,
/// step 4: an approval names the gated act it approves; "Whose before what": a refused act commits
/// only what fell due on its author's own facts).
///
/// Expected behavior:
/// - its verdict is the refusal `closed` alone: no entry, no fact, nothing served.
#[test]
fn an_approval_at_the_instant_its_act_expires_finds_it_expired() {
    let mut expiring = waiting();
    expiring.expires = Time(0);

    let (decided, _) = converse::<Admit>(
        &approval("owner", None),
        &approving(Gated::Waiting(expiring.clone()), 0),
    );

    assert_eq!(decided, Ok(refused_whole("closed", None)));
}

/// An approval after its act expired is refused `closed`, and records nothing: the act's end, due
/// at its expiry, is the plane's own step to record.
///
/// Scenario: the gated act `gated-1` waits on an approval that names no witness and expires at 10;
/// the scope's owner approves it at 20 (§5; §8.1, "Whose before what": a refused act commits only
/// what fell due on its author's own facts; §8.2: the plane records each reaction with when it was
/// due).
///
/// Expected behavior:
/// - the approval is refused `closed`, with no entry and no fact.
#[test]
fn an_approval_after_its_act_expired_is_refused_closed_and_records_nothing() {
    let mut expiring = waiting();
    expiring.expires = Time(10);

    let decided = converse_at::<Admit>(
        &approval("owner", None),
        Time(20),
        &approving(Gated::Waiting(expiring), 0),
    );

    assert_eq!(decided, Ok(refused_whole("closed", None)));
}

/// An approval whose author's registration ended on its way is refused `not_holder`, with that end
/// recorded.
///
/// Scenario: cy approves `gated-1` as `agent/cy` at 10, where the role `agent` states a term of 5
/// seconds, so that cy's registration, taken at 0, expired at 5 (§8.1, step 4: the act's own chain
/// is brought up to date; §3.2).
///
/// Expected behavior:
/// - the plane's `end` of cy's registration is recorded on its way, and nothing of `gated-1`;
/// - the approval is refused `not_holder`.
#[test]
fn an_approval_whose_registration_ended_on_its_way_is_refused_not_holder() {
    let mut world = approving(Gated::Waiting(waiting()), 0);
    let termed = munus_kernel::seats::declare::Declaration {
        term: Some(Time(5)),
        ..crate::talk::declaration()
    };
    world.put::<kind::Role>(
        name("agent"),
        Some(
            munus_kernel::seats::declare::role(name("agent"), &termed, principal("owner")).unwrap(),
        ),
    );
    world.put::<kind::Sourced>(Id("cy's hold".to_owned()), Vec::new());

    let decided =
        converse_at::<Admit>(&approval("cy", Some(seat("agent", "cy"))), Time(10), &world).unwrap();

    let named: Vec<_> = decided
        .due
        .iter()
        .flat_map(|entry| entry.effects.iter().map(|effect| effect.fact.0.clone()))
        .collect();
    assert_eq!(named, ["cy's hold"]);
    assert_eq!(
        decided.act.map_err(|refused| refused.code.0),
        Err("not_holder".to_owned())
    );
}

/// An approval made as a seat its author does not attend is refused `not_holder` before anything
/// is brought up to date.
///
/// Scenario: dee approves `gated-1` as `agent/cy`, a seat she does not attend, where the act
/// expires at 0, the time of the approval (§8.1: step 3, the seat an act is made as, comes before
/// step 4).
///
/// Expected behavior:
/// - it is refused `not_holder`, whole: nothing fell due on its way, the act's end not among it.
#[test]
fn an_approval_as_a_seat_its_author_does_not_attend_is_refused_and_records_nothing() {
    let mut expiring = waiting();
    expiring.expires = Time(0);
    let cy = seat("agent", "cy");
    let mut world = approving(Gated::Waiting(expiring), 0);
    world.put::<kind::Chain>((principal("dee"), cy.clone(), None), None);
    world.put::<kind::Entry>(
        (principal("dee"), Some(cy.clone()), Id("a1".to_owned())),
        None,
    );

    let (decided, _) = converse::<Admit>(&approval("dee", Some(cy)), &world);

    assert_eq!(decided, Ok(refused_whole("not_holder", None)));
}

/// An approval of an id that names no gated act is refused as an approval of a gated act its
/// author may not see: the same code, leaving the same, its own chain brought up to date first.
///
/// Scenario: `gated-1` is ana's send to bo, gated on an approval that names no witness and
/// expiring at 0; or no gated act is `gated-1`. bo, no witness, approves `gated-1` as `agent/bo`
/// at 0; then at 10, where the role `agent` states a term of 5 seconds, so that bo's registration,
/// taken at 0, expired at 5 (§5: only the act's author and its witnesses may see it; §8.1, "Whose
/// before what": the caller first, and a refused act commits only what fell due on its author's
/// own facts).
///
/// Expected behavior:
/// - at 0, each is refused `no_power`, whole: the act's expiry is not among what it records;
/// - at 10, each is refused `not_holder`, recording the end of bo's registration alone.
#[test]
fn an_approval_of_an_id_that_names_nothing_leaves_what_an_approval_of_a_hidden_act_leaves() {
    let mut expiring = waiting();
    expiring.expires = Time(0);
    let world = |gated: Option<Gated>, termed: bool| {
        let mut world = approving(Gated::Waiting(expiring.clone()), 0);
        world.put::<kind::Gated>(Id("gated-1".to_owned()), gated);
        if termed {
            let declared = munus_kernel::seats::declare::Declaration {
                term: Some(Time(5)),
                ..crate::talk::declaration()
            };
            world.put::<kind::Role>(
                name("agent"),
                Some(
                    munus_kernel::seats::declare::role(
                        name("agent"),
                        &declared,
                        principal("owner"),
                    )
                    .unwrap(),
                ),
            );
            world.put::<kind::Sourced>(Id("bo's hold".to_owned()), Vec::new());
        }
        world
    };
    let left = |gated: Option<Gated>, termed: bool| {
        let now = if termed { Time(10) } else { Time(0) };
        converse_at::<Admit>(
            &approval("bo", Some(seat("agent", "bo"))),
            now,
            &world(gated, termed),
        )
        .map(|decided| {
            let named: Vec<String> = decided
                .due
                .iter()
                .flat_map(|entry| entry.effects.iter().map(|effect| effect.fact.0.clone()))
                .collect();
            (named, decided.act.map_err(|refused| refused.code.0))
        })
    };

    for termed in [false, true] {
        let hidden = left(Some(Gated::Waiting(expiring.clone())), termed);
        assert_eq!(left(None, termed), hidden);
        let expected = if termed {
            (vec!["bo's hold".to_owned()], Err("not_holder".to_owned()))
        } else {
            (Vec::new(), Err("no_power".to_owned()))
        };
        assert_eq!(hidden, Ok(expected));
    }
}
