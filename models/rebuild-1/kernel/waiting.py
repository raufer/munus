# SPDX-License-Identifier: Apache-2.0
"""Waiting, witnessing and the wider revoke (§5, §6, §10).

A gated act is an entry that is not in effect. When its condition holds the
courier lets it pass, and at the pass the plane reads again (C2).
"""
from __future__ import annotations

from dataclasses import replace

from . import holding as H
from .admit import OWNER, Ctx, admit, verb
from .courier import DO, DUE
from .ledger import digest_of
from .serving import serve
from .state import State
from .tasks import custodies, new_fact, open_task, tdecl


def rule_gate(s: State, a) -> tuple | None:
    """A rule that makes an act wait: sends by one seat need the owner's record."""
    if s.cfg.gate_sends_by and a.verb == "send" and s.cfg.gate_sends_by in (a.as_seat, a.cap):
        return ("record",)
    return None


def cond_holds(s: State, rev: int) -> bool:
    a, waits, expires, state = s.gated[rev]
    kind = waits[0]
    if kind == "plan":
        return state == "applied"
    if kind == "not_before":
        return s.time >= waits[1]
    if kind == "record":
        return any(f.kind == "record" and f.about == ("gated", rev) and f.counts and f.live
                   for f in s.facts.values())
    if kind == "free":
        d = s.decls.get(waits[1])
        return d is not None and H.room(s, d, waits[2], a.arg("units", 1))
    return False


def _due(s: State):
    for rev, (a, waits, expires, state) in s.gated.items():
        if state in ("waiting", "applied"):
            late = s.time > expires
            if late and "pass_late" not in s.cfg.mutate:
                yield ("void", rev)
            elif cond_holds(s, rev):
                yield ("pass", rev)
        elif state == "passed" and "pass_twice" in s.cfg.mutate:
            yield ("pass", rev)
    for key, fan in s.handed.items():
        if key[0] == "fan":
            for seat in fan[0]:
                yield ("open", key[1], seat)


def _end(s: State, rev: int, why: str) -> list:
    a, waits, expires, _ = s.gated[rev]
    s.gated[rev] = (a, waits, expires, "ended")
    if a.as_seat:
        serve(s, a.as_seat, ("gated-ended", rev, why))     # its author is told
    return [("gated", rev, why)]


def _do_pass(s: State, r):
    rev = r[1]
    a, waits, expires, state = s.gated[rev]
    if state == "passed" and "pass_twice" not in s.cfg.mutate:
        return None
    out = admit(s, a, passing=rev)
    if out[0] == "refused":
        return _end(s, rev, out[1]), None, "void"     # it ends, and its author is told
    s.gated[rev] = (a, waits, expires, "passed")
    return "self"


def _do_void(s: State, r):
    if s.gated[r[1]][3] not in ("waiting", "applied"):
        return None
    return _end(s, r[1], "expired"), s.gated[r[1]][2]


def _do_open(s: State, r):
    """One step of a wide send: one task for one seat of the selection."""
    _, rev, seat = r
    fan = s.handed.get(("fan", rev))
    if fan is None or seat not in fan[0]:
        return None
    seats, msg, sender, by, deadline, words = fan
    extra = {"msg": msg} if s.cfg.H2 else {"words": words}
    task = open_task(s, s.rev + 1, seat, sender, by, deadline, **extra)
    left = tuple(x for x in seats if x != seat)
    if left:
        s.handed[("fan", rev)] = (left,) + fan[1:]
    else:
        del s.handed[("fan", rev)]
    return [("task", task.tid, "opened")], None


DUE.append(_due)
DO.update({"pass": _do_pass, "void": _do_void, "open": _do_open})
from .admit import RULE_GATES  # noqa: E402
RULE_GATES.append(rule_gate)


def wide_send(t: State, x: Ctx):
    """A send to each seat of a selection: frozen by digest, planned and then applied."""
    a = x.a
    if x.passing is None:
        return "refuse", "plan-first"
    sel = new_fact(t, "selection", a.p, x.party, x.rev, extra=(("seats", a.arg("to")),))
    x.effects.append(("fact", sel.fid, "selection"))
    msg = None
    if t.cfg.H2:
        m = new_fact(t, "message", a.p, x.party, x.rev,
                     audience=frozenset(a.arg("to")) | {x.party})
        x.effects.append(("fact", m.fid, "message"))
        msg = m.fid
    t.handed[("fan", x.passing)] = (a.arg("to"), msg, x.party, a.p,
                                   a.arg("by", t.time + 20), a.arg("words", "w"))
    return ("ok",)


@verb("apply")
def v_apply(t: State, x: Ctx):
    """The author's own ``--apply`` of the digest it planned."""
    for rev, (a, waits, expires, state) in t.gated.items():
        if a.p == x.a.p and waits[0] == "plan" and state == "waiting" \
                and digest_of(a) == x.a.arg("digest"):
            t.gated[rev] = (a, waits, expires, "applied")
            x.effects.append(("gated", rev, "applied"))
            x.after.append(("pass", rev))      # acts that wait on one another pass in one step
            return ("ok",)
    return "refuse", "no-plan"


def performers(t: State, tid: int) -> set:
    """Everyone who held custody of the task or supplied evidence about it."""
    who = {h.by for h in custodies(t, tid, live_only=False)}
    who |= {f.by for f in t.facts.values()
            if f.about == ("task", tid) and f.kind in ("report", "answer", "message")}
    return who


def last_seat(t: State, tid: int) -> str | None:
    """C8 off: the seat that acted at the last step."""
    done = [h for h in custodies(t, tid, live_only=False) if h.ended and h.ended[0] == "done"]
    if not done:
        return None
    src = t.holds.get(done[-1].sources[0]) if done[-1].sources else None
    return f"{src.decl}/{src.key}" if src else None


@verb("witness")
def v_witness(t: State, x: Ctx):
    """A record. `distinct_from`: the witness is never the performer (§6)."""
    about = x.a.arg("about")
    if about[0] == "task":
        if about[1] not in t.tasks:
            return "refuse", "no-such-task"
        if t.cfg.C8:
            same = x.a.p in performers(t, about[1])
        else:
            same = x.party == last_seat(t, about[1])
        x.touched.append(about[1])
    else:
        g = t.gated.get(about[1])
        if g is None or x.party != OWNER:
            return "refuse", "power"
        same = g[0].p == x.a.p
    if same:
        return "refuse", "distinct"
    f = new_fact(t, "record", x.a.p, x.party, x.rev, about=about)
    x.effects.append(("fact", f.fid, "record"))
    return ("ok",)


@verb("grant")
def v_grant(t: State, x: Ctx):
    """Lets another seat read a fact. By the fact's author, or the owner."""
    f = t.facts.get(x.a.arg("on"))
    if f is None or x.party not in (f.seat, OWNER):
        return "refuse", "power"
    g = new_fact(t, "grant", x.a.p, x.party, x.rev, to=x.a.arg("to"), about=("fact", f.fid))
    x.effects.append(("fact", g.fid, "grant"))
    x.detail = ("fact", g.fid)
    return ("ok",)


def revoke_more(t: State, x: Ctx):
    """`revoke` of a grant, of a gated act, or of a principal since a revision (§10)."""
    a = x.a
    if a.arg("grant") is not None:
        g = t.facts.get(a.arg("grant"))
        if g is None or g.kind != "grant" or x.party not in (g.seat, OWNER):
            return "refuse", "power"
        t.facts[g.fid] = replace(g, live=False)
        x.effects.append(("fact", g.fid, "revoked"))
        return ("ok",)
    if a.arg("gated") is not None:
        g = t.gated.get(a.arg("gated"))
        if g is None or g[3] not in ("waiting", "applied") or (
                x.party != OWNER and g[0].p != a.p):
            return "refuse", "power"
        x.effects += _end(t, a.arg("gated"), "revoked")
        return ("ok",)
    if a.arg("principal") is not None:
        if x.party != OWNER:
            return "refuse", "power"
        who, since = a.arg("principal"), a.arg("since", 0)
        for h in list(t.holds.values()):
            if h.by == who and h.ended is None:
                H.end(t, h, "revoked", t.time)     # what it had in hand returns
                x.effects.append(("hold", h.hid, "revoked"))
        for rev, g in list(t.gated.items()):
            if g[0].p == who and g[3] in ("waiting", "applied"):
                x.effects += _end(t, rev, "revoked")
        for f in list(t.facts.values()):
            if f.by == who and (f.kind == "grant" or (f.kind == "record" and f.rev >= since)):
                t.facts[f.fid] = replace(f, live=False, counts=False)
        for tid, task in list(t.tasks.items()):
            if task.ending is None and task.expected and who in task.expected:
                # dropped from open counts as missing
                t.tasks[tid] = replace(task, expected=task.expected - {who},
                                       answers=tuple(x_ for x_ in task.answers if x_[0] != who))
                x.touched.append(tid)
        return ("ok",)
    return "refuse", "nothing-named"


def void_stale(t: State, x: Ctx) -> None:
    """E6 fix: `distinct_from` holds both ways. A record stops counting in the step in
    which its witness takes custody of the thing or supplies evidence about it."""
    if not t.cfg.fix_distinct_later:
        return
    for f in list(t.facts.values()):
        if f.kind == "record" and f.counts and f.about[0] == "task" \
                and f.by in performers(t, f.about[1]):
            t.facts[f.fid] = replace(f, counts=False)
            x.effects.append(("fact", f.fid, "void"))
