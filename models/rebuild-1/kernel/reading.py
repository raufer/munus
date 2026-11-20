# SPDX-License-Identifier: Apache-2.0
"""Reading (§8.3): every read is a projection as of one revision. A derived
index is never served directly: each hit is read again through the projection."""
from __future__ import annotations

from . import holding as H
from .machine import Disabled, on
from .state import State


def readers(s: State, ref: tuple) -> set:
    """The seats that can see a fact now: its parties, its audience, its live grants."""
    if ref[0] == "task":
        x = s.tasks.get(ref[1])
        return set() if x is None else {x.seat, x.sender}
    f = s.facts.get(ref[1])
    if f is None:
        return set()
    who = {f.seat, f.to} | set(f.audience)
    who |= {g.to for g in s.facts.values() if g.kind == "grant" and g.live and g.about == ref}
    return who - {None}


def refs(s: State) -> list:
    return [("task", k) for k in s.tasks] + [("fact", k) for k in s.facts]


def visible(s: State, seat: str) -> frozenset:
    return frozenset(r for r in refs(s) if seat in readers(s, r))


def grade(s: State, ref: tuple, seat: str) -> str:
    """Until the close a sealed answer stands at the grade of existence for all but its author."""
    f = s.facts.get(ref[1]) if ref[0] == "fact" else None
    if f is not None and f.about and f.about[0] == "task":
        task = s.tasks.get(f.about[1])
        if task is not None and task.reveal == "sealed" and task.ending is None and f.seat != seat:
            return "existence"
    return "content"


@on("read")
def _read(t: State, ev):
    _, p, seat = ev
    if H.held_by(t, p, seat) is None:
        raise Disabled
    t.g_reads = (seat, visible(t, seat))


@on("index")
def _index(t: State, ev):
    """The search index catches up with the ledger."""
    if t.index[0] == t.rev:
        raise Disabled
    t.index = (t.rev, frozenset((r, seat) for r in refs(t) for seat in readers(t, r)))


@on("search")
def _search(t: State, ev):
    _, p, seat = ev
    if H.held_by(t, p, seat) is None:
        raise Disabled
    hits = frozenset(r for r, who in t.index[1] if who == seat)
    if t.cfg.C9:
        hits &= visible(t, seat)          # each hit is read again through the projection
    t.g_reads = (seat, hits)
