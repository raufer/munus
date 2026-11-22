// SPDX-License-Identifier: Apache-2.0
//! A measure over live facts as the store's index would keep it, with the kernel's own predicates:
//! the count of one group, read at a time, and with one gated act left out where the kernel asks
//! for the repeats guard at that act's pass (§5, §6.7).

use kernel::saying::task;
use kernel::shape::ledger::{Digest, Fact, Grouped, Id, Name, Time};
use kernel::shape::parties::Party;

use crate::kernel::Kernel;
use crate::kernel::answer::gated;

/// The count of one group of the measure `name` at `now`, as the store's index would keep it
/// with the kernel's predicates: `repeats`, the unattended tasks from a seat to an address with
/// one content's digest about one fact, opened within its window, where the address is the seat
/// the task is owed to and never its sender, which its envelope also names, and the messages that
/// wait at their gates there, the gated act `besides` left out; `unattended` and `gated`, an
/// address's tasks of each kind. None for a measure or a group it does not keep.
pub fn counted(
    space: &Kernel,
    name: &Name,
    group: &[Grouped],
    now: Time,
    besides: Option<&Id>,
) -> Option<i64> {
    let tasks = space.state.facts.values().filter_map(|fact| match fact {
        Fact::Task(task) => Some(task),
        Fact::Role(_) | Fact::Hold(_) | Fact::Message(_) | Fact::Gated(_) => None,
    });
    let count = |found: usize| i64::try_from(found).ok();
    match (name.0.as_str(), group) {
        (
            "repeats",
            [
                Grouped::Party(from),
                Grouped::Party(to),
                Grouped::Digest(content),
                Grouped::About(about),
            ],
        ) => {
            let window = space.start.repeats()?;
            let unattended = tasks
                .filter(|found| {
                    let envelope = task::envelope(found);
                    task::unattended(found)
                        && task::sender(envelope) == Some(from)
                        && *to == Party::Seat(task::to(found).clone())
                        && content_of(space, task::message(found)) == Some(content)
                        && envelope.about.as_ref().map(|about| &about.fact) == about.as_ref()
                        && envelope.lifetime.started.0.saturating_add(window.0) > now.0
                })
                .count();
            let at_gates = gated::Group {
                from,
                to,
                content,
                about: about.as_ref(),
                window,
                now,
            };
            count(unattended.saturating_add(gated::repeating(space, &at_gates, besides)))
        }
        ("unattended" | "gated", [Grouped::Party(Party::Seat(seat))]) => count(
            tasks
                .filter(|found| task::to(found) == seat)
                .filter(|found| {
                    if name.0 == "gated" {
                        task::position(found) == task::Position::Gated
                    } else {
                        task::unattended(found)
                    }
                })
                .count(),
        ),
        _ => None,
    }
}

/// The digest of a message's content.
fn content_of<'a>(space: &'a Kernel, message: &Id) -> Option<&'a Digest> {
    match space.state.facts.get(message) {
        Some(Fact::Message(message)) => Some(&message.content),
        Some(Fact::Role(_) | Fact::Hold(_) | Fact::Task(_) | Fact::Gated(_)) | None => None,
    }
}
