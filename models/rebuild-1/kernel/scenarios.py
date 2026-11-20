# SPDX-License-Identifier: Apache-2.0
"""The scenarios of the nine switches. ``on`` is the specification's rule."""
from __future__ import annotations

from dataclasses import replace

from .explore import Scenario
from .machine import step
from .state import Cfg
from .worlds import release, run, take, take_index, world


def cfg(base: Cfg | None = None, **kw) -> Cfg:
    return replace(base or Cfg(), **kw)


def c1_claims(on: bool, base: Cfg | None = None) -> Scenario:
    """Two principals take claims on /a and /a/b."""
    s = world(cfg(base, C1=on))
    t1, t2 = take("p1", "edit", "/a")[1], take("p2", "edit", "/a/b")[1]
    if on:
        scripts = {"p1": [("act", t1)], "p2": [("act", t2)]}
    else:
        scripts = {"p1": [("judge", t1), ("commit", t1)], "p2": [("judge", t2), ("commit", t2)]}
    return Scenario("C1 claims", s, scripts, props=("P1",))


def c3(on: bool, base: Cfg | None = None) -> Scenario:
    """A claim on /a at generation 4 lapses; another takes /a/b; the first acts at the resource."""
    s = world(cfg(base, C3=on))
    s = run(s, *[take("p1", "edit", "/a", id=f"t{i}") for i in range(4)])
    assert s.holds[max(s.holds)].gen == 4
    s = step(s, ("token", "p1", "edit", "/a"))
    scripts = {"p2": [take("p2", "edit", "/a/b"), ("token", "p2", "edit", "/a/b")],
               "p1": [("token", "p1", "edit", "/a")]}
    return Scenario("C3 token", s, scripts, free=lambda s: [("tick", 6)], budget={"tick": 1},
                    props=("P10",))


def c4_hold(on: bool, prop: str, base: Cfg | None = None) -> Scenario:
    """A hold lost after the backup is live again after the restore."""
    s = world(cfg(base, C4=on), edit={"lease": None})
    s = run(s, take("p1", "edit", "/a"), ("backup",))
    scripts = {
        "p1": [release("p1", "edit", "/a", id="r1"), release("p1", "edit", "/a", id="r2")],
        "p2": [take("p2", "edit", "/a"), ("token", "p2", "edit", "/a"), ("token", "p2", "edit", "/a")],
        "p3": [take("p3", "edit", "/a"), ("token", "p3", "edit", "/a")],
    }
    return Scenario(f"C4 restore ({prop})", s, scripts, free=lambda s: [("restore",)],
                    budget={"restore": 1}, props=(prop,))


def c7(on: bool, base: Cfg | None = None) -> Scenario:
    """A session's lease lapses and a stranger registers at its address."""
    s = world(cfg(base, C7=on))
    s = run(s, take("p1", "desk", "K1", door="d1"))
    return Scenario("C7 stranger", s, {"p3": [take("p3", "desk", "K1", door="d3")]},
                    free=lambda s: [("tick", 5)], budget={"tick": 1}, props=("P14",))


# ===== stage 2 ================================================================
from .ledger import act  # noqa: E402

K1, K2 = "desk/K1", "desk/K2"
DESK = {"eligible": frozenset({"p1", "p2", "p3"}), "lease": 6}


def send(p, seat, to, id, **kw):
    return ("act", act(p, "send", id, as_seat=seat, to=to, **kw))


def two_desks(c: Cfg, doors: bool = True, **over) -> "State":
    """p1 at K1 and p2 at K2."""
    s = world(c, **{"desk": DESK, **over})
    return run(s, take("p1", "desk", "K1", door="d1" if doors else None),
               take("p2", "desk", "K2", door="d2" if doors else None))


def c1_cap(on: bool, base: Cfg | None = None) -> Scenario:
    """A fourth send under a cap of three."""
    s = two_desks(cfg(base, C1=on, cap=3), doors=False)
    s = run(s, send("p1", K1, K2, "s1"), send("p1", K1, K2, "s2"))
    a, b = send("p1", K1, K2, "s3")[1], send("p1", K1, K2, "s4")[1]
    if on:
        scripts = {"a": [("act", a)], "b": [("act", b)]}
    else:
        scripts = {"a": [("judge", a), ("commit", a)], "b": [("judge", b), ("commit", b)]}
    return Scenario("C1 cap", s, scripts, props=("CAP",), reactions=False)


def c5_reply(on: bool, base: Cfg | None = None) -> Scenario:
    """A retry after a lost reply, under a cap that the first attempt filled."""
    s = two_desks(cfg(base, C5=on, cap=3), doors=False)
    s = run(s, send("p1", K1, K2, "s1"), send("p1", K1, K2, "s2"))
    return Scenario("C5 retry after a lost reply", s, {"p1": [send("p1", K1, K2, "s3")] * 2},
                    props=("RETRY", "P7"), reactions=False)


def c5_retired(on: bool, base: Cfg | None = None) -> Scenario:
    """A retry after the task was retired from storage."""
    s = two_desks(cfg(base, C5=on))
    s = run(s, send("p1", K1, K2, "s1"), ("courier",), ("door", "p2", K2, "taken"),
            ("show", "p2"), ("endturn", "p2"))
    tid = max(s.tasks)
    assert s.tasks[tid].ending is not None
    return Scenario("C5 retry after retirement", s,
                    {"store": [("retire", tid)], "p1": [send("p1", K1, K2, "s1")]},
                    props=("RETRY", "P7"), reactions=False)


def c6(on: bool, base: Cfg | None = None, crash_anywhere: bool = False) -> Scenario:
    """The sender's runtime crashes after taking in an ending and before any turn;
    a successor registers."""
    from .fair import l1

    s = two_desks(cfg(base, C6=on))
    s = run(s, send("p1", K1, K2, "s1", by=40), ("courier",), ("door", "p2", K2, "taken"),
            ("show", "p2"), ("endturn", "p2"))
    attend = {K1: ("p1", "p3"), K2: "p2"}      # p3 is the successor at K1
    if crash_anywhere:
        scripts = {"rt": [("pull", "p1", K1), ("show", "p1"), ("endturn", "p1")]}
        return Scenario("C6 crash anywhere", s, scripts, free=lambda s: [("crash", "p1")],
                        budget={"crash": 1}, props=(), final=lambda s: l1(s, attend),
                        reactions=False)
    scripts = {"rt": [("pull", "p1", K1), ("crash", "p1")]}
    return Scenario("C6 crash before the turn", s, scripts, props=(),
                    final=lambda s: l1(s, attend), reactions=False)


# ===== stage 3 ================================================================
from .admit import OWNER  # noqa: E402
from .worlds import OWN, hold_of  # noqa: E402


def c2(on: bool, base: Cfg | None = None) -> Scenario:
    """A holder's gated act waits for an approval; the holder is removed; a successor
    acts; the approval arrives."""
    s = world(cfg(base, C2=on, gate_sends_by="edit//a"), desk=DESK)
    s = run(s, take("p2", "desk", "K2"), take("p1", "edit", "/a"),
            send("p1", "edit//a", K2, "g1"))
    assert s.last[0] == "gated"
    rev, hid = s.last[1][1], hold_of(s, "p1", "edit", "/a").hid
    scripts = {
        "owner": [("act", act(OWN, "revoke", "rv", as_seat=OWNER, hid=hid, ground="removed")),
                  ("act", act(OWN, "witness", "ap", as_seat=OWNER, about=("gated", rev)))],
        "p2": [take("p2", "edit", "/a")],
    }
    return Scenario("C2 pass", s, scripts, props=("P3",))


def c8(on: bool, base: Cfg | None = None) -> Scenario:
    """A principal hands a task to a second seat of its own, which completes it, and
    then witnesses it."""
    s = world(cfg(base, C8=on, witness_rule=True),
              desk={"eligible": frozenset({"p1"}), "lease": None})
    s = run(s, take("p1", "desk", "K1", door="d1"), take("p1", "desk", "K2", door="d2"),
            take("p3", "team"), send("p3", "team/-", K1, "s1", by=40), ("courier",),
            ("door", "p1", K1, "taken"))
    tid = max(s.tasks)
    role = f"T{tid}"
    scripts = {"p1": [
        ("act", act("p1", "hand", "h", as_seat=K1, role=role, to=K2)),
        ("act", act("p1", "take", "t", as_seat=K2, role=role, offer=True)),
        ("act", act("p1", "report", "r", as_seat=K2, task=tid, final=True)),
        ("act", act("p1", "witness", "w", as_seat=K1, about=("task", tid))),
    ]}
    return Scenario("C8 distinct", s, scripts, props=("P13",))


def c9(on: bool, base: Cfg | None = None) -> Scenario:
    """A grant is revoked; the index is twenty revisions behind; the former grantee searches."""
    s = two_desks(cfg(base, C9=on))
    s = run(s, ("act", act("p1", "post", "po", as_seat=K1)))
    fid = s.last[2][1]
    s = run(s, ("act", act("p1", "grant", "gr", as_seat=K1, on=fid, to=K2)))
    gid = s.last[2][1]
    s = run(s, ("index",), ("act", act("p1", "revoke", "rv", as_seat=K1, grant=gid, ground="over")),
            *[("act", act("p1", "post", f"f{i}", as_seat=K1)) for i in range(19)])
    assert s.rev - s.index[0] == 20
    return Scenario("C9 search", s, {"p2": [("search", "p2", K2)]},
                    free=lambda s: [("index",)], budget={"index": 1}, props=("P9",))


def faults(base: Cfg | None = None, safe: bool = False, ticks: int = 1) -> Scenario:
    """One tell, with every fault of the brief that touches it: a crash of either
    runtime between any two of its steps, a door's reply that is lost or never comes,
    a hand that is repeated, the courier late by any number of steps, time passing.
    Every property after every event, and L1 from every state reached."""
    from .fair import l1

    s = world(cfg(base), desk=DESK)
    s = run(s, take("p1", "desk", "K1", door="d1"), take("p2", "desk", "K2", door="d2", safe=safe),
            send("p1", K1, K2, "s1", by=12))
    attend = {K1: "p1", K2: "p2"}
    scripts = {"rt1": [("pull", "p1", K1), ("show", "p1"), ("endturn", "p1")],
               "rt2": [("show", "p2"), ("endturn", "p2")]}

    def free(s):
        return [("crash", "p1"), ("crash", "p2"), ("tick", 4),
                ("door", "p2", K2, "taken"), ("door", "p2", K2, "lost"), ("door", "p2", K2, "none")]

    return Scenario("faults on one tell" + (" (repeat-safe door)" if safe else ""), s, scripts,
                    free=free, budget={"crash": 2, "tick": ticks, "door": 3},
                    final=lambda s: l1(s, attend))
