# SPDX-License-Identifier: Apache-2.0
"""§4 the task: what is owed about a message. Custody, position, ending, heads, the brief."""
from __future__ import annotations

from dataclasses import dataclass, field

from . import holds as H
from .state import PLANE, State

TASK_END: list = []  # sets and budgets add what follows an ending


@dataclass
class Task:
    tid: int
    msg: int
    address: str  # the seat it is owed by: the copy's addressee
    owed_to: str  # the party it is owed to: the sender's seat
    sender: str  # the sender's principal (guards count principals)
    opened: int
    deadline: int | None  # None only for a copy under a line (§4.7)
    gen: int = 1
    custodian: tuple | None = None  # (principal, seat it acted as); None = the plane
    source: int | None = None  # the hold the custody is under (§3.3 rule 5)
    taken_on: str | None = None  # None | act | promise | assign
    ending: tuple | None = None  # (way, detail, time)
    ends: int = 0
    in_set: int | None = None
    offered: set = field(default_factory=set)  # who a hand or an assign made eligible to take it
    hands: int = 0
    aside: bool = False
    question: tuple | None = None  # (asked at, reply by)
    paused: int = 0
    joined: list = field(default_factory=list)
    miles: dict = field(default_factory=dict)
    done_by: str | None = None
    late: list = field(default_factory=list)  # completions after the ending: evidence only
    end_rev: tuple | None = None


def T(s: State) -> dict:
    return s.x.setdefault("tasks", {})


def M(s: State) -> dict:
    return s.x.setdefault("msgs", {})


def is_agent(s: State, seat: str) -> bool:
    role = s.roles.get(seat.partition("/")[0])
    return role is not None and role.kind == "agent"


def holders(s: State, seat: str) -> list[str]:
    """Who attends an agent's seat (principals), or who holds any other seat (agents' seats)."""
    role, point = H.split(s, seat)
    return [h.holder for h in H.live(s, role) if H.covers(h.region, point)]


def serve(s: State, seat: str, kind: str, ref) -> None:
    """§4.6: a seat's head advances in the step that records anything served to it. §3.4: what
    is sent to a seat that parties hold is told to each holder through its own address."""
    heads = s.x.setdefault("heads", {})
    down = [] if seat == PLANE or is_agent(s, seat) else holders(s, seat)
    for at in [seat] + down:
        heads.setdefault(at, []).append((kind, ref, s.rev))


def position(s: State, t: Task) -> str:
    """§4.5: a view. A14: a task taken on reads `working` even while the plane has it."""
    if t.ending is not None:
        return "closed"
    if any(g["status"] == "waiting" and g["waits"] == ("witness", t.tid) for g in s.x.get("gated", {}).values()):
        return "unverified"  # a completion waits for its witness's record
    if t.aside:
        return "set aside"
    if t.question is not None:
        return "input-required"
    if t.taken_on is not None:
        return "working"
    return "taken" if t.custodian is not None else "waiting"


def end_task(s: State, t: Task, way: str, detail: str, by: str | None = None) -> bool:
    """§4.5: a task ends exactly once, and the party it is owed to is told which way."""
    if t.ending is not None and not s.sw.bug("double_end"):
        t.late.append((way, detail, s.time))  # recorded as evidence, counts for nothing
        return False
    t.ending, t.ends, t.gen = (way, detail, s.time), t.ends + 1, t.gen + 1
    t.end_rev = (s.gen, s.rev)
    t.done_by = by if way == "completed" else t.done_by
    t.custodian, t.source, t.question = None, None, None  # custody ends with the task
    lined = t.in_set is not None and s.x["sets"][t.in_set]["line"] is not None
    if not lined or s.sw.bug("tell_copies"):
        serve(s, t.owed_to, "ending", t.tid)  # under a line only the set's ending is told
    serve(s, t.address, "ended", t.tid)  # noticed at every door at which it was handed
    for hook in TASK_END:
        hook(s, t)
    return True


def give_back(s: State, h, reason: str) -> None:
    """§3.3 rule 5: when the hold ends, the task returns to the seat, in the plane's hands."""
    if s.sw.bug("lose_custody"):
        return
    for t in T(s).values():
        if t.source == h.hid and t.ending is None:
            t.custodian, t.source, t.gen = None, None, t.gen + 1
    s.x.setdefault("outstanding", {}).pop(h.hid, None)


H.END_HOOKS.append(give_back)


def brief(s: State, seat: str) -> dict:
    """§3.3 rule 5: what is open there, with what was said about it; what ended since anything
    was last shown there; and what the seat is itself owed. Never a replay."""
    shown = max([c[1] for (p, at), c in s.x.get("cursors", {}).items() if at == seat] + [0])
    head = s.x.get("heads", {}).get(seat, [])
    return {
        "open": {t.tid: list(t.joined) for t in T(s).values() if t.address == seat and t.ending is None},
        "ended": [ref for (kind, ref, _) in head[shown:] if kind in ("ending", "ended")],
        "owed": [t.tid for t in T(s).values() if t.owed_to == seat and t.ending is None],
    }
