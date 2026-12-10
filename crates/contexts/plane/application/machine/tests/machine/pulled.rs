// SPDX-License-Identifier: Apache-2.0
//! Each way a pull through the machine can go besides keeping its turn at once: its keep failed
//! or its answer lost and the pull made again, the turn moved under it by another pull, refused;
//! what followed on a signal's way, which lands after what the signal keeps; and a cursor behind
//! the one kept, which the machine does not move back. Each journey's test names the invariants it
//! holds, in the kit's words.

use kernel::acts::Stated;
use kernel::admit::pull::Fetch;
use kernel::project::{Seen, Thing};
use kernel::saying::parent::Said;
use kernel::saying::turn::Pull;
use kernel::shape::act::Act;
use kernel::shape::ask::{Decider, Heard, Round, Stop, kind};
use kernel::shape::envelope::Declared;
use kernel::shape::ledger::{Digest, Entry, Generation, Id, Name, Outcome, Revision, Signal, Time};
use kernel::shape::machine::Reaction;
use kernel::shape::parties::{Author, Credential, Plane};
use kernel::shape::turn::{Fetched, Head, Turn};
use munus_machine::{Failed, spell};
use store::{Beside, Error};
use store_suite::Point as Lost;

use crate::moving::Point;
use crate::showing::{id, landed, pulled, read_task, read_turn, sent};
use crate::space::{agent, answer, answered, principal, send, space, take};

/// What a turn fetched, as each task and the revision its pull saw.
fn fetched(turn: &Turn) -> Vec<(String, u64)> {
    kernel::saying::turn::fetched(turn)
        .iter()
        .map(|Fetched { task, revision }| (task.0.clone(), revision.0))
        .collect()
}

/// A pull whose keep failed, or whose answer was lost, is made again, finds the same turn, and
/// shows the task once.
///
/// Holds `shown-before-done` and `nothing-lost`.
///
/// Scenario: `ana` sends to `agent/bo`, and `bo` takes the task; `bo` pulls it into `work` with
/// the store's answer to the keep lost after the keep, and pulls again; then pulls once more with
/// the keep failing before the store sees it, and again; then answers the task.
///
/// Expected behavior:
/// - each faulted pull is answered unsure, with the store's `Unavailable`;
/// - each pull made again keeps the turn: `work`, open, which fetched the task once, at the
///   revision the first pull saw;
/// - none takes a revision: the ledger reads as it did after the take;
/// - the turns that fetched the task are that one alone: one showing;
/// - the answer lands, and `ana` reads the task closed.
#[test]
fn a_pull_whose_keep_failed_or_whose_answer_was_lost_is_made_again_and_shows_the_task_once() {
    let (mut world, registration) = sent("a pull made again");
    landed(world.act("bo", Some(agent("bo")), take("task-1")));
    let before = world.ledger();
    let pull = || world.pull("bo", agent("bo"), "work", &["task-1"]);

    world.machine.store().inner().arm(Lost::BeforeTheAnswer);
    let lost = pull();
    let again = pulled(pull());
    world.machine.store().inner().arm(Lost::BeforeTheCommit);
    let failed = pull();
    let once_more = pulled(pull());
    let after = world.ledger();
    let shown = world.shown("task-1");
    let (turn_read, open) = read_turn(&world, &registration);
    landed(world.act("bo", Some(agent("bo")), answer("task-1")));
    let (_, position, _) = read_task(&world, "ana");

    let unsure = Err(Failed::Unsure(Error::Unavailable));
    assert_eq!((lost, failed), (unsure.clone(), unsure));
    assert_eq!(fetched(&again), [("task-1".to_owned(), 5)]);
    assert_eq!((&once_more, &turn_read, open), (&again, &again, true));
    assert_eq!(after, before);
    assert_eq!(shown, [again]);
    assert_eq!(position, kernel::saying::task::Position::Closed);
}

/// A pull decided on a turn that another pull moved before its keep is decided again, and the
/// turn keeps what both fetched.
///
/// Holds `shown-before-done`.
///
/// Scenario: `ana` sends two tasks to `agent/bo`, and `bo` takes both; as `bo` pulls the first
/// into `work`, another machine on the same store pulls the second into `work` between the first
/// pull's conversation and its keep.
///
/// Expected behavior:
/// - the first pull keeps the turn, decided again over the one the other pull kept: `work` fetched
///   the second task and then the first, each once, at the revision both pulls saw;
/// - the turns that fetched each task are that one.
#[test]
fn a_pull_on_a_turn_another_pull_moved_is_decided_again_and_the_turn_keeps_both_tasks() {
    let (mut world, registration) = sent("a pull moved");
    landed(world.act("ana", Some(agent("ana")), send(agent("bo"), "and this?")));
    landed(world.act("bo", Some(agent("bo")), take("task-1")));
    landed(world.act("bo", Some(agent("bo")), take("task-2")));
    let another = world.another();
    world.machine.store().arm(Point::Pull, move || {
        let second = Pull {
            credential: Credential("bo".to_owned()),
            seat: agent("bo"),
            at: agent("bo"),
            turn: Name("work".to_owned()),
            fetch: vec![id("task-2")],
        };
        let kept = answered(another.signal::<Fetch>(&principal("bo"), &second));
        assert!(kept.is_ok(), "{kept:?}");
    });

    let kept = pulled(world.pull("bo", agent("bo"), "work", &["task-1"]));
    let (turn_read, _) = read_turn(&world, &registration);

    let both = [("task-2".to_owned(), 7), ("task-1".to_owned(), 7)];
    assert_eq!((fetched(&kept), &turn_read), (both.to_vec(), &kept));
    assert_eq!(world.shown("task-1"), std::slice::from_ref(&kept));
    assert_eq!(world.shown("task-2"), [kept]);
}

/// A refused pull keeps no turn and takes no revision.
///
/// Holds `shown-before-done`.
///
/// Scenario: `ana` sends to `agent/bo`; `bo` pulls the task into `work` before he takes it, which
/// a pull may not do: a signal lands no take (§4.4, §4.6).
///
/// Expected behavior:
/// - the pull is refused `not_held`, and keeps nothing;
/// - the ledger reads as it did before it;
/// - `bo` reads no turn `work`, and the turns that fetched the task are none.
#[test]
fn a_refused_pull_keeps_no_turn_and_takes_no_revision() {
    let (world, registration) = sent("a pull refused");
    let before = world.ledger();

    let refused = world.pull("bo", agent("bo"), "work", &["task-1"]);
    let thing = Thing::Turn(registration, Generation(1), Name("work".to_owned()));

    let code = refused.map(|heard| heard.kept.map_err(|refusal| refusal.code.0));
    assert_eq!(code, Ok(Err("not_held".to_owned())));
    assert_eq!(world.ledger(), before);
    assert_eq!(world.read("bo", agent("bo"), thing), Ok(Seen::Nothing));
    assert_eq!(world.shown("task-1"), Vec::new());
}

/// A decider of a pull that also records one entry of the plane's as falling due on its way: what
/// no decider of the kernel does yet, so that the order of a signal's keep and its step is seen.
struct Followed;

impl Decider for Followed {
    type Happened = Pull;
    type Output = Heard;

    fn reads(pull: &Pull, now: Time, round: &mut Round<'_>) {
        Fetch::reads(pull, now, round);
        round.read::<kind::Revision>(());
    }

    fn checks(pull: &Pull, now: Time, round: &mut Round<'_>) -> Result<Heard, Stop> {
        let mut heard = Fetch::checks(pull, now, round)?;
        let at = round.need::<kind::Revision>(())?;
        heard.due.push(Entry {
            generation: at.generation,
            revision: Revision(at.revision.0 + 1),
            time: now,
            author: Author::Plane(Plane),
            act: Act::Reaction(Reaction::End),
            declared: Declared::default(),
            id: id(&format!("followed at {}", at.revision.0)),
            digest: Digest("followed".to_owned()),
            outcome: Outcome::Applied { due: now },
            effects: Vec::new(),
        });
        Ok(heard)
    }
}

/// What followed on a signal's way lands after what the signal keeps, as one step.
///
/// Holds `nothing-lost`.
///
/// Scenario: `ana` sends to `agent/bo`, and `bo` takes the task; `bo` pulls it into `work`
/// through a decider that records one entry of the plane's as falling due on its way, with the
/// store's answer lost after its first call; then pulls so again.
///
/// Expected behavior:
/// - the first is answered unsure, and the turn is kept while the ledger reads as it did before:
///   the keep came first, and the step was never made;
/// - the second keeps the same turn and lands the entry that followed, the ledger's last.
#[test]
fn what_followed_on_a_signal_s_way_lands_after_what_the_signal_keeps() {
    let (mut world, _) = sent("followed");
    landed(world.act("bo", Some(agent("bo")), take("task-1")));
    let before = world.ledger();
    let pull = Pull {
        credential: Credential("bo".to_owned()),
        seat: agent("bo"),
        at: agent("bo"),
        turn: Name("work".to_owned()),
        fetch: vec![id("task-1")],
    };
    let hear = || answered(world.machine.signal::<Followed>(&principal("bo"), &pull));

    world.machine.store().inner().arm(Lost::BeforeTheAnswer);
    let lost = hear();
    let kept = world.shown("task-1");
    let between = world.ledger();
    let again = hear();
    let landed_last = world.ledger().last().map(|entry| entry.id.0.clone());

    assert_eq!(lost, Err(Failed::Unsure(Error::Unavailable)));
    assert_eq!((kept.len(), between), (1, before));
    assert!(again.is_ok(), "{again:?}");
    assert_eq!(world.shown("task-1"), kept);
    assert_eq!(landed_last, Some("followed at 5".to_owned()));
}

/// A cursor behind the one kept stops as not built, and moves nothing back: the furthest a
/// registration reported is the kernel's to compute.
///
/// Holds `shown-before-done`.
///
/// Scenario: `ana` sends two tasks to `agent/bo`, and `bo` takes both; `bo` reports a cursor shown
/// through the second, and then one through the first, which is behind it on the head (§4.6).
///
/// Expected behavior:
/// - the first is kept, and the second stops as not built, saying why;
/// - the position kept is still the first's: through the second task, the head's second item.
#[test]
fn a_cursor_behind_the_one_kept_stops_as_not_built() {
    let (mut world, registration) = sent("cursor behind");
    landed(world.act("ana", Some(agent("ana")), send(agent("bo"), "and this?")));
    landed(world.act("bo", Some(agent("bo")), take("task-1")));
    landed(world.act("bo", Some(agent("bo")), take("task-2")));

    let ahead = world.show("bo", "task-2");
    let behind = world.show("bo", "task-1");
    let about = spell::cursor(&registration, &agent("bo"));
    let kept = answered(
        world
            .machine
            .store()
            .signal(&space(), Signal::Cursor, &about),
    );
    let position = kept.map(|kept| kept.map(|kept| spell::read_position(&kept.value)));

    assert!(ahead.is_ok(), "{ahead:?}");
    assert_eq!(
        behind,
        Err(Failed::NotBuilt(
            "the machine keeps no cursor behind the one kept: the furthest is the kernel's fold's \
             to compute"
                .to_owned()
        ))
    );
    assert_eq!(position, Ok(Some(Ok(Head(2)))));
}

/// A send as a seat whose registration has two turns open there stops as not built, and writes
/// nothing: the kernel asks for the one turn open, and which of two is its parent is no rule of
/// the machine's.
///
/// Holds `nothing-lost`.
///
/// Scenario: `ana` sends two tasks to `agent/bo`, and `bo` takes both; `bo` pulls the first into
/// the turn `one` and the second into the turn `two`, attending neither; then sends to
/// `agent/ana` saying nothing of his turn (§10).
///
/// Expected behavior:
/// - the send stops as not built, saying why, and the ledger reads as before it.
#[test]
fn a_send_as_a_seat_with_two_turns_open_stops_as_not_built() {
    let (mut world, _) = sent("two turns open");
    landed(world.act("ana", Some(agent("ana")), send(agent("bo"), "and this?")));
    landed(world.act("bo", Some(agent("bo")), take("task-1")));
    landed(world.act("bo", Some(agent("bo")), take("task-2")));
    pulled(world.pull("bo", agent("bo"), "one", &["task-1"]));
    pulled(world.pull("bo", agent("bo"), "two", &["task-2"]));
    let before = world.ledger();

    let stopped = world.act("bo", Some(agent("bo")), send(agent("ana"), "done?"));

    assert_eq!(
        stopped.err(),
        Some(Failed::NotBuilt(
            "the machine names no one turn of a registration with several open at a seat"
                .to_owned()
        ))
    );
    assert_eq!(world.ledger(), before);
}

/// A send as a seat whose registration has a turn open there names it or is refused, takes the
/// task the turn fetched as its parent, and once the turn's hour has passed says nothing of it and
/// has no parent.
///
/// Holds `loops-are-cut-off`, by the parent a send takes from its turn, which the guard on hops
/// counts.
///
/// Scenario: `ana` sends to `agent/bo`, and `bo` takes the task and pulls it into the turn `work`;
/// `bo` sends to `agent/ana` saying nothing of his turn, then naming `work`; the clock passes the
/// turn's hour, with no `attend`, and `bo` sends again saying nothing (§10).
///
/// Expected behavior:
/// - the send that says nothing while `work` is open is refused `turn_unnamed`;
/// - the send that names `work` lands, its task's parent the task `work` fetched;
/// - past the hour the turn is open no longer, and the send that says nothing lands with no
///   parent.
#[test]
fn a_send_takes_its_parent_from_the_turn_open_at_its_seat_and_none_past_its_hour() {
    let (mut world, _) = sent("a send under a turn");
    landed(world.act("bo", Some(agent("bo")), take("task-1")));
    pulled(world.pull("bo", agent("bo"), "work", &["task-1"]));
    let under = |turn: Option<&str>, content: &str| {
        let mut said = send(agent("ana"), content);
        if let Stated::Send(stated) = &mut said {
            stated.turn = turn.map(|name| Said::Turn(Name(name.to_owned())));
        }
        said
    };

    let unnamed = world.act("bo", Some(agent("bo")), under(None, "done?"));
    let named = landed(world.act("bo", Some(agent("bo")), under(Some("work"), "done?")));
    world.at(3_600);
    let later = landed(world.act("bo", Some(agent("bo")), under(None, "later?")));

    let code = match unnamed {
        Ok(munus_machine::Admission::Refused { verdict, .. }) => {
            verdict.act.err().map(|refused| refused.code.0)
        }
        other => panic!("the send was not refused: {other:?}"),
    };
    assert_eq!(code, Some("turn_unnamed".to_owned()));
    assert_eq!((parent(&named), parent(&later)), (Some(id("task-1")), None));
}

/// The parent of the task a send's verdict opened, as its envelope's source names it (§10).
fn parent(verdict: &kernel::shape::ask::Verdict) -> Option<Id> {
    use kernel::shape::ledger::Fact;
    use kernel::shape::task::Task;
    verdict.facts.iter().find_map(|fact| match fact {
        Fact::Task(Task::Waiting(task)) => Some(task.envelope.source.parent.clone()),
        Fact::Task(Task::Gated(_) | Task::Taken(_) | Task::Working(_) | Task::Closed(_))
        | Fact::Role(_)
        | Fact::Hold(_)
        | Fact::Message(_)
        | Fact::Gated(_)
        | Fact::Offer(_)
        | Fact::Set(_)
        | Fact::Clause(_) => None,
    })?
}
