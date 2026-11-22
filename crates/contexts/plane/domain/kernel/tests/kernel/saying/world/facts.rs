// SPDX-License-Identifier: Apache-2.0
//! Each kind of fact the world reads out of its state, by the fact's own case.

use munus_kernel::shape::act::Gated;
use munus_kernel::shape::ledger::Fact;
use munus_kernel::shape::saying::Message;
use munus_kernel::shape::seats::Hold;
use munus_kernel::shape::task::Task;

/// The task a fact is, where it is one.
pub const fn as_task(fact: &Fact) -> Option<&Task> {
    match fact {
        Fact::Task(found) => Some(found),
        Fact::Role(_) | Fact::Hold(_) | Fact::Message(_) | Fact::Gated(_) | Fact::Offer(_) => None,
    }
}

/// The hold a fact is, where it is one.
pub const fn as_hold(fact: &Fact) -> Option<&Hold> {
    match fact {
        Fact::Hold(hold) => Some(hold),
        Fact::Role(_) | Fact::Message(_) | Fact::Task(_) | Fact::Gated(_) | Fact::Offer(_) => None,
    }
}

/// The message a fact is, where it is one.
pub const fn as_message(fact: &Fact) -> Option<&Message> {
    match fact {
        Fact::Message(message) => Some(message),
        Fact::Role(_) | Fact::Hold(_) | Fact::Task(_) | Fact::Gated(_) | Fact::Offer(_) => None,
    }
}

/// The gated act a fact is, where it is one.
pub const fn as_gated(fact: &Fact) -> Option<&Gated> {
    match fact {
        Fact::Gated(gated) => Some(gated),
        Fact::Role(_) | Fact::Hold(_) | Fact::Task(_) | Fact::Message(_) | Fact::Offer(_) => None,
    }
}
