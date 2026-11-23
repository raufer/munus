// SPDX-License-Identifier: Apache-2.0
//! Where the text forbids what the model does and the kernel follows the text: the driver stops
//! the step as not built, in words that name the clause, so that no vector passes or fails by it.

use kernel::acts::{Answering, Made, Releasing, Stated, Taking};
use kernel::shape::ledger::{Fact, Name};

use crate::kernel::Kernel;

/// Returns why the vector stops where the text forbids what the model does and the kernel follows
/// the text, in words that name the clause; none elsewhere.
///
/// An `attend` made as a seat that parties hold: a principal acts only as a seat it attends, and
/// the act is refused `not_holder` (§2); the model finds the agent's seat whose turn it is by
/// searching for it, and records the attend as admitted. And an act on a task at an agent's seat
/// other than the one it is made as, which its principal also attends: the act is made as the seat
/// it names (§2), which neither holds the task nor binds its seat, and is refused; the model makes
/// it as the task's own seat, and records it admitted there. And an answer naming a set, made as a
/// seat its principal does not attend: the text refuses it `not_holder` at §8.1's step 3, where the
/// model refuses an answer of copies `answer_a_copy` and one of an ask `not_asked`.
#[must_use]
pub fn clause(space: &Kernel, made: &Made) -> Option<&'static str> {
    let seat = made.seat.as_ref()?;
    let task = match &made.stated {
        Stated::Attend(_) => {
            let role = space.state.roles.get(&seat.role)?;
            return (!role.keys).then_some(
                "an `attend` made as a seat that parties hold, where the text refuses it and the \
                 model makes it as the agent's seat whose turn it is (§2)",
            );
        }
        Stated::Answer(Answering::Set(_)) => {
            let principal = kernel::shape::parties::Principal(Name(made.credential.0.clone()));
            return crate::kernel::answer::registration(space, &principal, seat)
                .is_none()
                .then_some(
                    "an answer naming a set, made as a seat its author does not attend, which the \
                     text refuses `not_holder` (§8.1, step 3) and the model `answer_a_copy` or \
                     `not_asked`",
                );
        }
        Stated::Take(Taking::Task(task) | Taking::Amendment(task))
        | Stated::Answer(Answering::Task(task))
        | Stated::Release(Releasing::Task(task))
        | Stated::Report(kernel::saying::on::Report {
            task,
            completion: _,
        })
        | Stated::Refuse(kernel::saying::on::Refuse { task, reason: _ }) => task,
        Stated::Rule(_)
        | Stated::Take(Taking::Seat(_))
        | Stated::Send(_)
        | Stated::Ask(_)
        | Stated::Cancel(_)
        | Stated::Amend(_)
        | Stated::Witness(_)
        | Stated::Assign(_)
        | Stated::Release(Releasing::Hold(_))
        | Stated::Revoke(_) => return None,
    };
    let Some(Fact::Task(found)) = space.state.facts.get(task) else {
        return None;
    };
    let to = kernel::saying::task::to(found);
    let principal = kernel::shape::parties::Principal(Name(made.credential.0.clone()));
    let elsewhere = to != seat
        && space
            .state
            .roles
            .get(&to.role)
            .is_some_and(|role| role.keys)
        && crate::kernel::answer::registration(space, &principal, to).is_some();
    elsewhere.then_some(
        "an act on a task at another agent's seat its principal attends, made as the seat it \
         names, where the text refuses it and the model makes it as the task's seat (§2)",
    )
}
