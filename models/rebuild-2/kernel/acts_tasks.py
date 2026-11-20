# SPDX-License-Identifier: Apache-2.0
"""§4.4, §4.5 and §7: the acts on a task by its holder, by the party it is owed to, by an authority."""
from __future__ import annotations

from . import tasks as K
from .acts_holds import power
from .acts_say import land, land_error, message, open_task, party
from .admit import HANDLERS, handler
from .sets import answer_ask
from .state import PLANE, State


def on_task(kind: str, own: bool = True):
    """Register a handler for an act that names a task. `own`: the author acts for the address,
    and the act lands its take (§8.4 rule 3). Acts on a hold keep their stage 1 handler."""
    before = HANDLERS.get(kind)

    def register(fn):
        def judge(s: State, a, args: dict, chain: list):
            if "task" not in args:
                if kind == "answer" and "ask" in args:
                    return answer_ask(s, a, args, chain)
                return before(s, a, args, chain) if before else ("refuse", "no_task", "§7", "name a task", ())
            t = K.T(s).get(args["task"])
            if t is None:
                return ("refuse", "no_such_task", "§8.1", "name a task", tuple(K.T(s)))
            if own:
                if party(a) != t.address and party(a) not in t.offered:
                    return ("refuse", "not_the_address", "§4.5", "only the seat addressed", ())
                if t.ending is None:
                    bad = land_error(s, a, t, chain)
                    if bad:
                        return bad
            return fn(s, a, args, chain, t)
        HANDLERS[kind] = judge
        return fn
    return register


def ok(change):
    def apply(s: State, e):
        t = change(s, e)
        return [(("task", t.tid), t.gen)] if t is not None else []
    return ("ok", apply)


@on_task("take")
def take_task(s, a, args, chain, t):
    if t.ending is not None:
        return ("refuse", "closed", "§4.5", "a closed task never changes", ())
    return ok(lambda s, e: (land(s, a, t, chain), t)[1])


@on_task("answer")
def answer(s, a, args, chain, t):
    def change(s, e):
        mid = message(s, a, e, args, joined=t.tid)
        if t.ending is None:
            t.joined.append(mid)
            K.serve(s, t.owed_to, "joined", mid)
            land(s, a, t, chain)
        K.end_task(s, t, "completed", "answer", a.principal)  # after the ending: evidence only
        return t
    return ok(change)


@on_task("report")
def report(s, a, args, chain, t):
    def change(s, e):
        s.x.setdefault("reports", []).append((a.principal, party(a), t.tid, args.get("kind"), (s.gen, e.rev)))
        if t.ending is None:
            land(s, a, t, chain, on=args.get("kind") != "completion")  # a report on it takes it on
        if args.get("kind") == "completion":
            K.end_task(s, t, "completed", "report", a.principal)
        return t
    return ok(change)


@on_task("attend")
def attend(s, a, args, chain, t):
    if t.ending is not None:
        return ("refuse", "closed", "§4.5", "a closed task never changes", ())
    if t.taken_on is not None and not s.sw.bug("attend_working"):
        return ("refuse", "taken_on", "§4.4", "attention no longer completes it", ())
    return ok(lambda s, e: (land(s, a, t, chain), K.end_task(s, t, "completed", "attention", a.principal), t)[2])


@on_task("refuse")
def refuse_task(s, a, args, chain, t):
    if t.ending is not None:
        return ("refuse", "closed", "§4.5", "a closed task never changes", ())
    reason = args.get("reason", "declined")
    if reason not in ("declined", "failed", "gone", "silence"):  # A20: silence is no listed class
        return ("refuse", "no_such_reason", "§4.5", "one class of reason", ("declined", "failed", "gone"))
    if not K.is_agent(s, t.address) and (t.custodian is None or t.custodian[0] != a.principal):
        return ("refuse", "not_taken", "§4.5", "only a holder that has taken it may refuse it", ())
    return ok(lambda s, e: (K.end_task(s, t, "refused", reason, a.principal), t)[1])


@on_task("release")
def give_back(s, a, args, chain, t):
    if t.ending is not None or t.custodian is None or t.custodian[0] != a.principal:
        return ("refuse", "not_custodian", "§4.4", "only its custodian gives it back", ())

    def change(s, e):
        t.custodian, t.source, t.gen = None, None, t.gen + 1  # back to the seat, in the plane's hands
        return t
    return ok(change)


@on_task("hand")
def hand_task(s, a, args, chain, t):
    if t.ending is not None or t.custodian is None or t.custodian[0] != a.principal:
        return ("refuse", "not_custodian", "§3.3 rule 1", "only its custodian hands it", ())
    return ok(lambda s, e: (t.offered.add(args["to"]), K.serve(s, args["to"], "offer", t.tid), t)[2])


@on_task("cancel", own=False)
def cancel(s, a, args, chain, t):
    if party(a) != t.owed_to and not power(s, chain, "cancel"):
        return ("refuse", "not_owed", "§4.5", "the party it is owed to, or a party with the power", ())
    if t.ending is not None:
        return ("refuse", "closed", "§4.5", "a closed task never changes", ())
    if t.address == PLANE:  # §4.7: the root: a cancel acts on every copy
        from .sets import close
        st = s.x["sets"][t.in_set]
        return ok(lambda s, e: (st.update(rest="cancel"), close(s, st, "canceled", "by the sender"), t)[2])
    return ok(lambda s, e: (K.end_task(s, t, "canceled", args.get("ground", "by the sender")), t)[1])


@on_task("assign", own=False)
def assign(s, a, args, chain, t):
    if not power(s, chain, "assign") or t.ending is not None:
        return ("refuse", "no_power", "§2", "name a seat that carries assign", ())

    def change(s, e):
        t.offered.add(args["to"])  # what makes the named party eligible to take it (§3.3 rule 1)
        K.serve(s, args["to"], "offer", t.tid)
        if s.roles[chain[-1].role].assigns == "at-once" and t.taken_on is None:
            t.taken_on, t.gen = "assign", t.gen + 1  # A35: the duty binds at once, custody on take
        return t
    return ok(change)


@handler("promise")
def promise(s, a, args, chain):
    def apply(s: State, e):
        mid = message(s, a, e, args)
        t = open_task(s, mid, party(a), args["to"], a.principal, s.time + args.get("deadline", 100))
        t.custodian, t.source, t.taken_on = (a.principal, a.seat), chain[-1].hid, "promise"
        return [(("task", t.tid), t.gen)]
    return ("ok", apply)


@handler("post")
def post(s, a, args, chain):
    return ("ok", lambda s, e: (K.serve(s, args["to"], "post", message(s, a, e, args)), [])[1])
