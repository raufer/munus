# SPDX-License-Identifier: Apache-2.0
"""H3, the other realisation: exactly one custodian for each task.

"(all, one answer)" for three members, built from what the kernel already has:
a task for each member (a send to a selection), each with one place and the
default line. The task "that the plane holds" above them does not exist in the
kernel, so its part is played here by the asker, by hand. What the asker has to
do by hand is what the plane would need new rules for.
"""
from __future__ import annotations

from . import h2, h3
from .ledger import act, digest_of
from .state import Cfg


def places_and_line() -> dict:
    """Form A: one task with a place for each member and a line of one answer."""
    s0, tid, who = h3.panel(Cfg(), 3, {"line": ("answers", "one")})
    a = len(s0.entries) - 1                        # count from the ask itself
    s = h2.go(s0, h3.answer("p1", tid))
    closed = s.tasks[tid].ending is not None
    s = h2.go(s, h3.answer("p2", tid))             # a late answer
    late = s.last[2][0]
    return {"tasks": 1, "entries": len(s.entries) - a, "closed by": s.entries[a + 2].act,
            "closed": closed, "late answer": late}


def replaced_under_places() -> str:
    s0, tid, who = h3.panel(Cfg(), 3, {"line": ("answers", "all")})
    s = h2.go(s0, h3.answer("p1", tid, "no"), h3.answer("p1", tid, "yes", 1))
    return s.last[2][0]


def one_custodian_each() -> dict:
    """Form B: a task for each member; the asker closes the rest by hand."""
    s0 = h2.start(True)
    seats = tuple(h2.seat(p) for p in ("pb", "pc", "pd"))
    plan = act("pa", "send", "wide", as_seat=h2.seat("pa"), wait=("plan",), by=500, to=seats)
    s = h2.go(s0, ("act", plan),
              ("act", act("pa", "apply", "go", as_seat=h2.seat("pa"), digest=digest_of(plan))))
    s = h2.go(s, *[("react", r) for r in [("open", s.gated and max(s.gated), x) for x in seats]])
    kids = sorted(k for k in s.tasks if k not in s0.tasks)
    answer = lambda p, tid, n=0: ("act", act(p, "answer", f"{p}-a{n}", as_seat=h2.seat(p), task=tid))  # noqa: E731
    s = h2.go(s, answer("pb", kids[0]))
    # the line "one answer" is met. Nothing in the kernel closes the other two:
    still_open = [k for k in kids if s.tasks[k].ending is None]
    s = h2.go(s, *[("act", act("pa", "cancel", f"c{k}", as_seat=h2.seat("pa"), task=k))
                   for k in still_open])
    by_hand = len(still_open)
    late = h2.step(s, answer("pc", kids[1])).last[:2]
    again = h2.step(s, answer("pb", kids[0], 1)).last[:2]
    return {"tasks": len(kids), "entries": len(s.entries) - len(s0.entries),
            "closed by hand": by_hand, "late answer": late, "replaced answer": again,
            "facts": len(s.facts) - len(s0.facts) + len(kids)}
