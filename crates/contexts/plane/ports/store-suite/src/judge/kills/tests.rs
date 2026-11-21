// SPDX-License-Identifier: Apache-2.0
//! The judgments of the harness that ends a process, over what children said built by hand: a
//! child that resumed and was ended inside a step, the two cases that must fail, and words out
//! of order.

use super::{enough, in_order, inside, kept, last_said, not_stopped};
use crate::said::{Acknowledges, Word};

/// Returns what an honest child says that opened at step `from`, had steps up to `to`
/// acknowledged, and began the step after them.
fn resumed(from: u64, to: u64) -> Vec<Word> {
    let mut said = vec![Word::Opened(from)];
    for k in from + 1..=to {
        said.extend([Word::Begun(k), Word::Acknowledged(k)]);
    }
    said.push(Word::Begun(to + 1));
    said
}

/// What an honest child said is held against a store that kept its acknowledged steps.
///
/// Scenario: a child that opened at step 4, after a kill that left step 4 landed and step 3
/// acknowledged, had steps 5 to 9 acknowledged and was ended inside step 10; the store holds
/// step 9, and in another case step 10, which landed without its acknowledgment.
///
/// Expected behavior:
/// - the words are in order, the child did not stop, and the kill fell inside a step;
/// - both stores are held, and step 9 is the last acknowledged.
#[test]
fn what_an_honest_child_said_is_held_against_a_store_that_kept_its_steps() {
    let said = resumed(4, 9);

    let checks = (in_order(&said), not_stopped(&said));
    let held = [kept(&said, (3, 4), 9), kept(&said, (3, 4), 10)];

    assert_eq!(checks, (Ok(()), Ok(())));
    assert!(inside(&said, Acknowledges::AfterTheCommit));
    assert_eq!(held, [Ok(9), Ok(9)]);
}

/// A step acknowledged and not kept is found, as the case that acknowledges first must be.
///
/// Scenario: a child that acknowledges before it commits, opened at step 4 and ended after it
/// said step 5 was acknowledged, with the store still at step 4; and an honest child whose store
/// lost a step acknowledged at a kill before.
///
/// Expected behavior:
/// - the first kill fell inside a step, where the child acknowledges first;
/// - both are found, and what is found names the step held and the step acknowledged.
#[test]
fn a_step_acknowledged_and_not_kept_is_found() {
    let lying = vec![Word::Opened(4), Word::Begun(5), Word::Acknowledged(5)];

    let early = kept(&lying, (4, 4), 4);
    let lost = kept(&resumed(6, 6), (6, 6), 5);

    assert!(inside(&lying, Acknowledges::BeforeTheCommit));
    assert_eq!(
        early,
        Err("the store holds step 4, where step 5 was acknowledged".to_owned())
    );
    assert_eq!(
        lost,
        Err("the store holds step 5, where step 6 was acknowledged".to_owned())
    );
}

/// A store that holds more than was begun, or less than had landed, or that the child opened at
/// another step, is found.
///
/// Scenario: an honest child that opened at step 4 and began step 5; the store holds step 6; it
/// holds step 3 though step 4 had landed; and a child that says it opened at step 2 where step 4
/// had landed.
///
/// Expected behavior:
/// - each is found, in words that name the steps.
#[test]
fn a_store_past_what_was_begun_or_behind_what_landed_is_found() {
    let said = resumed(4, 4);

    let found = [
        kept(&said, (0, 4), 6),
        kept(&said, (0, 4), 3),
        kept(&resumed(2, 2), (0, 4), 4),
    ];

    assert_eq!(
        found,
        [
            Err("the store holds step 6, where no step past 5 was begun".to_owned()),
            Err("the store holds step 3, where step 4 had landed before this kill".to_owned()),
            Err("the child opened the store at step 2, where it held step 4".to_owned()),
        ]
    );
}

/// A child's words are judged in their order, and a stop is found with its reason.
///
/// Scenario: words that begin with a step and not the opening; that skip a step; that
/// acknowledge a step not begun; nothing at all, from a child ended as it started; and an
/// opening followed by a stop.
///
/// Expected behavior:
/// - the first three are found out of order, and nothing at all is held;
/// - the stop is in order, and is found with its reason.
#[test]
fn a_child_s_words_are_judged_in_order_and_a_stop_is_found() {
    let stop = vec![
        Word::Opened(0),
        Word::Stopped("`read` answered `unreadable`".to_owned()),
    ];

    let order = [
        in_order(&[Word::Begun(1)]),
        in_order(&[Word::Opened(0), Word::Begun(2)]),
        in_order(&[Word::Opened(0), Word::Acknowledged(1)]),
        in_order(&[]),
    ];

    assert!(order[..3].iter().all(Result::is_err), "{order:?}");
    assert_eq!(order[3], Ok(()));
    assert_eq!(in_order(&stop), Ok(()));
    assert_eq!(
        not_stopped(&stop),
        Err("the child stopped before it was ended: `read` answered `unreadable`".to_owned())
    );
}

/// Kills between commits are not inside a step, and too few inside one are found.
///
/// Scenario: an honest child ended after a step was acknowledged, and one ended before it said
/// anything; then two kills inside a step of ten, where five were due, and five of ten.
///
/// Expected behavior:
/// - neither child was ended inside a step;
/// - two of ten is found, in words that say the count and the floor, and five of ten is held;
/// - the last words a message shows are the last four.
#[test]
fn kills_between_commits_are_not_inside_a_step_and_too_few_are_found() {
    let between = vec![Word::Opened(0), Word::Begun(1), Word::Acknowledged(1)];

    let too_few = enough(2, 10, 5);

    assert!(!inside(&between, Acknowledges::AfterTheCommit));
    assert!(!inside(&[], Acknowledges::AfterTheCommit));
    assert_eq!(
        too_few,
        Err(
            "2 of 10 kills fell inside a step, where at least 5 were due: the child was ended \
             between its commits, so the harness held nothing of a commit"
                .to_owned()
        )
    );
    assert_eq!(enough(5, 10, 5), Ok(()));
    assert_eq!(
        last_said(&resumed(0, 3)),
        "[`acknowledged 2`, `begun 3`, `acknowledged 3`, `begun 4`]"
    );
}

/// A child's word that it holds is in order only right after its fault, in the step it began,
/// and as its last word.
///
/// Scenario: children that opened at step 0, each saying that it holds: one inside step 4, which
/// it began and had acknowledged first; one inside step 4, which it began; one inside step 3,
/// where it began step 4; one that holds before it began any step; one that says a word after it
/// holds inside the step it began; and one that says a word after it holds inside the step it
/// began and had acknowledged first.
///
/// Expected behavior:
/// - the first two are in order, and neither stopped;
/// - the third and the fourth are out of order;
/// - the fifth and the sixth each say it spoke after it held inside step 4.
#[test]
fn a_child_s_word_that_it_holds_is_in_order_only_right_after_its_fault_and_last() {
    let mut early = resumed(0, 3);
    early.extend([Word::Acknowledged(4), Word::Held(4)]);
    let mut journal = resumed(0, 3);
    journal.push(Word::Held(4));
    let mut behind = resumed(0, 3);
    behind.push(Word::Held(3));
    let mut after = resumed(0, 3);
    after.extend([Word::Held(4), Word::Begun(5)]);
    let mut after_early = early.clone();
    after_early.push(Word::Begun(5));

    let judged = [
        in_order(&early),
        in_order(&journal),
        in_order(&behind),
        in_order(&[Word::Opened(0), Word::Held(0)]),
        in_order(&after),
        in_order(&after_early),
    ];

    assert_eq!(
        (not_stopped(&early), not_stopped(&journal)),
        (Ok(()), Ok(()))
    );
    assert_eq!(
        judged,
        [
            Ok(()),
            Ok(()),
            Err("the child said `held 3` after step 4 began, out of order".to_owned()),
            Err("the child said `held 0` after step 0 was acknowledged, out of order".to_owned()),
            Err(
                "the child said `begun 5` after it said it held inside step 4, out of order"
                    .to_owned()
            ),
            Err(
                "the child said `begun 5` after it said it held inside step 4, out of order"
                    .to_owned()
            ),
        ]
    );
}

/// A kill falls inside a step at a hold only right after the child began the step it holds
/// inside.
///
/// Scenario: children that opened at step 0 and had steps 1 to 3 acknowledged, each ended right
/// after it said that it holds: one that began step 4 and holds inside it; one that holds inside
/// step 3, with no step begun after its acknowledgment; and one that began step 4 and holds inside
/// step 3. Each is judged as a child that acknowledges after the commit, and the first also as one
/// that acknowledges first. What varies is the child.
///
/// Expected behavior:
/// - the first fell inside a step, judged either way;
/// - the second and the third did not.
#[test]
fn a_kill_at_a_hold_is_inside_a_step_only_right_after_the_step_it_holds_inside_began() {
    let mut held = resumed(0, 3);
    held.push(Word::Held(4));
    let mut unbegun = resumed(0, 3);
    unbegun.pop();
    unbegun.push(Word::Held(3));
    let mut another = resumed(0, 3);
    another.push(Word::Held(3));

    let judged = [&held, &unbegun, &another].map(|said| inside(said, Acknowledges::AfterTheCommit));

    assert_eq!(judged, [true, false, false]);
    assert!(inside(&held, Acknowledges::BeforeTheCommit));
}
