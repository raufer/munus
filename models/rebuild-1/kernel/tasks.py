# SPDX-License-Identifier: Apache-2.0
"""The task (§4.2 to §4.6): what is owed, its places, its closing line, its ending."""
from __future__ import annotations

from dataclasses import replace

from . import holding as H
from .courier import DO, DUE
from .serving import serve
from .state import Decl, Fact, State, Task


def tdecl(tid: int) -> str:
    return f"T{tid}"


def custodies(s: State, tid: int, live_only: bool = True) -> list:
    name = tdecl(tid)
    return [h for h in s.holds.values()
            if h.decl == name and (H.live(s, h) if live_only else True)]


def task_gen(s: State, task: Task) -> int:
    """A task's generation moves with its holder, its position, its end and its terms."""
    return task.gen + s.place_gen.get((tdecl(task.tid), "-"), 0)


def position(s: State, task: Task) -> str:
    """A view (§4.4)."""
    if task.ending is not None:
        return "closed"
    if task.taken_on:
        return "working"
    return "taken" if custodies(s, task.tid) else "waiting"


def on_reply_path(s: State, task: Task) -> bool:
    if not task.about or task.about[0] != "task":
        return False
    parent = s.tasks.get(task.about[1])
    return parent is not None and parent.sender == task.seat


def open_task(t: State, rev: int, seat: str, sender: str, by: str, deadline: int, **kw) -> Task:
    """One task, and the declaration of its places: the same form as any seat's."""
    tid = t.new_id()
    task = Task(tid=tid, gen=1, seat=seat, sender=sender, by=by, deadline=deadline,
                opened=rev, **kw)
    t.tasks[tid] = task
    t.decls[tdecl(tid)] = Decl(
        tdecl(tid), places=task.places, eligible=task.expected,
        eligible_holders_of=None if task.expected is not None else seat,
        offer_confers=True, lease=None, under=True)
    serve(t, seat, ("offer", tid))
    return task


def new_fact(t: State, kind: str, by: str, seat: str | None, rev: int, **kw) -> Fact:
    f = Fact(fid=t.new_id(), kind=kind, by=by, seat=seat, rev=rev, **kw)
    t.facts[f.fid] = f
    return f


def needed(task: Task) -> int | None:
    kind, n = task.line[0], task.line[1] if len(task.line) > 1 else None
    if kind != "answers" or n == "none":
        return None
    size = len(task.expected or ())
    return {"one": 1, "all": size, "majority": size // 2 + 1}.get(n, n)


def line_met(s: State, task: Task) -> tuple | None:
    """The closing line. Returns (way, detail) when the task should close."""
    if task.ending is not None:
        return None
    if task.stop is not None:
        k = sum(1 for _, kind, _ in task.answers if kind == task.stop[0])
        if k >= task.stop[1]:
            return "completed", ("stopped", k)
    if task.line[0] == "answers":
        n = needed(task)
        k = sum(1 for _, kind, _ in task.answers if kind == task.counts)
        if n is not None and k >= n:
            return "completed", ("count", k)
        return None
    # the default: every place taken has ended
    if not task.done or custodies(s, task.tid):
        return None
    if s.cfg.line_all == "places" and task.places is not None and len(task.done) < task.places:
        return None
    ways = [w for _, w in task.done]
    good = [w for w in ways if not w.startswith("refused")]
    if good:
        return "completed", ("by", good[-1])
    return "refused", ("reason", ways[-1].partition(":")[2])


def witnessed(s: State, tid: int) -> bool:
    return any(f.kind == "record" and f.about == ("task", tid) and f.counts and f.live
               for f in s.facts.values())


def unverified(s: State, task: Task) -> bool:
    """§4.4: where a rule requires a witness, a completion is gated until the record exists."""
    met = line_met(s, task)
    return bool(s.cfg.witness_rule and met and met[0] == "completed" and not witnessed(s, task.tid))


def close_task(t: State, tid: int, way: str, detail, due: int) -> list:
    """The one place a task ends. The sender is told which way."""
    task = t.tasks[tid]
    if task.ending is not None and "end_twice" not in t.cfg.mutate:
        return []
    t.tasks[tid] = replace(task, ending=(way, detail, t.time, due))
    for h in custodies(t, tid, live_only=False):
        if h.ended is None:            # live or not: the cascade may not have reached it
            H.end(t, h, "closed", t.time)
    # the thing has ended: its declaration is retired, so the one path refuses a take
    if "keep_places" not in t.cfg.mutate:
        t.decls[tdecl(tid)] = replace(t.decls[tdecl(tid)], keys=frozenset())
    answers = tuple(fid for _, _, fid in task.answers)
    serve(t, task.sender, ("ending", tid, way, answers))
    if task.seat != task.sender:
        serve(t, task.seat, ("ending", tid, way, ()))
    # the one pause: a question to the sender that ends lets the clock run again
    for other in list(t.tasks.values()):
        if tid in other.questions:
            left = tuple(q for q in other.questions if q != tid)
            moved = other.deadline
            if not left and other.paused_at is not None:
                moved += t.time - other.paused_at
            t.tasks[other.tid] = replace(other, questions=left, deadline=moved,
                                         paused_at=None if not left else other.paused_at)
    return [("ending", tid, way)]


# -- reactions: close a task whose line is met; end it at its deadline -------
def _due(s: State):
    for tid, task in s.tasks.items():
        if task.ending is not None:
            continue
        if line_met(s, task) and not unverified(s, task):
            yield ("close", tid)
        elif task.paused_at is None and s.time >= task.deadline:
            yield ("expire", tid)


def _do_close(s: State, r):
    task = s.tasks.get(r[1])
    met = line_met(s, task) if task else None
    if not met or unverified(s, task):
        return None
    return close_task(s, r[1], met[0], met[1], s.time), None


def _do_expire(s: State, r):
    task = s.tasks.get(r[1])
    if task is None or task.ending is not None or task.paused_at is not None \
            or s.time < task.deadline:
        return None
    detail = None
    if task.default is not None:
        # a default declared in advance; `proceed` only if enough were shown the question
        shown = sum(1 for p in (task.expected or ()) if s.handed.get(("shown", task.tid, p)))
        detail = ("default", task.default if task.default != "proceed" or shown >= task.quorum
                  else "none")
    return close_task(s, r[1], "expired", detail, task.deadline), task.deadline


DUE.append(_due)
DO["close"] = _do_close
DO["expire"] = _do_expire
