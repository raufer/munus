# SPDX-License-Identifier: Apache-2.0
"""Saying and owing (§4): send, answer, post, report, refuse, cancel, promise, and attention."""
from __future__ import annotations

from dataclasses import replace

from . import holding as H
from .admit import GUARDS, NAMES, OWNER, Ctx, verb
from .state import State
from .tasks import (close_task, custodies, new_fact, on_reply_path, open_task, task_gen, tdecl)


def returned(s: State, h, way: str) -> None:
    """A hold ended by the clock. Custody is read off the holds, so nothing to move."""
    gave_back(s, h)


def gave_back(s: State, h) -> None:
    if "lose_task" in s.cfg.mutate and h.decl[:1] == "T" and h.decl[1:].isdigit():
        s.tasks.pop(int(h.decl[1:]), None)


def cap_guard(s: State, a) -> str | None:
    """A cap is a line on a measure: open tasks owed by one seat. A reply path is exempt."""
    to = a.arg("to")
    if a.verb != "send" or s.cfg.cap is None or not isinstance(to, str):
        return None
    about = a.arg("about")
    if about and about[0] == "task" and about[1] in s.tasks and s.tasks[about[1]].sender == to:
        return None
    n = sum(1 for x in s.tasks.values()
            if x.seat == to and x.ending is None and not on_reply_path(s, x))
    return "cap" if n >= s.cfg.cap else None


GUARDS.append(cap_guard)
for _v in ("answer", "report", "refuse", "cancel", "attend", "witness"):
    NAMES[_v] = lambda s, a: (("T", a.arg("task")),)


def custody_for(t: State, x: Ctx, task):
    """The author's custody. Any act by a holder on a task lands the take in the same step."""
    p = x.a.p
    for h in custodies(t, task.tid):
        if h.holder == p:
            return h
    if x.party != task.seat:
        return None
    out = H.take(t, t.decls[tdecl(task.tid)], "-", p, p, token=(t.G, x.rev),
                 sources=tuple(h.hid for h in x.chain()), prejudged=x.prejudged)
    if out[0] != "ok":
        return None
    x.effects.append(("hold", out[1].hid, 1))
    if "take_is_debt" in t.cfg.mutate:
        t.tasks[task.tid] = replace(t.tasks[task.tid], taken_on=True, on_by="take")
    return out[1]


def take_on(t: State, tid: int, how: str) -> None:
    """The seat owes only by its own act (§4.3)."""
    task = t.tasks[tid]
    if not task.taken_on:
        t.tasks[tid] = replace(task, taken_on=True, on_by=how, gen=task.gen + 1)


def finish(t: State, x: Ctx, tid: int, hold, way: str) -> None:
    """A custodian's place ends by something it did. The line decides the rest."""
    H.end(t, hold, "done", t.time)
    task = t.tasks[tid]
    t.tasks[tid] = replace(task, done=task.done + ((x.a.p, way),))
    x.effects.append(("place", tid, x.a.p, way))
    x.touched.append(tid)


def said(t: State, x: Ctx, kind: str, **kw):
    """What was said: a message (H2 on), or evidence of its own kind (H2 off)."""
    f = new_fact(t, "message" if t.cfg.H2 else kind, x.a.p, x.party, x.rev, **kw)
    x.effects.append(("fact", f.fid, f.kind))
    return f


@verb("send")
def v_send(t: State, x: Ctx):
    a, to, sender = x.a, x.a.arg("to"), x.party
    about, deadline = a.arg("about"), a.arg("by", t.time + 20)
    if isinstance(to, tuple):
        from .waiting import wide_send
        return wide_send(t, x)
    if to.partition("/")[0] not in t.decls:
        return "refuse", "no-such-seat"
    extra = {}
    if t.cfg.H2:
        m = said(t, x, "message", to=to, about=about, audience=frozenset({sender, to}))
        extra["msg"] = m.fid
    else:
        extra["words"] = a.arg("words", "w")
    if a.arg("ask"):
        extra.update(dict(a.arg("ask")))
    role = t.decls[to.partition("/")[0]]
    if a.arg("assign"):
        # an assignment, by an authority; under `assigns: at-once` it is taken on at admission
        if sender not in role.removable:
            return "refuse", "power"
        if role.assigns == "at-once":
            extra.update(taken_on=True, on_by="assign")
    task = open_task(t, x.rev, to, sender, a.p, deadline, about=about,
                     places=a.arg("takers", None if a.arg("ask") else 1), **extra)
    x.effects.append(("task", task.tid, "opened"))
    if "send_two_tasks" in t.cfg.mutate:
        x.effects.append(("task", open_task(t, x.rev, to, sender, a.p, deadline).tid, "opened"))
    # a message about a task, to its sender, from the seat it was sent to: the seat takes it on
    if about and about[0] == "task":
        parent = t.tasks.get(about[1])
        if parent and parent.ending is None and parent.sender == to and (
                custody_for(t, x, parent) is not None):
            take_on(t, parent.tid, "message")
            parent = t.tasks[parent.tid]
            t.tasks[parent.tid] = replace(
                parent, questions=parent.questions + (task.tid,),
                paused_at=t.time if parent.paused_at is None else parent.paused_at)
    x.detail = ("task", task.tid)
    return ("ok",)


@verb("promise")
def v_promise(t: State, x: Ctx):
    """A task its speaker has taken on from the start."""
    a = x.a
    task = open_task(t, x.rev, x.party, a.arg("to"), a.p, a.arg("by", t.time + 20),
                     taken_on=True, on_by="promise",
                     **({"msg": said(t, x, "message", to=a.arg("to")).fid} if t.cfg.H2
                        else {"words": a.arg("words", "w")}))
    custody_for(t, x, task)
    x.effects.append(("task", task.tid, "opened"))
    x.detail = ("task", task.tid)
    return ("ok",)


@verb("post")
def v_post(t: State, x: Ctx):
    f = said(t, x, "post", audience=frozenset(x.a.arg("audience", ())) | {x.party},
             about=x.a.arg("about"))
    if "message_debt" in t.cfg.mutate:
        t.facts[f.fid] = replace(f, extra=(("owed", True),))
    x.detail = ("fact", f.fid)
    return ("ok",)


def _task(t: State, x: Ctx):
    task = t.tasks.get(x.a.arg("task"))
    if task is not None and x.a.gen is not None and x.a.gen != task_gen(t, task):
        return None, "stale"
    return task, None if task is not None else "no-such-task"


@verb("attend")
def v_attend(t: State, x: Ctx):
    """A turn showed the task and ran to its end: the runtime completes it by attention."""
    task, why = _task(t, x)
    if why:
        return "refuse", why
    if task.ending is not None or task.taken_on:
        return "refuse", "closed" if task.ending is not None else "taken-on"
    h = custody_for(t, x, task)
    if h is None:
        return "refuse", "custody"
    finish(t, x, task.tid, h, "attention")
    return ("ok",)


@verb("answer")
def v_answer(t: State, x: Ctx):
    task, why = _task(t, x)
    if why:
        return "refuse", why
    p, kind = x.a.p, x.a.arg("kind", "yes")
    asked = task.expected is not None and p in task.expected
    if task.ending is not None:
        if not asked:
            return "refuse", "closed"
        # after the close an answer is recorded as late and counts for nothing
        f = said(t, x, "answer", to=task.sender, about=("task", task.tid), extra=(("late", True),))
        if "count_late" in t.cfg.mutate:
            t.tasks[task.tid] = replace(task, answers=task.answers + ((p, kind, f.fid),))
        x.detail = ("late", f.fid)
        return ("ok",)
    before = [i for i, (who, _, _) in enumerate(task.answers) if who == p]
    if before and "count_twice" not in t.cfg.mutate:
        # a later answer replaces the earlier one until the close
        f = said(t, x, "answer", to=task.sender, about=("task", task.tid))
        answers = list(task.answers)
        answers[before[0]] = (p, kind, f.fid)
        t.tasks[task.tid] = replace(t.tasks[task.tid], answers=tuple(answers))
        x.touched.append(task.tid)
        x.detail = ("replaced", f.fid)
        return ("ok",)
    h = custody_for(t, x, task)
    if h is None and not before:
        return "refuse", "custody"
    f = said(t, x, "answer", to=task.sender, about=("task", task.tid))
    task = t.tasks[task.tid]
    t.tasks[task.tid] = replace(task, answers=task.answers + ((p, kind, f.fid),))
    if h is not None:
        finish(t, x, task.tid, h, "answer")
    x.detail = ("answer", f.fid)
    return ("ok",)


@verb("report")
def v_report(t: State, x: Ctx):
    task, why = _task(t, x)
    if why or task.ending is not None:
        return "refuse", why or "closed"
    h = custody_for(t, x, task)
    if h is None:
        return "refuse", "custody"
    f = new_fact(t, "report", x.a.p, x.party, x.rev, to=task.sender, about=("task", task.tid))
    x.effects.append(("fact", f.fid, "report"))
    if x.a.arg("final"):
        finish(t, x, task.tid, h, "report")
    else:
        take_on(t, task.tid, "report")
    return ("ok",)


@verb("refuse")
def v_refuse(t: State, x: Ctx):
    task, why = _task(t, x)
    if why or task.ending is not None:
        return "refuse", why or "closed"
    h = custody_for(t, x, task)
    if h is None:
        return "refuse", "custody"
    finish(t, x, task.tid, h, "refused:" + x.a.arg("reason", "declined"))
    return ("ok",)


@verb("cancel")
def v_cancel(t: State, x: Ctx):
    """By the party it is owed to, or a party with the power. Work done is not undone."""
    task, why = _task(t, x)
    if why:
        return "refuse", why
    if task.ending is not None and "end_twice" not in t.cfg.mutate:
        return "refuse", "closed"
    if x.party not in (task.sender, OWNER):
        return "refuse", "power"
    x.effects += close_task(t, task.tid, "canceled", None, t.time)
    return ("ok",)


@verb("amend")
def v_amend(t: State, x: Ctx):
    """By the party it is owed to. At once when it asks less: a later deadline, or one
    more member of the expected set until the close. Asking more is an offer: not modelled."""
    task, why = _task(t, x)
    if why or task.ending is not None:
        return "refuse", why or "closed"
    if x.party != task.sender:
        return "refuse", "power"
    add, by = x.a.arg("add"), x.a.arg("by")
    if by is not None and by < task.deadline:
        return "refuse", "asks-more"
    expected = task.expected
    if add:
        if expected is None:
            return "refuse", "no-expected-set"
        expected = expected | frozenset(add)
        t.decls[tdecl(task.tid)] = replace(t.decls[tdecl(task.tid)], eligible=expected)
    t.tasks[task.tid] = replace(task, expected=expected, gen=task.gen + 1,
                                deadline=by if by is not None else task.deadline)
    x.effects.append(("task", task.tid, "amended"))
    x.touched.append(task.tid)
    return ("ok",)
