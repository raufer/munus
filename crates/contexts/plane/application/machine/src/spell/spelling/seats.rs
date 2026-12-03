// SPDX-License-Identifier: Apache-2.0
//! The spelling of each type of the kernel's `shape::seats` that an entry or a fact of a spelled kind holds.

use kernel::shape::seats;

fields!(seats::Role {
    name,
    declarer,
    keys,
    eligible,
    carries,
    places,
    matching,
    keepalive,
    on_full,
    lands,
    lease,
    term,
    delay,
    cooloff,
});
cases!(seats::Hold { Live(first), Ended(first) });
cases!(seats::Eligible { Any, Declarer, Principals(first) });
fields!(seats::Places { lower, upper });
cases!(seats::Match {
    Exact,
    Prefix,
    Interval
});
cases!(seats::OnFull { Refuse, Gate });
cases!(seats::Lands { Take, Appoint(first), Confirm(first), Lot });
fields!(seats::Lease { silence, breaks });
fields!(seats::Live {
    id,
    holder,
    region,
    units,
    limit,
    generation,
    token,
    began,
    taken,
    renewed,
    source,
});
fields!(seats::Ended {
    id,
    holder,
    region,
    units,
    generation,
    ended,
    ending
});
fields!(seats::Seat { space, role, point });
cases!(seats::Breaks { Presence, Work });
cases!(seats::Holder { Principal(first), Seat(first) });
cases!(seats::Region {
    Seat(first),
    Prefix { space, role, prefix },
    Interval { space, role, within, from, to },
    All { space, role },
});
fields!(seats::Token {
    generation,
    revision
});
cases!(seats::Ending { Release, Hand(first), Lapse(first) });
cases!(seats::Lapse {
    Lease,
    Term,
    Revoke,
    Source,
    Restore
});
