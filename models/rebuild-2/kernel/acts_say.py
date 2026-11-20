# SPDX-License-Identifier: Apache-2.0
"""§4.1 to §4.3 saying: send (which opens a copy at each address, or joins), promise, post."""
from __future__ import annotations

from . import tasks as K
from .admit import handler
from .state import State

OPENED: list = []  # stage 3 adds budgets and guards on a new task
SENT: list = []  # stage 3: (s, act, args, tasks made, task joined) after a send


def party(a) -> str:
    """The party an act is made as: the capacity it named, or else the agent's seat."""
    return a.capacity or a.seat


def side(s: State, a, t) -> str | None:
    """§4.3: which of the task's two parties the author is, if either."""
    if t is None or t.ending is not None or s.sw.bug("join_opens"):
        return None
    if party(a) == t.address:
        return "address"
    return "sender" if party(a) == t.owed_to else None


def message(s: State, a, e, args: dict, joined=None) -> int:
    mid = len(K.M(s)) + 1
    K.M(s)[mid] = {"author": (a.principal, party(a)), "to": args.get("to"), "about": args.get("about"),
                   "joined": joined, "kind": e.act, "rev": (s.gen, e.rev), "time": s.time,
                   "body": args.get("body")}  # content: the plane never reads it
    return mid


def open_task(s: State, mid: int, address: str, owed_to: str, sender: str, deadline, set_id=None) -> K.Task:
    tid = len(K.T(s)) + 1
    t = K.T(s)[tid] = K.Task(tid, mid, address, owed_to, sender, s.time, deadline, in_set=set_id)
    K.serve(s, address, "task", tid)  # it waits at the seat; the courier hands it at a door
    for hook in OPENED:
        hook(s, t)
    return t


def land_error(s: State, a, t, chain) -> tuple | None:
    """§3.3 rule 1, §8.4 rule 3: may this act land a take of the task? A9: at an agent's seat
    only after the plane handed it at this door; at any other seat, a holder was told."""
    if t.custodian is not None and t.custodian[0] == a.principal:
        return None
    offered = party(a) in t.offered  # by its custodian's hand, or an assign under a power
    if t.custodian is not None and not offered:
        return ("refuse", "held_by_another", "§3.3 rule 2", "a task has one custodian", ())
    if t.aside:
        return ("refuse", "set_aside", "§4.5", "the plane took it back", ())
    at_door = K.is_agent(s, t.address) and a.seat == t.address and ("door", a.principal) in t.offered
    told = not K.is_agent(s, t.address) and a.capacity == t.address
    if not (at_door or told or offered):
        return ("refuse", "not_handed", "§3.3 rule 1", "wait for the hand", ())
    twin = [o for o in K.T(s).values() if o.msg == t.msg and o.address == t.address and o.tid != t.tid
            and ((o.custodian and o.custodian[0] == a.principal) or o.done_by == a.principal)]
    if twin and not s.sw.bug("two_copies"):  # A17: holds, or has completed
        return ("refuse", "one_copy", "§4.7", "one principal takes one copy", ())
    return None


def land(s: State, a, t, chain, on: bool = False) -> None:
    """The take moves custody and lays no duty (§4.4), except at a seat that parties hold."""
    if t.custodian is None or t.custodian[0] != a.principal:
        t.custodian, t.source, t.gen = (a.principal, a.seat), chain[-1].hid, t.gen + 1
        t.miles.setdefault("taken", s.time)
        s.x.setdefault("held", {}).setdefault(t.tid, set()).add(a.principal)  # for `distinct_from`
        s.x.setdefault("outstanding", {}).pop(chain[0].hid, None)
        on = on or not K.is_agent(s, t.address) or s.sw.bug("take_is_debt")
    if on and t.taken_on is None:
        t.taken_on, t.gen = "act", t.gen + 1  # the seat owes only by its own act


@handler("send")
def send(s: State, a, args: dict, chain: list):
    t = K.T(s).get(args.get("about"))
    who = side(s, a, t)
    if who == "address":
        bad = land_error(s, a, t, chain)
        if bad:
            return bad
    if who is not None:
        def join(s: State, e):
            mid = message(s, a, e, args, joined=t.tid)
            if s.sw.bug("drop_joined") and t.custodian is None:
                return []
            t.joined.append(mid)
            if who == "address":
                land(s, a, t, chain, on=True)  # a message about it takes it on
                if args.get("reply_by") is not None:  # a question: the task's own clock stops
                    t.question = (t.question[0] if t.question else s.time, args["reply_by"])
            elif t.question is not None:  # the sender's next message: the clock runs again
                resume(s, t, s.time)
            K.serve(s, t.owed_to if who == "address" else t.address, "joined", mid)
            for hook in SENT:
                hook(s, a, args, [], t)
            return [(("task", t.tid), t.gen)]
        return ("ok", join)
    if args.get("about") is not None and t is None:  # a miss carries the nearest valid values
        return ("refuse", "no_such_task", "§8.1", "name a task that exists", tuple(K.T(s))[-3:])
    if "to" not in args:
        return ("refuse", "no_address", "§4.1", "a message is said to a party", ())
    to = args["to"] if isinstance(args["to"], tuple) else (args["to"],)
    missing = [seat for seat in to if seat.partition("/")[0] not in s.roles]
    if missing:
        return ("refuse", "no_such_address", "§6.6", "name a declared seat", tuple(sorted(s.roles)))
    copies, line = args.get("copies", 1), args.get("line")
    places = [s.roles[seat.partition("/")[0]].hi for seat in to]
    if copies > 1 and any(hi is not None and copies > hi for hi in places):
        return ("refuse", "more_copies_than_places", "§4.7", "ask for fewer copies", ())
    if line is not None and copies * len(to) < 2:
        return ("refuse", "line_over_one", "§4.7", "a line needs more than one copy", ())

    def apply(s: State, e):
        from .sets import open_set
        mid = message(s, a, e, args)
        deadline = s.time + args.get("deadline", s.x.get("default_deadline", 100))
        sid = open_set(s, mid, party(a), a.principal, deadline, args) if line is not None or copies * len(to) > 1 else None
        made = [open_task(s, mid, seat, party(a), a.principal, None if line is not None else deadline, sid)
                for seat in to for _ in range(copies)]
        if sid is not None:
            s.x["sets"][sid]["copies"] = [t.tid for t in made]
        for hook in SENT:
            hook(s, a, args, made, None)
        return [(("task", t.tid), 1) for t in made]
    return ("ok", apply)


def resume(s: State, t, now: int) -> None:
    """§4.3, §5: the deadline did not run while the question was open."""
    asked = t.question[0]
    if t.deadline is not None:
        t.deadline += now - asked
    t.paused, t.question, t.gen = t.paused + now - asked, None, t.gen + 1
