# SPDX-License-Identifier: Apache-2.0
"""A fair courier and fair runtimes, run to quiescence: the bounded check of L1.

From any state: the courier does everything due; every runtime that is alive
takes in, replies at its door, shows and ends its turn; a seat whose runtime
died is attended again by a principal that may take it; time moves on.
"""
from __future__ import annotations

from . import holding as H
from .ledger import act
from .machine import Disabled, step
from .state import State


def _try(s: State, ev) -> State:
    try:
        return step(s, ev)
    except Disabled:
        return s


def _who(s: State, seat: str, cands: tuple) -> str:
    """The holder whose runtime is up; failing that, the successor (the last named)."""
    for p in cands:
        rt = s.rts.get(p)
        if rt is not None and rt.alive and H.held_by(s, p, seat) is not None:
            return p
    return cands[-1]


def settle(s: State, attend: dict, rounds: int = 40) -> State:
    """``attend`` maps a seat to the principals that may attend it: its holder first,
    then the successor that registers when no runtime is up there."""
    attend = {k: (v,) if isinstance(v, str) else tuple(v) for k, v in attend.items()}
    for i in range(rounds):
        s = _try(s, ("courier",))
        for seat, cands in attend.items():
            p = _who(s, seat, cands)
            rt = s.rts.get(p)
            role, _, key = seat.partition("/")
            if rt is None or not rt.alive or H.held_by(s, p, seat) is None:
                s = _try(s, ("act", act(p, "take", f"fair:{p}:{seat}:{i}", role=role, key=key,
                                        door=f"d-{p}")))
            s = _try(s, ("pull", p, seat))
            s = _try(s, ("door", p, seat, "taken"))
        for p in sorted({p for cands in attend.values() for p in cands}):
            s = _try(s, ("show", p))
            s = _try(s, ("endturn", p))
        s = _try(s, ("courier",))
        if i > 2 and all(t.ending is not None for t in s.tasks.values()) and not any(
                rt.inbox or rt.turn for rt in s.rts.values()) and all(
                s.taken.get((seat, _who(s, seat, cands)), 0) >= s.head(seat)
                for seat, cands in attend.items()):
            break
        s = step(s, ("tick", 1))
    return s


def l1(s: State, attend: dict) -> str | None:
    """Every task ends, and the ending is served to its sender's seat: here, truly
    shown in a turn of a holder of that seat."""
    t = settle(s, attend)
    for tid, task in t.tasks.items():
        if task.ending is None:
            return f"task {tid} never ended"
        if task.sender in attend and (task.sender, ("ending", tid, task.ending[0])) not in t.g_shown:
            return f"the ending of task {tid} ({task.ending[0]}) was never shown at {task.sender}"
    return None
