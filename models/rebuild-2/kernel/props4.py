# SPDX-License-Identifier: Apache-2.0
"""§11 for stage 4: P9 projection, P15 conferral, and L4 as a check after each courier pass."""
from __future__ import annotations

from . import holds as H
from . import tasks as K
from .admit import Act
from .machine import SCOPE, member, owed, read, seats_of
from .props import prop
from .rules import G
from .step import Courier


def principals(s) -> set:
    return {h.holder for h in s.holds.values() if h.kind == "registration"}


def may_see(s, principal: str, mine: set, fact: tuple, seats: set | None = None) -> bool:
    """Recomputed from the envelopes: the fact names one of the reader's seats (`seats` narrows
    that to given seats), or its audience includes it, or the reader wrote it."""
    seats = mine if seats is None else seats
    kind, ref = fact
    if kind == "hold":
        return True  # `listed`: the directory
    if kind == "task":
        t = K.T(s)[ref]
        return bool({t.address, t.owed_to} & seats)
    if kind == "set":
        st = s.x["sets"][ref]
        return bool((set(st["expected"] or ()) | {st["owed_to"]}) & seats)
    if kind == "gated":
        g = G(s)[ref]
        return g["act"].principal == principal or (g["waits"][0] in ("judged", "witness") and any(
            "witness" in s.roles[seat.partition("/")[0]].carries for seat in seats))
    m = K.M(s)[ref]
    if m["author"][0] == principal or (m["kind"] == "post" and (m["to"] in seats or (m["to"] == SCOPE and member(s, seats)))):
        return True
    for t in K.T(s).values():
        if (t.msg == ref or ref in t.joined) and {t.address, t.owed_to} & seats:
            return True
    return any(ref in [v[2] for v in st["answers"].values()] and (set(st["expected"] or ()) | {st["owed_to"]}) & seats
               for st in s.x.get("sets", {}).values())


@prop("P9")
def projection(prev, event, s):
    for p in principals(s):
        mine = seats_of(s, p)
        for fact in read(s, p):
            if not may_see(s, p, mine, fact):
                return f"{p} read {fact}, which names none of its seats and has no audience for it"


@prop("P15")
def conferral(prev, event, s):
    """A take changes a reader's projection only through what the role carries and through
    `listed`. A33: what is owed to the seat it took is allowed too (§3.3 rule 5, the brief)."""
    if not isinstance(event, Act) or event.kind != "take" or "task" in dict(event.declared):
        return None
    new = [h for hid, h in s.holds.items() if hid not in prev.holds]
    if not new or s.reply.get("outcome") != "admitted":
        return None
    taken = {f"{h.role}/{H.rep(h.region)}" for h in new}
    before, p = read(prev, event.principal), event.principal
    gained = set(read(s, p)) - set(before) if before else set()
    for fact in gained:
        if not may_see(s, p, seats_of(s, p), fact, seats=taken):
            return f"the take of {sorted(taken)} let {p} read {fact}"


@prop("L4")
def wake_is_owed(prev, event, s):
    if not isinstance(event, Courier) or s.outage is not None:
        return None
    for seat in owed(s):
        made = s.x.get("wakes", {}).get(seat, [])
        day = [w for w in made if s.time - w < s.x.get("day", 1440)]
        if len(day) < s.x.get("wake_limit", 12) and (not made or s.time - made[-1] >= s.x.get("fold", 15)):
            return f"something waits at the door of {seat}, budget remains, and no wake was made"
