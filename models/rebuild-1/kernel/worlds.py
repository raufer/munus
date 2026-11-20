# SPDX-License-Identifier: Apache-2.0
"""The small world of the brief: three principals and an owner, one space, one
agent role with two keys, one kind of claim over a prefix-matched resource with
three regions, one role with two places."""
from __future__ import annotations

from dataclasses import replace

from .admit import OWNER
from .ledger import act
from .machine import step
from .state import Cfg, Decl, State

P = ("p1", "p2", "p3")
OWN = "own"
REGIONS = ("/a", "/a/b", "/c")
ALL = frozenset(P)


def decls(lease: int = 4, delay: int = 2) -> dict:
    owner = frozenset({OWNER})
    return {
        # an agent: one place, a heartbeat, no term; eligible is set for each test
        "desk": Decl("desk", keys=frozenset({"K1", "K2"}), eligible=frozenset({"p1"}),
                     lease=lease, removable=owner),
        # a kind of claim: prefix-matched, one place, refused when full
        "edit": Decl("edit", matcher="prefix", keys=frozenset(REGIONS), eligible=ALL,
                     lease=lease, delay=delay, removable=owner),
        # a role with two places: no heartbeat renews it, only work does
        "team": Decl("team", places=2, eligible=ALL, lease=None, keepalive=False,
                     removable=owner, vacant="owner"),
    }


def world(cfg: Cfg | None = None, declare=None, **over) -> State:
    """A space, opened by its owner, with the declarations made."""
    s = State(cfg or Cfg())
    s = step(s, ("act", act(OWN, "open", "open")))
    ds = decls()
    ds.update(declare or {})
    for name, d in ds.items():
        if name in over:
            d = replace(d, **over[name])
        s = step(s, ("act", act(OWN, "rule", f"decl-{name}", as_seat=OWNER, declare=d)))
        assert s.last[0] == "ok", s.last
    return s


def run(s: State, *events) -> State:
    for ev in events:
        s = step(s, ev)
    return s


def take(p, role, key="-", id=None, **kw):
    return ("act", act(p, "take", id or f"{p}-take-{role}{key}", role=role, key=key, **kw))


def release(p, role, key="-", id=None, **kw):
    seat = f"{role}/{key}"
    return ("act", act(p, "release", id or f"{p}-rel-{role}{key}", as_seat=kw.pop("as_seat", seat),
                       role=role, key=key, **kw))


def hold_of(s: State, p: str, role: str, key: str = "-"):
    for h in s.holds.values():
        if h.decl == role and h.key == key and h.holder == p and h.ended is None:
            return h
    return None


def take_index(s: State, p: str, role: str, key: str, nth: int = -1) -> int:
    """The index in the ghost history of the n-th take of this place by ``p``."""
    found = [i for i, t in enumerate(s.g_takes) if t[2] == role and t[3] == key and t[4] == p]
    return found[nth]
