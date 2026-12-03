// SPDX-License-Identifier: Apache-2.0
//! The spelling of each type of the kernel's `shape::act` that an entry or a fact of a spelled kind holds.

use kernel::shape::act;

cases!(act::Act {
    Take,
    Hand,
    Send,
    Ask,
    Promise,
    Assign,
    Amend,
    Release,
    Refuse,
    Answer,
    Report,
    Attend,
    Cancel,
    Revoke,
    Post,
    Witness,
    Apply,
    Watch,
    Rule,
    Grant,
    Open,
    Redact,
    Reaction(first),
});
cases!(act::Waits { Approval(first), Judged(first), Set(first), Apply });
