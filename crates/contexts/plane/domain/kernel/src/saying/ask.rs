// SPDX-License-Identifier: Apache-2.0
//! An ask (§4.7): what it states, the set it opens, what its asker adds to it and how an answer
//! counts in it. An ask opens no task and no copy: it adds an expected set of seats, frozen at
//! admission, to which its asker may add until the close, and may add an escalation, an ordered
//! list of seats; it is served at the seat it is `to`. Its line is held to its expected set alone,
//! so an ask of one member may state one. An answer is made under the member's seat in the expected
//! set, and not under a custody; it counts once for each principal, and a later answer by the same
//! principal replaces its earlier one until the close, under whichever member it was made. After
//! the close an answer is late and counts for nothing. An ask is never refused: it runs to its
//! deadline.

use alloc::vec::Vec;

use crate::saying::parent::Said;
use crate::saying::send::DEADLINE;
use crate::shape::ledger::{Amount, Digest, Id, Meter, Name, Time};
use crate::shape::parties::Principal;
use crate::shape::saying::{Asked, ClosingRule, Counted, Of, Open, Rest, Set, SetDefault, Tally};
use crate::shape::seats::Seat;

/// An `ask` (§4.7, §7): the seat it is `to`, the digest of its content, its expected set and its
/// escalation as its author names them, its line over the expected set, the deadline its author
/// stated, its default, what it said of its turn (§10), and the budget it states, which nothing of
/// it can carry (§1.5).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Ask {
    /// The seat it is served at.
    pub to: Seat,
    /// The digest of its content.
    pub content: Digest,
    /// Its members, in the order stated.
    pub expected: Vec<Member>,
    /// The seats its default `escalate` puts it to, in their order.
    pub escalation: Vec<Member>,
    /// Its line, over the expected set.
    pub line: ClosingRule,
    /// The deadline its author stated, where it stated one.
    pub deadline: Option<Time>,
    /// What follows for an act gated after its close, where it expires.
    pub default: SetDefault,
    /// What it said of its turn, where it said anything (§10).
    pub turn: Option<Said>,
    /// The amount it states on each meter, in the order it names them.
    pub budget: Vec<(Meter, Amount)>,
}

/// An addition to an ask, by an `ask` naming its set (§4.7): the members its asker adds to the
/// expected set, as it names them.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Addition {
    /// The set of the ask it adds to.
    pub set: Id,
    /// The members it adds, in their order.
    pub members: Vec<Member>,
}

/// An `answer` of an ask, by its set's id, with its kind (§4.3, §4.7).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Answer {
    /// The set of the ask it answers.
    pub set: Id,
    /// Its kind: `answer` unless its author says another.
    pub kind: Name,
}

/// A member of an expected set or of an escalation, as its author names it (§4.7): a seat; or a
/// name that is no seat, a principal's say, which names no member and is refused as a name that is
/// not declared, with no nearest value.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Member {
    /// A seat.
    Seat(Seat),
    /// A name that is no seat.
    Name(Name),
}

/// Returns each of `members` as a seat, in order; none where any is no seat (§4.7).
#[must_use]
pub fn seats(members: &[Member]) -> Option<Vec<Seat>> {
    members
        .iter()
        .map(|member| match member {
            Member::Seat(seat) => Some(seat.clone()),
            Member::Name(_) => None,
        })
        .collect()
}

/// Returns the code an ask's line is refused with over an expected set of `members` seats, where
/// it is refused (§4.7; §8.1, the act's shape): its number above the set (`line_past_copies`) or
/// below one (`line_below_one`). A line over one member is no line over a single copy: an ask's
/// line is held to its expected set alone.
#[must_use]
pub fn refused(line: ClosingRule, members: usize) -> Option<&'static str> {
    match line {
        ClosingRule::KOfN(k) if usize::try_from(k).unwrap_or(usize::MAX) > members => {
            Some("line_past_copies")
        }
        ClosingRule::KOfN(0) => Some("line_below_one"),
        ClosingRule::KOfN(_)
        | ClosingRule::One
        | ClosingRule::Majority
        | ClosingRule::All
        | ClosingRule::None => None,
    }
}

/// Who and what the set an ask opens is: its id, its root, the message the ask leaves, the seat and
/// principal of its asker, its expected set and escalation as seats, and its parent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Opening {
    /// The set's id.
    pub id: Id,
    /// The message the ask leaves.
    pub root: Id,
    /// The seat the ask was made as.
    pub sender: Seat,
    /// The principal that made it.
    pub principal: Principal,
    /// Its members, in the order stated.
    pub expected: Vec<Seat>,
    /// Its escalation, in its order.
    pub escalation: Vec<Seat>,
    /// The task it was made under, where its turn gave it one (§10).
    pub parent: Option<Id>,
}

/// Returns the set `ask` opens at `now`, `opening`, open with nothing answered (§4.7): its deadline
/// the asker's or else [`DEADLINE`] from now (§4.2), its line and its default as the ask states
/// them, and a close that cancels, since an ask has no copy to leave open.
#[must_use]
pub fn opened(ask: &Ask, opening: Opening, now: Time) -> Set {
    let Opening {
        id,
        root,
        sender,
        principal,
        expected,
        escalation,
        parent,
    } = opening;
    Set::Open(Open {
        id,
        root,
        sender,
        principal,
        line: ask.line,
        rest: Rest::Cancel,
        default: ask.default,
        deadline: ask
            .deadline
            .unwrap_or(Time(now.0.saturating_add(DEADLINE.0))),
        of: Of::Ask(Asked {
            expected,
            escalation,
            parent,
        }),
        tally: Tally {
            served: Vec::new(),
            counted: Counted::Answers(Vec::new()),
            late: Vec::new(),
        },
    })
}

/// Returns what an ask holds beside its set, where `set` is an ask's; none for copies.
#[must_use]
pub const fn asked(set: &Set) -> Option<&Asked> {
    match crate::saying::set::held_for(set) {
        Of::Ask(asked) => Some(asked),
        Of::Copies(_) => None,
    }
}

/// Returns whether `answering` is a member of the expected set of the ask whose set is `set`; never for
/// copies (§4.7).
#[must_use]
pub fn member(set: &Set, answering: &Seat) -> bool {
    asked(set).is_some_and(|asked| asked.expected.contains(answering))
}

/// Returns `set`, open, with `added` appended to its expected set, in their order (§4.7); a set of
/// copies, or one that has closed, as it is.
#[must_use]
pub fn added(set: Set, added: &[Seat]) -> Set {
    match set {
        Set::Open(mut open) => {
            match &mut open.of {
                Of::Ask(asked) => asked.expected.extend_from_slice(added),
                Of::Copies(_) => {}
            }
            Set::Open(open)
        }
        Set::Closed(closed) => Set::Closed(closed),
    }
}

/// Returns `set`, open, with the answer of `principal` of `kind` counted: its earlier answer, under
/// whichever member it was made, replaced, its place in the count kept (§4.7); a set that counts no
/// answers, or has closed, as it is.
#[must_use]
pub fn answered(set: Set, principal: &Principal, kind: &Name) -> Set {
    match set {
        Set::Open(mut open) => {
            match &mut open.tally.counted {
                Counted::Answers(answers) => {
                    match answers.iter_mut().find(|(who, _)| who == principal) {
                        Some((_, latest)) => latest.clone_from(kind),
                        None => answers.push((principal.clone(), kind.clone())),
                    }
                }
                Counted::Principals(_) | Counted::Addresses(_) => {}
            }
            Set::Open(open)
        }
        Set::Closed(closed) => Set::Closed(closed),
    }
}
