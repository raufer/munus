// SPDX-License-Identifier: Apache-2.0
//! The bytes the machine keeps of an entry and of a fact: each kept kind, in each of its cases,
//! read back whole; the kinds it does not keep refused by name; and a form of another number, or
//! none, refused.

use kernel::shape::act::Waits;
use kernel::shape::ledger::{Digest, Entry, Fact, Id, Time};
use kernel::shape::saying::{Line, Of, Open, Rest, Set, SetDefault, Tally};
use kernel::shape::task::Stamp;
use munus_machine::spell::{self, FORM, NotKept, Unread};

mod values;

use values::{ana, entries, holds, id, keys, message, principal, role, seat, tasks};

/// Each kept kind, in each of its cases, reads back whole from the bytes kept of it, under its id.
///
/// Scenario: a role, a hold live and ended by each ending, a message, a task in each position and
/// closed by each ending, each with every field other than its default and every list of two;
/// and an entry by a principal with a chain of holds and a capacity, one by the owner and one of
/// the plane, each naming two facts (§1.1, §1.2).
///
/// Expected behavior:
/// - each fact is kept under its id, a role under `role review`, with the keys it was given, and
///   reads back equal, whole;
/// - each entry reads back equal, whole, its facts in their order.
#[test]
fn each_kept_kind_in_each_of_its_cases_reads_back_whole_under_its_id() {
    let mut facts = vec![(id("role review"), Fact::Role(role()))];
    facts.extend(holds().into_iter().map(|hold| (id("h2"), Fact::Hold(hold))));
    facts.push((id("m1"), Fact::Message(message())));
    facts.extend(tasks().into_iter().map(|task| (id("t1"), Fact::Task(task))));

    let kept: Vec<Result<(Id, Fact), String>> = facts
        .iter()
        .map(|(_, fact)| {
            let kept = spell::fact(fact, keys()).map_err(|NotKept(kind)| kind.to_owned())?;
            let read = spell::read_fact(&kept.written).map_err(|Unread(what)| what)?;
            assert_eq!(kept.keys, keys());
            Ok((kept.id, read))
        })
        .collect();
    let read: Vec<Result<Entry, Unread>> = entries()
        .iter()
        .map(|entry| spell::read_entry(&spell::entry(entry)))
        .collect();

    assert_eq!(kept, facts.into_iter().map(Ok).collect::<Vec<_>>());
    assert_eq!(read, entries().into_iter().map(Ok).collect::<Vec<_>>());
}

/// A gated act, an offer and a set are not kept, and each is named by its kind.
///
/// Scenario: a fact of each kind the machine does not keep yet (§3.3, §4.7, §5).
///
/// Expected behavior:
/// - each is refused, naming a gated act, an offer and a set.
#[test]
fn a_gated_act_an_offer_and_a_set_are_not_kept_and_each_is_named() {
    let gated = kernel::shape::act::Gated::Waiting(kernel::shape::act::Waiting {
        id: id("g1"),
        act: id("a1"),
        author: ana(),
        digest: Digest("a1's".to_owned()),
        waits: Waits::Apply,
        expires: Time(1),
        admitted: Time(0),
        opens: kernel::shape::act::Opens::Send(kernel::shape::act::Send {
            to: seat("agent", "bo"),
            content: Digest("x".to_owned()),
            deadline: Time(2),
            parent: None,
            stamp: Stamp::default(),
            turn: None,
            budgets: Vec::new(),
        }),
    });
    let offer = kernel::shape::seats::Offer {
        to: kernel::shape::seats::Offeree::Principal(principal("bo")),
        of: kernel::shape::seats::Offering::Seat(seat("agent", "bo")),
    };

    let set = Set::Open(Open {
        id: id("s1"),
        root: id("m1"),
        sender: seat("agent", "ana"),
        principal: principal("ana"),
        line: Line::One,
        rest: Rest::Cancel,
        default: SetDefault::Stop,
        deadline: Time(3),
        of: Of::Copies(vec![id("t1")]),
        tally: Tally::default(),
    });

    let refused: Vec<Result<store::Fact, NotKept>> =
        [Fact::Gated(gated), Fact::Offer(offer), Fact::Set(set)]
            .iter()
            .map(|fact| spell::fact(fact, keys()))
            .collect();

    assert_eq!(
        refused,
        vec![
            Err(NotKept("a gated act")),
            Err(NotKept("an offer")),
            Err(NotKept("a set"))
        ]
    );
}

/// Bytes of another form, of none, or holding more than one value are refused, and none is read.
///
/// Scenario: the bytes kept of a role, with the form's number changed to the next, taken away,
/// and with a second value beside the role; and bytes that are no JSON.
///
/// Expected behavior:
/// - each is refused, saying what it holds.
#[test]
fn bytes_of_another_form_of_none_or_of_two_values_are_refused() {
    let bytes =
        spell::fact(&Fact::Role(role()), keys()).map_or_else(|_| Vec::new(), |kept| kept.written);
    let kept: serde_json::Value = serde_json::from_slice(&bytes).unwrap_or_default();
    let with = |change: &dyn Fn(&mut serde_json::Map<String, serde_json::Value>)| {
        let mut object = kept.as_object().cloned().unwrap_or_default();
        change(&mut object);
        serde_json::Value::Object(object).to_string().into_bytes()
    };
    let next = with(&|object| {
        object.insert("form".to_owned(), (FORM + 1).into());
    });
    let none = with(&|object| {
        object.remove("form");
    });
    let two = with(&|object| {
        object.insert("hold".to_owned(), serde_json::Value::Null);
    });

    assert_eq!(
        spell::read_fact(&next),
        Err(Unread(format!(
            "the form {}, where {FORM} is read",
            FORM + 1
        )))
    );
    assert_eq!(
        spell::read_fact(&none),
        Err(Unread("bytes that name no form".to_owned()))
    );
    assert_eq!(
        spell::read_fact(&two),
        Err(Unread("a form that holds other than one value".to_owned()))
    );
    assert!(spell::read_fact(b"{").is_err());
    assert_eq!(spell::read_fact(&bytes), Ok(Fact::Role(role())));
}
