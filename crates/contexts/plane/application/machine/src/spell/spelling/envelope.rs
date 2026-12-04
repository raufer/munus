// SPDX-License-Identifier: Apache-2.0
//! The spelling of each type of the kernel's `shape::envelope` that an entry or a fact of a spelled kind holds.

use kernel::shape::envelope;

fields!(envelope::Declared {
    said,
    fields,
    budgets
});
fields!(envelope::Envelope {
    kind,
    source,
    parties,
    scope,
    about,
    audience,
    lifetime,
    declared,
    observed,
    evidence,
    serves,
});
cases!(envelope::Said {
    Name(first),
    Seat(first),
    Seats(first),
    Digest(first),
    Number(first),
    Waits(first),
    Lines(first),
});
cases!(envelope::Kind {
    Scope,
    Seat,
    Registration,
    Binding,
    Grant,
    Selection,
    Subscription,
    Task(first),
    Message(first),
    Report(first),
    Record(first),
    Clause,
    DeclaredName,
    Protocol,
});
fields!(envelope::Source {
    act,
    author,
    behalf,
    parent,
    epochs
});
cases!(envelope::Label {
    Debtor,
    Creditor,
    Holder,
    Witness,
    Subject
});
fields!(envelope::About {
    fact,
    generation,
    digest
});
fields!(envelope::Lifetime {
    started,
    generation,
    ends
});
cases!(envelope::Recorded {
    Witnessed { by, over },
    Unverified,
    Breached { norm, by },
    Superseded { by },
});
cases!(envelope::End {
    Deadline(first),
    Lease(first),
    Term(first),
    Source(first),
    Condition(first),
});
