// SPDX-License-Identifier: Apache-2.0
//! The spelling of each type of the kernel's `shape::parties` that an entry or a fact of a spelled kind holds.

use kernel::shape::parties;

cases!(parties::Author {
    Principal { principal, seat, capacity, chain },
    Owner(first),
    Plane(first),
});
one!(parties::Principal);
cases!(parties::Party { Seat(first), Selection(first), Scope(first), Plane(first) });
cases!(parties::Capacity { Seat(first), Hold(first), Grant(first) });
nothing!(parties::Plane);
fields!(parties::Selection { seats, digest });
fields!(parties::Runtime {
    principal,
    seat,
    incarnation
});
