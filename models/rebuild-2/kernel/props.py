# SPDX-License-Identifier: Apache-2.0
"""§11 the properties, evaluated after every step. Each check recomputes from the state's
plain fields, and not through the functions it is checking. Stage 1: P1 (seats), P3, P7, P8,
P10, P14."""
from __future__ import annotations

from . import holds as H
from .admit import Act
from .ledger import digest
from .state import PLANE, State

CHECKS: list = []  # (name, fn(prev, event, s) -> message or None)


def prop(name: str):
    def register(fn):
        CHECKS.append((name, fn))
        return fn
    return register


def check(prev: State, event, s: State) -> list[str]:
    out = []
    for name, fn in CHECKS:
        message = fn(prev, event, s)
        if message:
            out.append(f"{name}: {message}")
    return out


@prop("P1")
def capacity(prev, event, s):
    for h in s.holds.values():
        role = s.roles[h.role]
        if h.ended is None and role.hi is not None:
            point = H.rep(h.region)
            units = sum(o.units for o in s.holds.values()
                        if o.role == h.role and o.ended is None and H.covers(o.region, point))
            if units > role.hi:
                return f"{units} units at {h.role}/{point}, places {role.hi}"


def ran_out(s: State, h, time: int) -> bool:
    role = s.roles[h.role]
    lease = role.lease is not None and h.last_break + role.silence <= time
    return lease or (role.term is not None and h.first_time + role.term <= time)


@prop("P3")
def authority(prev, event, s):
    for e in s.entries[len(prev.entries):]:
        if e.gen != s.gen or e.author[0] == PLANE or e.outcome != "admitted":
            continue
        first = e.act == "take" and dict(e.declared).get("seat") == e.author[1]
        if not e.author[3] and not first:
            return f"{e.act} by {e.author[0]} took effect with no hold"
        if e.author[2] is not None and len(e.author[3]) < 2:
            return f"{e.act} named capacity {e.author[2]} and no hold of it"
        for hid, gen in e.author[3]:
            h = prev.holds.get(hid)
            if h is None or h.ended is not None or h.gen != gen or ran_out(prev, h, e.time):
                return f"{e.act} by {e.author[0]} under hold {hid} that was not live"


@prop("P7")
def identity(prev, event, s):
    keys = [(e.author[0], e.author[1], e.id) for e in s.entries]
    if len(keys) != len(set(keys)):
        return "two entries for one author and id"
    if isinstance(event, Act) and prev.gen == s.gen and prev.outage is None:
        key = (event.principal, event.seat, event.id)
        before = [e for e in prev.entries if (e.author[0], e.author[1], e.id) == key]
        if before and before[0].digest == digest(event.kind, event.declared, event.capacity):
            if s.reply.get("entry") != before[0] or len(s.entries) != len(prev.entries):
                return "a retry did not return what was recorded"


@prop("P8")
def order(prev, event, s):
    if (s.gen, s.rev) < (prev.gen, prev.rev):
        return f"the pair went from {(prev.gen, prev.rev)} to {(s.gen, s.rev)}"
    if s.time < prev.time:
        return f"time ran back from {prev.time} to {s.time}"
    for e in s.entries[len(prev.entries):]:
        if e.due is not None and e.time < e.due:
            return f"{e.act} recorded at {e.time}, due at {e.due}"
    for h in s.holds.values():
        role = s.roles[h.role]
        if h.ended == "lease" and h.end_time < h.last_break + role.silence:
            return f"hold {h.hid} lapsed at {h.end_time}, before its silence ran out"
        if h.ended == "term" and h.end_time < h.first_time + role.term:
            return f"hold {h.hid} ended its term early"
        if h.ended is not None and h.end_time > s.time:
            return f"hold {h.hid} has an end in the future"


@prop("P10")
def fencing(prev, event, s):
    for j, (role, region, token, truth) in enumerate(s.accepted):
        for (role0, region0, token0, truth0) in s.accepted[:j]:
            if role0 == role and H.overlap(region0, region) and truth < truth0:
                return f"a resource accepted the holder of take {truth} after that of {truth0}"
    for i in range(1, len(s.issued)):
        if s.issued[i] <= max(s.issued[:i]):
            return f"token {s.issued[i]} is not larger than every one before it"


@prop("P14")
def eligibility(prev, event, s):
    for hid, ok in s.x.get("eligible_at_take", {}).items():
        if not ok:
            return f"hold {hid} was taken by a holder that was not eligible"
