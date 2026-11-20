# SPDX-License-Identifier: Apache-2.0
"""A small world: a few principals, a few seats. Tests and walks start here."""
from __future__ import annotations

from .admit import Act, act
from .state import Role, State, Switches
from .step import step


def world(fixes=(), bugs=(), **roles) -> State:
    s = State(sw=Switches(frozenset(fixes), frozenset(bugs)))
    s.x["charter"] = True
    s.roles = {
        "agent": Role("agent", lease="presence", silence=10),
        "pool": Role("pool", hi=2, lease="presence", silence=10),
        "file": Role("file", kind="footprint", scope="prefix", lease="work", silence=10, delay=5),
        "desk": Role("desk", kind="role", lo=1, hi=2, lease="presence", silence=10,
                     carries=frozenset({"witness", "member"})),
        "owner": Role("owner", kind="role", eligible=frozenset({"agent/root"}),
                      carries=frozenset({"revoke", "offer", "rule", "cancel", "assign", "settle"})),
    }
    s.roles.update(roles)
    return s


def run(s: State, *events) -> State:
    for ev in events:
        s = step(s, ev)
    return s


class Client:
    """Makes ids before it sends (§9 clause 3), and remembers its last act for a retry."""

    def __init__(self, principal: str, seat: str | None = None):
        self.principal, self.seat, self.n, self.last = principal, seat or f"agent/{principal}", 0, None

    def __call__(self, kind: str, /, capacity: str | None = None, gens=None, id: str | None = None, **args) -> Act:
        self.n += 1
        self.last = act(self.principal, self.seat, kind, id or f"{self.principal}-{self.n}", capacity, gens, **args)
        return self.last

    def register(self, **args) -> Act:
        return self("take", seat=self.seat, **args)
