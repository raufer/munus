// SPDX-License-Identifier: Apache-2.0
//! The two measures over live facts the world counts from its own state: the repeats guard's
//! group, by sender, address, content and what it is about, counted once for each message; and a
//! seat's unattended tasks.

use munus_kernel::saying::task;
use munus_kernel::shape::ledger::{Digest, Grouped, Id};
use munus_kernel::shape::parties::Party;

use super::World;
use super::facts::as_message;

impl World {
    /// Counts the group `group` of a measure over live facts: the unattended messages said from
    /// one seat to another, of one content and about one fact, once each whatever their copies;
    /// or a seat's unattended tasks; and 0 for any other group.
    pub fn counted(&self, group: &[Grouped]) -> i64 {
        let counted = match group {
            [
                Grouped::Party(from),
                Grouped::Party(to),
                Grouped::Digest(content),
                Grouped::About(about),
            ] => {
                let mut said: Vec<&Id> = self
                    .tasks()
                    .into_iter()
                    .filter(|found| {
                        let envelope = task::envelope(found);
                        task::unattended(found)
                            && task::sender(envelope) == Some(from)
                            && Party::Seat(task::to(found).clone()) == *to
                            && self.content(task::message(found)) == Some(content)
                            && envelope.about.as_ref().map(|on| &on.fact) == about.as_ref()
                    })
                    .map(task::message)
                    .collect();
                said.sort();
                said.dedup();
                said.len()
            }
            [Grouped::Party(Party::Seat(at))] => self
                .tasks()
                .into_iter()
                .filter(|found| task::to(found) == at && task::unattended(found))
                .count(),
            _ => 0,
        };
        i64::try_from(counted).unwrap_or(i64::MAX)
    }

    /// The digest of a message's content.
    fn content(&self, id: &Id) -> Option<&Digest> {
        let found = self.state.facts.get(id).and_then(as_message);
        found.map(|message| &message.content)
    }
}
