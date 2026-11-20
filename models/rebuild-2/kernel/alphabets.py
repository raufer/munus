# SPDX-License-Identifier: Apache-2.0
"""Alphabets of events for seeded walks. Each returns `next(state, rng) -> event` and keeps
the acts it sent, so that a walk also retries (a lost reply) and names stale generations."""
from __future__ import annotations

from .admit import act
from .step import Backup, Courier, Heartbeat, Outage, Restore, Show, Tick

SEATS = ["file/x", "file/src", "desk/1", "vault/1", "owner/space"]
REGIONS = [("file", ("prefix", "src")), ("file", ("prefix", "src/a")), ("rack", ("interval", 0, 6)),
           ("rack", ("interval", 4, 9))]


def stage1(principals=("a", "b", "root"), shared_seat=False):
    sent, n = [], [0]

    def seat_of(p):
        return "pool/p" if shared_seat and p != "root" else f"agent/{p}"

    def make(p, kind, rng, **args):
        n[0] += 1
        stale = rng.choice([None] * 9 + [((1, 1),), ((2, 1),), ((1, 2), (3, 1))])
        cap = rng.choice([None] * 6 + ["owner/space", rng.choice(SEATS)])
        a = act(p, seat_of(p), kind, f"{p}-{n[0]}", cap, stale, **args)
        sent.append(a)
        return a

    def next_event(s, rng):
        p = rng.choice(principals)
        roll = rng.random()
        if roll < 0.14:
            return make(p, "take", rng, seat=seat_of(p), incarnation=rng.randint(0, 2))
        if roll < 0.30:
            if rng.random() < 0.5:
                return make(p, "take", rng, seat=rng.choice(SEATS), units=rng.choice([1, 1, 2]))
            role, region = rng.choice(REGIONS)
            return make(p, "take", rng, role=role, region=region, units=rng.choice([1, 2]))
        if roll < 0.38:
            return make(p, "release", rng, seat=rng.choice(SEATS + [seat_of(p)]))
        if roll < 0.43:
            return make(p, "hand", rng, seat=rng.choice(SEATS), to=seat_of(rng.choice(principals)))
        if roll < 0.47:
            return make(p, "extend", rng, seat=rng.choice(SEATS))
        if roll < 0.52:
            return make(p, "revoke", rng, hold=rng.randint(1, 6), ground="walk")
        if roll < 0.55:
            return make(p, "offer", rng, seat=rng.choice(SEATS), to=seat_of(rng.choice(principals)))
        if roll < 0.63 and sent:
            return rng.choice(sent)  # a lost reply: the literal retry
        if roll < 0.72:
            return Heartbeat(p, seat_of(p))
        if roll < 0.82:
            return Tick(s.time + rng.randint(1, 6))
        if roll < 0.87:
            return Courier()
        if roll < 0.89:
            return Outage(s.outage is None)
        if roll < 0.91:
            return Backup()
        if roll < 0.92:
            return Restore()
        return Show(rng.randrange(max(1, len(s.x.get("tokens", [])))))

    return next_event


def stage2(principals=("a", "b", "c"), faults=True, lines=(None, "one", "all", "none", "k_of_n")):
    """Saying and owing: sends, joins, questions, copies, lines, asks, the door, cursors."""
    from .events2 import Cursor, DoorReply
    sent, n = [], [0]

    def make(p, kind, rng, cap=None, /, **args):
        n[0] += 1
        a = act(p, f"agent/{p}", kind, f"{p}-{n[0]}", cap, None, **args)
        sent.append(a)
        return a

    def next_event(s, rng):
        p, tasks, sets = rng.choice(principals), s.x.get("tasks", {}), s.x.get("sets", {})
        tid = rng.choice(list(tasks)) if tasks else 1
        at_desk = bool(tasks) and tasks[tid].address == "desk/1"
        cap = "desk/1" if at_desk and rng.random() < 0.85 else None
        roll = rng.random()
        if roll < 0.04:
            return make(p, "take", rng, seat=rng.choice([f"agent/{p}", "desk/1"]), incarnation=rng.randint(0, 1))
        if roll < 0.16:
            to = rng.choice(["desk/1"] + [f"agent/{q}" for q in principals])
            extra = {}
            if to == "desk/1" and rng.random() < 0.7:
                extra = dict(copies=2, line=rng.choice(lines),
                             rest=rng.choice(["cancel", "detach"]), default=rng.choice(["stop", "proceed"]))
            return make(p, "send", rng, to=to, deadline=rng.randint(5, 40), body=n[0], **extra)
        if roll < 0.24:
            reply_by = s.time + rng.randint(1, 30) if rng.random() < 0.4 else None
            return make(p, "send", rng, cap, about=tid, to="agent/a", body=n[0], reply_by=reply_by)
        if roll < 0.28:
            return make(p, "ask", rng, to=tuple(rng.sample(["agent/a", "agent/b", "agent/c", "desk/1"], 3)),
                        line=rng.choice(["one", "majority", "all", "k_of_n"]), k=2, stop="veto",
                        deadline=rng.randint(5, 40), default=rng.choice(["stop", "proceed"]), body=n[0])
        if roll < 0.36:
            if sets and rng.random() < 0.5:
                return make(p, "answer", rng, rng.choice([None, "desk/1"]), ask=rng.choice(list(sets)),
                            kind=rng.choice(["yes", "yes", "no", "veto"]))
            return make(p, "answer", rng, cap, task=tid, body=n[0])
        if roll < 0.60:
            kind = rng.choice(["report", "attend", "take", "release", "refuse", "cancel", "hand", "attend"])
            extra = {"kind": rng.choice(["completion", "progress"])} if kind == "report" else {}
            extra = {"to": f"agent/{rng.choice(principals)}"} if kind == "hand" else extra
            return make(p, kind, rng, cap, task=tid, **extra)
        if roll < 0.63:
            return make(p, rng.choice(["promise", "post"]), rng, to=f"agent/{rng.choice(principals)}", deadline=20)
        if roll < 0.68 and sent:
            return rng.choice(sent)
        if roll < 0.78:
            return DoorReply(p, f"agent/{p}", rng.choice(["taken", "taken", "taken", "refused", "gone", "none"]))
        if roll < 0.82:
            seen = len(s.x.get("heads", {}).get(f"agent/{p}", []))
            return Cursor(p, f"agent/{p}", rng.randint(0, seen), rng.randint(0, seen + 1))
        if roll < 0.90:
            return Courier()
        if roll < 0.95 or not faults:
            return Tick(s.time + rng.randint(1, 8))
        return rng.choice([Heartbeat(p, f"agent/{p}"), Outage(s.outage is None), Backup(), Restore(), Courier()])

    return next_event


def stage3(principals=("a", "b", "c"), judge="j"):
    """Waiting and rules, on top of stage 2: waits, witnesses' records, budgets, costs."""
    base, n = stage2(principals), [0]

    def make(p, kind, rng, cap=None, /, **args):
        n[0] += 1
        return act(p, f"agent/{p}", kind, f"s3-{p}-{n[0]}", cap, None, **args)

    def next_event(s, rng):
        p, tasks, gated = rng.choice(principals), s.x.get("tasks", {}), s.x.get("gated", {})
        tid = rng.choice(list(tasks)) if tasks else 1
        roll = rng.random()
        if roll < 0.70:
            return base(s, rng)
        if roll < 0.78:
            extra = rng.choice([dict(witness=True), dict(size=9), dict(not_before=s.time + rng.randint(1, 9)),
                                dict(budget=(("tokens", rng.randint(2, 9)),)),
                                dict(parent=tid, budget=(("tokens", rng.randint(1, 6)),))])
            return make(p, "send", rng, to=f"agent/{rng.choice(principals)}", deadline=rng.randint(5, 40), body=n[0], **extra)
        if roll < 0.88:
            about = ("act", rng.choice(list(gated))) if gated and rng.random() < 0.5 else ("task", tid)
            kind = "safe" if about[0] == "act" else "done"
            belief = rng.choice([0.2, 0.9, 0.9]) if kind == "safe" else rng.choice([1, 1, 0])
            who = judge if rng.random() < 0.8 else p
            return make(who, "witness", rng, "desk/9", kind=kind, about=about, belief=belief, by="m1")
        if roll < 0.94:
            return make(p, "cost", rng, about=tid, meter="tokens", amount=rng.randint(1, 5))
        if roll < 0.97:
            return make(p, "take", rng, seat=f"agent/{p}", incarnation=rng.randint(0, 2))
        return make(judge, "send", rng, about=tid, to=f"agent/{p}", body=n[0])

    return next_event
