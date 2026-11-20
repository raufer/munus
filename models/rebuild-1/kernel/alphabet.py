# SPDX-License-Identifier: Apache-2.0
"""The whole alphabet of events, faults included, for random walks."""
from __future__ import annotations

from .courier import due
from .ledger import act
from .state import Cfg, State
from .worlds import P, REGIONS, world

K1, K2 = "desk/K1", "desk/K2"
SEATS = (K1, K2, "team/-")
REPLIES = ("taken", "taken", "lost", "none", "refused", "gone")
FIXED = dict(fix_id_first=True, fix_chain_token=True, fix_p11_assign=True,
             fix_distinct_later=True, fix_restart_live=True)


def start(**kw) -> State:
    """The small world, with the specification's rules on and its errors fixed."""
    return world(Cfg(**{**FIXED, "cap": 3, **kw}),
                 desk={"eligible": frozenset(P), "lease": 6, "delay": 1})


def events(s: State, pick) -> list:
    """Everything that might happen next. ``pick(n)`` gives a number below ``n``."""
    evs = [("tick", 1), ("tick", 3), ("courier",), ("backup",), ("restore",), ("outage", 8),
           ("index",)]
    evs += [("react", r) for r in due(s)]
    tids = sorted(s.tasks)
    for p in P:
        n = pick(4)
        key = ("K1", "K2")[pick(2)]
        region = REGIONS[pick(3)]
        seat = SEATS[pick(3)]
        evs += [
            ("act", act(p, "take", f"{p}-t{n}", role="desk", key=key, door=f"d{p}", safe=bool(pick(2)))),
            ("act", act(p, "take", f"{p}-e{n}", role="edit", key=region)),
            ("act", act(p, "take", f"{p}-m{n}", role="team", door=f"d{p}")),
            ("act", act(p, "release", f"{p}-r{n}", as_seat=f"edit/{region}", role="edit", key=region)),
            ("act", act(p, "release", f"{p}-rd{n}", as_seat=f"desk/{key}", role="desk", key=key)),
            ("act", act(p, "send", f"{p}-s{n}", as_seat=seat, to=SEATS[pick(3)], by=s.time + 6)),
            ("act", act(p, "post", f"{p}-p{n}", as_seat=seat, audience=(SEATS[pick(3)],))),
            ("beat", p, seat), ("crash", p), ("show", p), ("endturn", p),
            ("pull", p, seat), ("door", p, seat, REPLIES[pick(6)]),
            ("token", p, "edit", region), ("search", p, seat), ("read", p, seat),
        ]
        if tids:
            tid = tids[pick(len(tids))]
            what = ("answer", "report", "final", "refuse", "release", "ask")[pick(6)]
            evs += [
                ("tact", p, tid, what),
                ("act", act(p, "cancel", f"{p}-c{n}", as_seat=seat, task=tid)),
                ("act", act(p, "answer", f"{p}-a{n}", as_seat=seat, task=tid)),
                ("act", act(p, "take", f"{p}-ct{n}", as_seat=seat, role=f"T{tid}")),
                ("act", act(p, "witness", f"{p}-w{n}", as_seat=seat, about=("task", tid))),
                ("retire", tid),
            ]
    return evs


def alphabet(s: State, rng) -> list:
    return events(s, rng.randrange)
