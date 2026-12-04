// SPDX-License-Identifier: Apache-2.0
//! Where the kernel has not yet built the order in which the text and the model refuse an act: the
//! driver stops the step as not built, in words that name the clause, so that no vector passes or
//! fails by it.

use kernel::acts::{Answering, Made, Stated};
use kernel::shape::ledger::Name;

use crate::kernel::Kernel;

/// Returns why the vector stops where the kernel has not built the text's order, in words that
/// name the clause; none elsewhere.
///
/// An answer naming a set, made as a seat of which its principal holds no live registration, of a
/// set of copies or of an ask as a seat that is no member of its expected set: the text checks what
/// the set is before §8.1's step 3, and the model refuses the first `answer_a_copy` and the second
/// `not_asked`, where the kernel refuses both `not_holder` at step 3, before anything is brought up
/// to date.
///
/// It stops nothing else of an answer of a set, and two differences still open are left to fail
/// where a vector holds them: an answer that states no seat, which the kernel refuses
/// `not_holder` and the model `not_asked`; and an answer made as a seat whose registration ends on
/// the way, of copies or as a seat that is no member, which the kernel refuses `not_holder` once
/// the end is recorded, where the model refuses `answer_a_copy` or `not_asked`. A member there is
/// refused `not_asked` by both, after the ask's close where it has come.
#[must_use]
pub fn clause(space: &Kernel, made: &Made) -> Option<&'static str> {
    let seat = made.seat.as_ref()?;
    let Stated::Answer(Answering::Set(answer)) = &made.stated else {
        return None;
    };
    let principal = kernel::shape::parties::Principal(Name(made.credential.0.clone()));
    if crate::kernel::answer::registration(space, &principal, seat).is_some() {
        return None;
    }
    let asked = space
        .state
        .facts
        .get(&answer.set)
        .and_then(kernel::saying::set::of)
        .is_some_and(|found| kernel::saying::ask::member(found, seat));
    (!asked).then_some(
        "an answer naming a set, made as a seat of which its author holds no live registration, \
         of copies or as no member of an ask, which the kernel refuses `not_holder` at §8.1's \
         step 3 before anything is brought up to date, where the text and the model check what \
         the set is first and refuse `answer_a_copy` or `not_asked`",
    )
}
