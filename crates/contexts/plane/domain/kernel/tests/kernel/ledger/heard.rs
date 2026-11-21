// SPDX-License-Identifier: Apache-2.0
//! What a signal's decider decided, folded as a verdict is (§1.3, §9, clause 7): the signal's last
//! value kept where the plane kept it, and whatever followed on its way, and nothing else.

use munus_kernel::ledger::{State, heard};
use munus_kernel::seats::take::begun;
use munus_kernel::shape::act::Act;
use munus_kernel::shape::ask::Heard;
use munus_kernel::shape::envelope::Declared;
use munus_kernel::shape::ledger::{
    Bookmark, Digest, Effect, Entry, Fact, Generation, Id, Kept, Outcome, Revision, Signal,
    Signalled, Time,
};
use munus_kernel::shape::machine::{Reaction, Refusal, Values};
use munus_kernel::shape::parties::{Author, Plane};
use munus_kernel::shape::seats::{Ended, Ending, Hold, Holder, Lapse};
use munus_kernel::shape::turn::{Item, Served};

use crate::talk::{agent, name, principal, seat};

/// What `agent/bo`'s head was served before any signal: a notice of `hold-0`.
fn served_before() -> Served {
    Served {
        seat: seat("agent", "bo"),
        word: Item::Notice,
        fact: Id("hold-0".to_owned()),
    }
}

/// The heartbeat about `hold-1` kept before any signal of these tests: at time 5, next due at 35.
const fn kept_before() -> Kept {
    Kept {
        at: Time(5),
        due: Some(Time(35)),
    }
}

/// A space that holds bo's registration of `agent/bo`, taken at revision 1 at time 0, a notice
/// already served to `agent/bo`'s head, and an earlier heartbeat about the hold.
fn holding() -> State {
    let hold = begun(
        Id("hold-1".to_owned()),
        Holder::Principal(principal("bo")),
        seat("agent", "bo"),
        &agent(),
        0,
        Bookmark {
            generation: Generation(1),
            revision: Revision(1),
        },
        Time(0),
    );
    let mut state = State::default();
    state
        .facts
        .insert(Id("hold-1".to_owned()), Fact::Hold(hold));
    state
        .heads
        .insert(seat("agent", "bo"), vec![served_before()]);
    state
        .signals
        .insert((Signal::Heartbeat, Id("hold-1".to_owned())), kept_before());
    state
}

/// A heartbeat by bo about `hold-1`, at time 20, with what it names next due at 50.
fn beat() -> Signalled {
    Signalled::Heartbeat {
        hold: Id("hold-1".to_owned()),
        kept: Kept {
            at: Time(20),
            due: Some(Time(50)),
        },
    }
}

/// The plane's end of `hold-1` by its lease, due at 15, recorded at revision 2.
fn ended() -> (Entry, Fact) {
    let entry = Entry {
        generation: Generation(1),
        revision: Revision(2),
        time: Time(20),
        author: Author::Plane(Plane),
        act: Act::Reaction(Reaction::End),
        declared: Declared::default(),
        id: Id("end-1".to_owned()),
        digest: Digest(String::new()),
        outcome: Outcome::Applied { due: Time(15) },
        effects: vec![Effect::from(Id("hold-1".to_owned()))],
    };
    let fact = Fact::Hold(Hold::Ended(Ended {
        id: Id("hold-1".to_owned()),
        holder: Holder::Principal(principal("bo")),
        region: munus_kernel::shape::seats::Region::Seat(seat("agent", "bo")),
        units: 1,
        generation: Generation(1),
        ended: Time(15),
        ending: Ending::Lapse(Lapse::Lease),
    }));
    (entry, fact)
}

/// A signal kept with nothing after it moves its last value alone.
///
/// Scenario: a space holding bo's registration, with a heartbeat about it kept at time 5; a
/// heartbeat about it, kept at time 20 with its next due time 50, after which nothing fell due
/// (§1.3, §9, clause 7).
///
/// Expected behavior:
/// - the signal's last value for the hold is the one kept at 20, in place of the one at 5;
/// - the entries, the facts and the heads are as they were.
#[test]
fn a_signal_kept_with_nothing_after_it_moves_its_last_value_alone() {
    let before = holding();
    let outcome = Heard {
        kept: Ok(Some(beat())),
        due: Vec::new(),
        facts: Vec::new(),
        heads: Vec::new(),
    };

    let after = heard(before.clone(), &outcome);

    assert_eq!(
        after
            .signals
            .get(&(Signal::Heartbeat, Id("hold-1".to_owned()))),
        Some(&beat().kept())
    );
    assert_eq!(
        (&after.entries, &after.facts, &after.heads),
        (&before.entries, &before.facts, &before.heads)
    );
}

/// A signal kept after an end that followed folds the end as a verdict carries it.
///
/// Scenario: the same space, whose head of `agent/bo` was served a notice of `hold-0`; a
/// heartbeat kept at time 20, on whose way the plane's end of the hold by its lease fell due, as
/// one entry with the hold ended, and a notice served to bo's head (§1.3, §4.6, §8.1, step 4).
///
/// Expected behavior:
/// - the end's entry is appended, and the hold is put at its ended value;
/// - the notice is served to bo's head after the one served before;
/// - the signal's last value is the one kept at 20.
#[test]
fn a_signal_kept_after_an_end_folds_the_end_as_a_verdict_carries_it() {
    let (entry, fact) = ended();
    let served = Served {
        seat: seat("agent", "bo"),
        word: Item::Notice,
        fact: Id("hold-1".to_owned()),
    };
    let outcome = Heard {
        kept: Ok(Some(beat())),
        due: vec![entry.clone()],
        facts: vec![fact.clone()],
        heads: vec![served.clone()],
    };

    let after = heard(holding(), &outcome);

    assert_eq!(after.entries, [entry]);
    assert_eq!(after.facts.get(&Id("hold-1".to_owned())), Some(&fact));
    assert_eq!(
        after.heads.get(&seat("agent", "bo")),
        Some(&vec![served_before(), served])
    );
    assert_eq!(
        after
            .signals
            .get(&(Signal::Heartbeat, Id("hold-1".to_owned()))),
        Some(&beat().kept())
    );
}

/// A signal heard and kept nothing of, and a refused one, each with nothing on its way, move
/// nothing.
///
/// Scenario: the same space; a heartbeat the plane keeps nothing of, as one whose role keeps no
/// lease alive by a heartbeat; and a heartbeat refused; neither with an entry, a fact or a head
/// after it (§1.3, §9, clause 7).
///
/// Expected behavior:
/// - after either, the state is the one before it, its head and its earlier heartbeat included.
#[test]
fn a_signal_kept_nothing_of_or_refused_with_nothing_on_its_way_moves_nothing() {
    let before = holding();
    let dropped = Heard {
        kept: Ok(None),
        due: Vec::new(),
        facts: Vec::new(),
        heads: Vec::new(),
    };
    assert_eq!(heard(before.clone(), &dropped), before);
    let outcome = Heard {
        kept: Err(Refusal {
            code: name("not_holder"),
            rule: None,
            values: Values::None,
        }),
        due: Vec::new(),
        facts: Vec::new(),
        heads: Vec::new(),
    };

    assert_eq!(heard(before.clone(), &outcome), before);
}
