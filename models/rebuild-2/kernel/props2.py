# SPDX-License-Identifier: Apache-2.0
"""§11 for stage 2: P1 (custody, one copy), P2, P4, P6, P8 (expiry), P11, P12, P16, and the
bounded forms of L1 and L3."""
from __future__ import annotations

from . import tasks as K
from .props import prop
from .state import PLANE, State
from .step import Courier, Outage, Tick, step


def core(t) -> tuple:
    return (t.ending, t.gen, t.custodian, t.taken_on, t.deadline, tuple(t.joined), t.aside, t.done_by)


@prop("P1")
def one_copy(prev, event, s):
    seen = {}
    for t in K.T(s).values():
        for p in {t.custodian[0] if t.custodian else None, t.done_by} - {None}:
            if (t.msg, t.address, p) in seen:
                return f"{p} holds or completed copies {seen[(t.msg, t.address, p)]} and {t.tid} of one message"
            seen[(t.msg, t.address, p)] = t.tid


@prop("P2")
def nothing_lost(prev, event, s):
    for t in K.T(s).values():
        if t.ending is None and t.custodian is not None:
            if t.source not in s.holds or s.holds[t.source].ended is not None:
                return f"open task {t.tid} is with a custodian whose hold has ended"
        if t.ending is not None and t.ends != 1:
            return f"task {t.tid} is not open and has {t.ends} endings"


@prop("P4")
def endings(prev, event, s):
    for tid, t in K.T(s).items():
        if t.ends > 1:
            return f"task {tid} ended {t.ends} times"
        before = K.T(prev).get(tid)
        if prev.gen == s.gen and before is not None and before.ending is not None and core(before) != core(t):
            return f"closed task {tid} changed"


@prop("P6")
def closing(prev, event, s):
    for sid, st in s.x.get("sets", {}).items():
        if st["line"] is None:
            continue
        if st["closes"] > 1:
            return f"set {sid} closed {st['closes']} times"
        if len(st["counted"]) != len(set(st["counted"])):
            return f"set {sid} counted a principal twice"
        before = prev.x.get("sets", {}).get(sid)
        if prev.gen == s.gen and before and before["closed"] and (before["counted"], before["answers"]) != (st["counted"], st["answers"]):
            return f"set {sid} counted something after its close"
        told = [ref for (kind, ref, _) in s.x.get("heads", {}).get(st["owed_to"], []) if kind == "ending"]
        if [r for r in told if r in st["copies"]]:
            return f"under a line the sender of set {sid} was told a copy's ending"
        if len([r for r in told if isinstance(r, tuple) and r[1] == sid]) != st["closes"]:
            return f"the sender of set {sid} was not told exactly one ending"


@prop("P8")
def expiry(prev, event, s):
    for t in K.T(s).values():
        if t.ending and t.ending[0] == "expired" and t.address != PLANE and t.ending[2] < t.deadline:
            return f"task {t.tid} expired at {t.ending[2]}, before its deadline {t.deadline}"
    for sid, st in s.x.get("sets", {}).items():
        if st["line"] == "none" and st["closed"] and st["closed"][0] == "expired" and st["closed"][2] < st["deadline"]:
            return f"set {sid} under `none` ended at {st['closed'][2]}, before its deadline {st['deadline']}"


@prop("P11")
def no_debt_without_an_act(prev, event, s):
    for t in K.T(s).values():
        before = K.T(prev).get(t.tid)
        if t.taken_on is None or (before is not None and before.taken_on == t.taken_on and prev.gen == s.gen):
            continue  # only a task that became `working` in this step needs its cause shown
        acts = [e for e in s.entries if e.outcome == "admitted" and e.author[0] != PLANE
                and t.tid in (dict(e.declared).get("task"), dict(e.declared).get("about"))]
        at_seat = not K.is_agent(s, t.address)
        cause = {"act": [e for e in acts if (e.author[2] or e.author[1]) == t.address
                         and (e.act in ("send", "report") or at_seat)],
                 "promise": [e for e in s.entries if e.act == "promise" and (e.author[2] or e.author[1]) == t.address],
                 "assign": [e for e in acts if e.act == "assign"]}[t.taken_on]
        if not cause:
            return f"task {t.tid} is working and no agent acted on it for the seat"


@prop("P12")
def one_record(prev, event, s):
    tasks, msgs = K.T(s), K.M(s)
    for mid in list(msgs)[len(K.M(prev)) if prev.gen == s.gen else 0:]:
        if {"custodian", "position", "deadline", "ending"} & set(msgs[mid]):
            return f"message {mid} has a field of a task"
    for t in list(tasks.values())[len(K.T(prev)) if prev.gen == s.gen else 0:]:
        m, about = msgs[t.msg], tasks.get(msgs[t.msg]["about"])
        if m["kind"] != "send" or about is None or about.tid == t.tid:
            continue
        open_then = about.ending is None or about.end_rev >= m["rev"]
        if open_then and m["author"][1] in (about.address, about.owed_to):
            return f"a send about open task {about.tid} by one of its parties opened task {t.tid}"


@prop("P16")
def joining(prev, event, s):
    heads = s.x.get("heads", {})
    for mid, m in K.M(s).items():
        t = K.T(s).get(m["joined"])
        if t is None or t.ending is not None:
            continue
        other = t.owed_to if m["author"][1] == t.address else t.address
        served = any(kind == "joined" and ref == mid for (kind, ref, _) in heads.get(other, []))
        if not served and mid not in K.brief(s, t.address)["open"].get(t.tid, []):
            return f"joined message {mid} was not served to {other} and is in no brief"


def liveness(s: State, far: int = 100_000) -> list[str]:
    """L1 and L3, bounded: let time pass and the courier run until nothing more is due."""
    for ev in (Outage(False), Tick(s.time + far), Courier(), Courier(), Courier()):
        s = step(s, ev)
    out, heads = [], s.x.get("heads", {})
    for t in K.T(s).values():
        st = s.x["sets"][t.in_set] if t.in_set is not None else None
        ref = ("set", st["sid"]) + st["closed"][:2] if st and st["line"] and st["closed"] else t.tid
        if t.ending is None:
            out.append(f"L1: task {t.tid} never ends")
        elif not any(kind == "ending" and r == ref for (kind, r, _) in heads.get(t.owed_to, [])):
            out.append(f"L1: the ending of task {t.tid} was not served to {t.owed_to}")
    out += [f"L2: gated act {key} neither passed nor expired" for key, g in s.x.get("gated", {}).items()
            if g["gen"] == s.gen and g["status"] == "waiting"]
    from .sets import met
    out += [f"L3: set {sid} met its line and did not close" for sid, st in s.x.get("sets", {}).items()
            if st["line"] and not st["closed"] and met(s, st)]
    return out
