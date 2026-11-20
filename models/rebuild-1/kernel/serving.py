# SPDX-License-Identifier: Apache-2.0
"""Serving: heads, cursors and the brief (§3.3 rule 5, §4.5, §8.4)."""
from __future__ import annotations

from . import holding as H
from .state import State

ENDED = ("ending", "answer", "late")


def serve(t: State, seat: str, item: tuple) -> int:
    """Record something served to a seat. Its head advances in the same step."""
    t.served[seat] = t.served.get(seat, ()) + (item,)
    return len(t.served[seat])


def brief(t: State, seat: str, p: str | None = None) -> tuple:
    """What the next holder is handed: what is open there, what ended since the
    last holder was shown anything, what the seat is owed, and the reports.
    C6 off: only what is open."""
    opened = tuple(sorted(k for k, x in t.tasks.items() if x.seat == seat and x.ending is None))
    owed = tuple(sorted(k for k, x in t.tasks.items() if x.sender == seat and x.ending is None))
    since = min(t.shown.get(seat, 0), t.head(seat))
    ended = ()
    if t.cfg.C6:
        ended = tuple(it for i, it in enumerate(t.served.get(seat, ()), start=1)
                      if i > since and it[0] in ENDED)
    reports = tuple(sorted(f.fid for f in t.facts.values()
                           if f.kind == "report" and f.about and f.about[1] in opened + owed))
    return (opened, ended, owed, reports)


def after_restore(t: State) -> None:
    """C4: every older cursor is refused, with a brief to its holder. The served
    log that came back is a prefix of the old one, so a cursor is cut to the head."""
    if not t.cfg.C4:
        return
    for seat in list(t.shown):
        t.shown[seat] = min(t.shown[seat], t.head(seat))
    for (seat, p), n in list(t.taken.items()):
        t.taken[(seat, p)] = min(n, t.head(seat))
        t.curg[(seat, p)] = t.G
        rt = t.rts.get(p)
        if rt is not None and rt.alive and H.held_by(t, p, seat) is not None:
            from dataclasses import replace
            t.rts[p] = replace(rt, inbox=rt.inbox + ((seat, t.head(seat), ("brief", brief(t, seat, p))),))
