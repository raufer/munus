# SPDX-License-Identifier: Apache-2.0
"""H1: one declared hold. Twelve scenarios through the one path of ``holding.py``."""
from __future__ import annotations

from . import holding as H
from .admit import OWNER
from .ledger import act
from .machine import step
from .props import check
from dataclasses import replace

from .state import Cfg, Decl, State
from .worlds import ALL, OWN, hold_of, release, take, world

OWNERS = frozenset({OWNER})
EXTRA = {
    "eng": Decl("eng", matcher="prefix", eligible=frozenset({"p1", "p2"}), lease=4),
    "note": Decl("note", matcher="prefix", places=None, eligible=ALL, lease=4),
    "pool": Decl("pool", places=20, eligible=ALL | {OWN}, lease=None),
    "slot": Decl("slot", matcher="interval", eligible=ALL, lease=4),
    "standby": Decl("standby", eligible=ALL, lease=None, keepalive=False),
}
# The fixed settings of an earlier design (H1). ``None`` = any value.
V5 = {
    "registration": {"places": 1, "keepalive": True, "term": None, "eligible": None,
                     "matcher": "exact"},
    "claim": {"places": (1, None), "term": None, "entry": "take"},
    "binding": {},
}


def v5_can(kind: str, d: Decl) -> list:
    """The fields of ``d`` that the earlier design's fixed settings for ``kind`` cannot say."""
    out = []
    for name, fixed in V5[kind].items():
        v = getattr(d, name)
        if (v not in fixed) if isinstance(fixed, tuple) else (v != fixed):
            out.append(name)
    return out


def go(s: State, *evs) -> State:
    for ev in evs:
        t = step(s, ev)
        bad = check(s, ev, t)
        assert bad == [], (ev, bad)
        s = t
    return s


def scenarios() -> dict:
    """name -> (the earlier design's kind, declaration it needs, [(what happened, expected)])."""
    out = {}
    w = lambda **over: world(Cfg(), declare=EXTRA, **over)   # noqa: E731

    s = go(w(), take("p1", "desk", "K1", door="d1"))
    anyone = replace(s.decls["desk"], eligible=None)     # these two need no eligibility
    out["a session registering at a key"] = ("registration", anyone, [
        (s.last[0], "ok"), (hold_of(s, "p1", "desk", "K1").gen, 1)])

    t = go(s, take("p1", "desk", "K1", id="again", door="d1b"))
    h1, h2 = hold_of(s, "p1", "desk", "K1"), hold_of(t, "p1", "desk", "K1")
    out["a restart of the same principal"] = ("registration", anyone, [
        ((h2.hid, h2.gen), (h1.hid, 2)), (h2.token > h1.token, True)])

    t = go(s, ("tick", 5), take("p3", "desk", "K1"))
    out["a stranger at an unattended key"] = ("registration", t.decls["desk"], [
        (t.last[:2], ("refused", "eligible"))])

    t = go(w(), take("p1", "eng", "D-"), take("p2", "eng", "D-1042"))
    out["a second principal asking for a key an engine attends by prefix"] = (
        "registration", replace(t.decls["eng"], eligible=None),
        [(t.last[:2], ("refused", "full"))])

    t = go(w(), take("p1", "edit", "/a"), take("p2", "edit", "/a/b"))
    out["an exclusive claim"] = ("claim", t.decls["edit"], [(t.last[:2], ("refused", "full"))])

    t = go(w(), take("p1", "note", "/a"), take("p2", "note", "/a/b"))
    first = hold_of(t, "p1", "note", "/a").hid
    out["an advisory claim with a crossing told to both"] = ("claim", t.decls["note"], [
        (t.last[0], "ok"), (t.last[2][6], (first,)),
        (t.served["note//a"][-1][0], "crossing")])

    t = go(w(), take("p1", "pool", units=5), take("p2", "pool", units=5),
           take("p3", "pool", units=5), take(OWN, "pool", units=6))
    u = go(t, take(OWN, "pool", units=5, id="five"))
    out["5 of 20 units"] = ("claim", t.decls["pool"], [
        (t.last[:2], ("refused", "full")), (u.last[0], "ok")])

    t = go(w(), take("p1", "slot", "R1:2-5"), take("p2", "slot", "R1:4-6"))
    u = go(t, take("p2", "slot", "R1:5-7", id="b"), take("p3", "slot", "R2:2-5"))
    out["a slot within a room"] = ("claim", t.decls["slot"], [
        (t.last[:2], ("refused", "full")), (u.last[0], "ok")])

    t = go(w(), take("p1", "team"), take("p2", "team"), take("p3", "team"))
    out["a role with two places and a third taker"] = ("binding", t.decls["team"], [
        (t.last[:2], ("refused", "full"))])

    t = go(w(), take("p1", "standby"), ("tick", 100))
    out["a standby role with no lease"] = ("binding", t.decls["standby"], [
        (H.live(t, hold_of(t, "p1", "standby")), True)])

    t = go(w(), take("p1", "edit", "/a"))
    hid = hold_of(t, "p1", "edit", "/a").hid
    t = go(t, ("act", act(OWN, "revoke", "rv", as_seat=OWNER, hid=hid, ground="removed")))
    u = go(t, take("p2", "edit", "/a"))
    out["a removal that takes effect at its entry"] = ("claim", t.decls["edit"], [
        (t.holds[hid].ended[0], "revoked"), (t.holds[hid].ended[1], t.entries[-1].time),
        (u.last[0], "ok")])

    from . import scenarios as S
    t = S.two_desks(Cfg())
    t = go(t, S.send("p1", S.K1, S.K2, "s1", by=40), ("courier",), ("door", "p2", S.K2, "taken"))
    tid = max(t.tasks)
    custody = hold_of(t, "p2", f"T{tid}")
    u = go(t, ("crash", "p2"), ("tick", 7))
    v = go(u, ("courier",))
    out["a task taken under a binding that then ends"] = ("binding", t.decls[f"T{tid}"], [
        (H.live(t, custody), True), (H.live(u, u.holds[custody.hid]), False),
        (v.holds[custody.hid].ended[0], "source"), (v.tasks[tid].ending, None)])
    return out
