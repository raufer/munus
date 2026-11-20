# SPDX-License-Identifier: Apache-2.0
"""§8.2 and §8.4 for tasks: the courier hands, expires, sets aside; the door replies; cursors."""
from __future__ import annotations

from dataclasses import dataclass

from . import holds as H
from . import tasks as K
from .acts_say import resume
from .admit import DUE, act, admit
from .ledger import react
from .sets import settle
from .state import PLANE, State
from .step import REACTORS, RESTORED


@dataclass(frozen=True)
class DoorReply:
    principal: str
    seat: str
    reply: str  # taken | refused | gone | none (no reply within the door's stated wait)


@dataclass(frozen=True)
class Cursor:  # a signal: taken through, shown through, against the seat's head
    principal: str
    seat: str
    taken: int
    shown: int


@dataclass(frozen=True)
class Crash:  # a runtime dies. The plane sees nothing but silence
    principal: str


@dataclass(frozen=True)
class Signal:  # any other value a runtime tells the plane: kept, with no revision
    name: tuple
    value: float


def hand_out(s: State) -> None:
    """§8.4 rules 1 and 4: record `handed`, then call. One hand outstanding for each door."""
    out, tried = s.x.setdefault("outstanding", {}), s.x.setdefault("unknown", set())
    for t in list(K.T(s).values()):
        if t.ending or t.custodian or t.aside or t.address == PLANE or not K.is_agent(s, t.address):
            continue
        if t.hands >= s.x.get("aside_after", 3):  # A15: the stated number is a parameter
            if react(s, "set_aside", f"{t.tid}", (("task", t.tid),), ((("task", t.tid), t.gen + 1),), s.time):
                t.aside, t.gen = True, t.gen + 1
            continue
        role, _, point = t.address.partition("/")
        for reg in [h for h in H.live(s, role) if H.covers(h.region, point)]:
            repeat = s.x.get("cards", {}).get(reg.holder, {}).get("repeat", False)
            if reg.hid in out or ((t.tid, reg.hid) in tried and not repeat):
                continue
            if react(s, "hand", f"{t.tid}:{reg.hid}:{t.hands}", (("task", t.tid), ("door", reg.holder)), (), s.time):
                t.hands += 1
                t.offered.add(("door", reg.holder))
                t.miles.setdefault("handed", s.time)
                out[reg.hid] = t.tid


def expire_one(s: State, t) -> None:
    if t.ending is not None or t.address == PLANE:
        return
    if t.question is not None:
        asked, reply_by = t.question
        if s.sw.fix("pause_bounded"):  # E5: a question may stop the clock for the task's own length
            length = t.deadline - t.paused - t.opened if t.deadline is not None else 0
            reply_by = min(reply_by, asked + max(0, length - t.paused))
        if s.time >= reply_by and react(s, "question_timeout", f"{t.tid}:{t.gen}", (("task", t.tid),), (), reply_by):
            s.notices.append((t.custodian, ("no_reply", t.tid)))  # the custodian is told
            resume(s, t, reply_by)  # the clock runs again from that time
    early = 3 if s.sw.bug("early_expiry") else 0
    waiting = any(g["status"] == "waiting" and g["waits"] == ("witness", t.tid) for g in s.x.get("gated", {}).values())
    if waiting and t.deadline is not None and s.time < t.deadline + s.x.get("grace", 0):
        return  # §4.5 grace: it stays open for a completion that a witness confirms was made in time
    if t.deadline is not None and t.question is None and s.time >= t.deadline - early:
        react(s, "expire", f"{t.tid}", (("task", t.tid),), ((("task", t.tid), t.gen + 1),), t.deadline)
        K.end_task(s, t, "expired", "deadline")


def expire(s: State) -> None:
    for t in list(K.T(s).values()):
        expire_one(s, t)
    for st in s.x.get("sets", {}).values():
        settle(s, st)


def named_task_due(s: State, a, args: dict) -> None:
    """§8.1 step 4 for the task an act names: its custody's hold, its question, its deadline."""
    t = K.T(s).get(args.get("task", args.get("about")))
    if t is not None and t.ending is None:
        if t.source is not None:
            H.apply_due(s, [s.holds[t.source]])
        expire_one(s, t)
        if t.in_set is not None:
            settle(s, s.x["sets"][t.in_set])


DUE.append(named_task_due)
REACTORS.extend([expire, hand_out])
RESTORED.append(lambda new, old: new.x.update(cursors={}, outstanding={}, unknown=set()))


def door_reply(s: State, ev: DoorReply) -> None:
    reg = H.registration(s, ev.principal, ev.seat)
    tid = s.x.get("outstanding", {}).get(reg.hid) if reg else None
    if tid is None:
        return
    t = K.T(s)[tid]
    if ev.reply == "taken":  # a take is judged the same way however it lands (§8.1 step 5)
        admit(s, act(ev.principal, ev.seat, "take", f"door:{tid}:{t.hands}", task=tid))
    elif ev.reply == "none":  # unknown: counts towards setting aside; the next hand may go
        s.x.setdefault("unknown", set()).add((tid, reg.hid))
    else:  # A31: `refused` and `gone` end the task unless another door attends the address
        role, _, point = ev.seat.partition("/")
        others = [h for h in H.live(s, role) if H.covers(h.region, point) and h.hid != reg.hid]
        s.x.setdefault("unknown", set()).add((tid, reg.hid))
        if not others:
            reason = "declined" if ev.reply == "refused" else "gone"
            admit(s, act(ev.principal, ev.seat, "refuse", f"door:{tid}:{t.hands}", task=tid, reason=reason))
    s.x["outstanding"].pop(reg.hid, None)


def cursor(s: State, ev: Cursor) -> None:
    """§4.6, §8.4 rule 6: a cursor is reported after the thing was shown, and never before."""
    reg = H.registration(s, ev.principal, ev.seat)
    head = s.x.get("heads", {}).get(ev.seat, [])
    old = s.x.setdefault("cursors", {}).get((ev.principal, ev.seat), (0, 0))
    if reg is None or ev.shown > len(head) or ev.taken > len(head):
        s.reply = {"outcome": "refused", "code": "cursor_ahead"}
        return
    s.x["cursors"][(ev.principal, ev.seat)] = (max(old[0], ev.taken), max(old[1], ev.shown))
    for kind, ref, _ in head[old[1]:ev.shown]:
        if kind == "task" and ref in K.T(s):
            K.T(s)[ref].miles.setdefault("shown", s.time)
    s.reply = {"outcome": "ok"}


def other(s: State, ev) -> None:
    if isinstance(ev, DoorReply):
        door_reply(s, ev)
    elif isinstance(ev, Cursor):
        cursor(s, ev)
    elif isinstance(ev, Signal):
        s.signals[ev.name] = ev.value
    elif isinstance(ev, Crash):
        s.x.setdefault("down", set()).add(ev.principal)
