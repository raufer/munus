# SPDX-License-Identifier: Apache-2.0
"""The courier (§8.2): the plane's one actor in time. Level-triggered.

For each condition that holds and whose reaction is not recorded, it performs
the reaction through the ledger with a derived id, so that doing it twice does
no harm. Each reaction records when it fell due.
"""
from __future__ import annotations

from . import holding as H
from .ledger import commit, lookup, plane_author
from .state import PLANE, State

DUE: list = []    # f(s) -> reactions that are due; a reaction is a tuple (kind, ...)
DO: dict = {}     # kind -> f(s, r) -> (effects, time it fell due) | None when not due
SAME_STEP = ("close",)   # reactions on the facts an act names: one step with the act


def due(s: State) -> list:
    out = []
    for f in DUE:
        out += list(f(s))
    return sorted(set(out), key=repr)


def rid_of(r: tuple) -> str:
    return "r:" + ":".join(str(x) for x in r)


def react(s: State, r: tuple) -> bool:
    """Perform one reaction. False when it is already recorded or no longer due."""
    rid = rid_of(r)
    if "react_twice" not in s.cfg.mutate and lookup(s, PLANE, rid, rid) is not None:
        return False
    out = DO[r[0]](s, r)
    if out is None:
        return False
    if out == "self":        # the reaction made its own entry (a pass)
        return True
    effects, when = out[:2]
    name = out[2] if len(out) > 2 else r[0]
    e = commit(s, plane_author(), name, r[1:], rid, rid, "applied", tuple(effects), when)
    s.ids[(PLANE, rid)] = (rid, ("ok", (s.G, e.rev), None))
    if r[0] not in SAME_STEP:
        settle_after(s)
    return True


def apply_due(s: State, named: set) -> None:
    """§8.1 step 4: record first any end that has passed, for the facts the act names."""
    for r in due(s):
        if (r[0] == "end" and r[1] in named) or (r[0] == "expire" and ("T", r[1]) in named):
            react(s, r)


def settle_after(s: State, touched=None) -> None:
    """§9 clause 9: an act and the reactions on the facts it names are one step."""
    for _ in range(8):
        todo = [r for r in due(s) if r[0] in SAME_STEP]
        if not any([react(s, r) for r in todo]):
            return


def run(s: State, limit: int = 200) -> int:
    """A fair courier: every due reaction, until none is left."""
    n = 0
    while n < limit:
        todo = due(s)
        if not any([react(s, r) for r in todo]):
            return n
        n += 1
    return n


# -- the end of a hold: its lease, its term, the end of its source --------
def _due_ends(s: State):
    for h in s.holds.values():
        d = H.due_end(s, h)
        if d is not None:
            yield ("end", h.hid, h.gen, d[0])
        elif "lapse_early" in s.cfg.mutate and h.ended is None and H.lease_end(s, h) is not None:
            yield ("end", h.hid, h.gen, "lapse")


def _do_end(s: State, r: tuple):
    from .saying import returned

    _, hid, gen, way = r
    h = s.holds.get(hid)
    if h is None or h.ended is not None or h.gen != gen:
        return None
    d = H.due_end(s, h)
    if d is None:
        if "lapse_early" not in s.cfg.mutate:
            return None
        d = ("lapse", H.lease_end(s, h))
    H.end(s, h, d[0], d[1])
    returned(s, h, d[0])
    return [("hold", hid, d[0])], d[1]


DUE.append(_due_ends)
DO["end"] = _do_end
