# SPDX-License-Identifier: Apache-2.0
"""The door and the runtime behind it (§4.3, §4.5, §8.4).

The runtime is outside the plane and volatile: what it has taken in and not yet
shown is lost when it crashes. The plane knows only what was handed, what was
replied, and the cursors a runtime reports.
"""
from __future__ import annotations

from dataclasses import replace

from . import holding as H
from .admit import admit
from .courier import DO, DUE
from .ledger import act
from .machine import Disabled, on
from .serving import brief
from .state import Rt, State
from .tasks import custodies, tdecl


def doors(s: State, seat: str) -> list:
    """The holders of a seat that have a door: (principal, hold)."""
    role, _, key = seat.partition("/")
    return [(h.holder, h) for h in s.holds.values()
            if h.decl == role and h.key == key and h.door and H.live(s, h)]


def _waiting_at(s: State, seat: str, p: str):
    """The hand outstanding at this door, if it still matters."""
    out = s.handed.get((seat, p))
    if out is None:
        return None
    task = s.tasks.get(out[0])
    if task is None or task.ending is not None or any(
            h.holder == p for h in custodies(s, out[0])):
        return None
    return out


def _due(s: State):
    first: dict = {}
    for tid in sorted(s.tasks):
        task = s.tasks[tid]
        if task.ending is not None or task.set_aside:
            continue
        d = s.decls[tdecl(tid)]
        for p, b in doors(s, task.seat):
            if (task.seat, p) in first:
                continue                      # one hand for each door, in the order of the head
            if any(h.holder == p for h in custodies(s, tid)) or p in [w for w, _ in task.done]:
                continue
            if task.expected is not None and p not in task.expected:
                continue
            if not H.room(s, d, "-", 1):
                continue
            out = _waiting_at(s, task.seat, p)
            if out is not None:
                first[(task.seat, p)] = None
                if out[0] != tid or out[1] == "out" or not b.repeat_safe:
                    continue                  # repeated only if the holder's card says it is safe
            n = s.handed.get(("n", tid, p), 0)
            first[(task.seat, p)] = ("setaside", tid) if n >= s.cfg.setaside_after \
                else ("hand", tid, p, n)
    return [r for r in first.values() if r is not None]


def _do_hand(s: State, r):
    if r not in _due(s):
        return None
    _, tid, p, n = r
    s.handed[(s.tasks[tid].seat, p)] = (tid, "out")      # recorded before the call
    s.handed[("n", tid, p)] = n + 1
    return [("handed", tid, p, n + 1)], None


def _do_setaside(s: State, r):
    if r not in _due(s):
        return None
    task = s.tasks[r[1]]
    s.tasks[r[1]] = replace(task, set_aside=True, gen=task.gen + 1)
    return [("set-aside", r[1])], None


DUE.append(_due)
DO["hand"] = _do_hand
DO["setaside"] = _do_setaside


def _rt(t: State, p: str, alive: bool = True) -> Rt:
    rt = t.rts.get(p)
    if rt is None or (alive and not rt.alive):
        raise Disabled
    return rt


def _has(rt: Rt, tid: int) -> bool:
    return any(it[2][:2] == ("offer", tid) for it in rt.inbox + (rt.turn or ()))


@on("door")
def _door(t: State, ev):
    """The door's reply to a hand: taken, refused, gone; or lost; or none at all."""
    _, p, seat, reply = ev
    out = t.handed.get((seat, p))
    if out is None or out[1] != "out" or _waiting_at(t, seat, p) is None:
        raise Disabled
    tid = out[0]
    n = t.handed.get(("n", tid, p), 0)
    if reply != "none":
        rt = _rt(t, p)
        if reply in ("taken", "lost") and not _has(rt, tid):
            t.rts[p] = replace(rt, inbox=rt.inbox + ((seat, t.head(seat), ("offer", tid)),))
    if reply == "taken":
        t.last = admit(t, act(p, "take", f"door:{tid}:{p}:{n}", as_seat=seat, role=tdecl(tid)))
        del t.handed[(seat, p)]
        if "take_is_debt" in t.cfg.mutate:
            t.tasks[tid] = replace(t.tasks[tid], taken_on=True, on_by="take")
    elif reply in ("refused", "gone"):
        t.last = admit(t, act(p, "refuse", f"door:{tid}:{p}:{n}", as_seat=seat, task=tid,
                              reason="declined" if reply == "refused" else "gone"))
        del t.handed[(seat, p)]
    else:
        t.handed[(seat, p)] = (tid, "unknown")


@on("pull")
def _pull(t: State, ev):
    """The runtime takes in what was served to its seat and is not a task to be handed."""
    _, p, seat = ev
    rt = _rt(t, p)
    seen, head = t.taken.get((seat, p), 0), t.head(seat)
    if H.held_by(t, p, seat) is None or head <= seen:
        raise Disabled
    items = tuple((seat, i, it) for i, it in enumerate(t.served[seat][seen:head], start=seen + 1)
                  if it[0] != "offer")
    t.rts[p] = replace(rt, inbox=rt.inbox + items)
    t.taken[(seat, p)] = head
    t.curg[(seat, p)] = t.G
    if not t.cfg.C6:
        t.shown[seat] = max(t.shown.get(seat, 0), head)   # C6 off: saved when taken in


def _tasks_in(item) -> list:
    if item[0] == "offer":
        return [item[1]]
    return list(item[1][0]) if item[0] == "brief" else []


@on("show")
def _show(t: State, ev):
    """A turn begins: everything taken in is shown to the agent."""
    rt = _rt(t, ev[1])
    if not rt.inbox or rt.turn is not None:
        raise Disabled
    t.rts[ev[1]] = replace(rt, turn=rt.inbox, inbox=())
    for seat, _, it in rt.inbox:
        if it[0] == "brief":
            t.g_shown |= {(seat, e[:3]) for e in it[1][1]}
        else:
            t.g_shown |= {(seat, it[:3])}
        t.g_shown |= {(seat, ("offer", tid)) for tid in _tasks_in(it)}


@on("tact")
def _tact(t: State, ev):
    """What the agent does about a task it was shown, inside the turn."""
    p, tid, what = ev[1:4]
    rt = _rt(t, p)
    seat = next((s for s, _, it in rt.turn or () if tid in _tasks_in(it)), None)
    task = t.tasks.get(tid)
    if seat is None or task is None:
        raise Disabled
    n = t.handed.get(("n", tid, p), 0)
    id = f"turn:{p}:{tid}:{what}:{n}:{ev[4] if len(ev) > 4 else ''}"
    a = {
        "answer": lambda: act(p, "answer", id, as_seat=seat, task=tid,
                              kind=ev[4] if len(ev) > 4 else "yes"),
        "report": lambda: act(p, "report", id, as_seat=seat, task=tid),
        "final": lambda: act(p, "report", id, as_seat=seat, task=tid, final=True),
        "refuse": lambda: act(p, "refuse", id, as_seat=seat, task=tid),
        "release": lambda: act(p, "release", id, as_seat=seat, role=tdecl(tid)),
        "ask": lambda: act(p, "send", id, as_seat=seat, to=task.sender, about=("task", tid)),
    }[what]()
    t.last = admit(t, a)
    t.rts[p] = replace(t.rts[p], acted=rt.acted | {tid})


@on("endturn")
def _endturn(t: State, ev):
    """The turn ran to its end. What was shown and not acted on is attended; then,
    and only then, the cursor is reported (§8.4 rule 6)."""
    p = ev[1]
    rt = _rt(t, p)
    if rt.turn is None:
        raise Disabled
    for seat, i, it in rt.turn:
        for tid in _tasks_in(it):
            task = t.tasks.get(tid)
            if task is None:
                continue
            t.handed[("shown", tid, p)] = True
            if tid not in rt.acted and task.ending is None and not task.taken_on:
                n = t.handed.get(("n", tid, p), 0)
                admit(t, act(p, "attend", f"attend:{p}:{tid}:{n}", as_seat=seat, task=tid))
        if t.cfg.C6:
            t.shown[seat] = max(t.shown.get(seat, 0), min(i, t.head(seat)))
    t.rts[p] = replace(t.rts[p], turn=None, acted=frozenset())


@on("crash")
def _crash(t: State, ev):
    """The runtime dies between two of its own steps. What it had taken in is gone."""
    if not _rt(t, ev[1]).alive:
        raise Disabled
    t.rts[ev[1]] = Rt(alive=False)


@on("retire")
def _retire(t: State, ev):
    """Storage retires a closed task. Its id and its ending stay (§9 clause 3)."""
    task = t.tasks.get(ev[1])
    if task is None or task.ending is None:
        raise Disabled
    del t.tasks[ev[1]]
    t.handed[("retired", ev[1])] = task.ending[0]
    if not t.cfg.C5:
        for k in [k for k, v in t.ids.items() if v[1][2] == ("task", ev[1])]:
            del t.ids[k]      # C5 off: the id is forgotten with its task


def after_take(t: State, a, out) -> None:
    """A principal that took a seat is behind its door: its runtime is up, and it
    is handed the brief. It is never handed a replay."""
    if a.verb != "take" or out[0] != "ok" or not out[2] or out[2][0] != "holds":
        return
    seat, b = out[2][1], out[2][7]
    if a.arg("door") is None:
        return
    rt = t.rts.get(a.p)
    inbox = rt.inbox if rt is not None and rt.alive else ()
    if any(b):
        inbox += ((seat, t.head(seat), ("brief", b)),)
    t.rts[a.p] = Rt(alive=True, inbox=inbox, turn=rt.turn if rt and rt.alive else None,
                    acted=rt.acted if rt and rt.alive else frozenset())
    t.taken[(seat, a.p)] = t.head(seat)
    t.curg[(seat, a.p)] = t.G
