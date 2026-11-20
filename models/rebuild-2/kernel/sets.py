# SPDX-License-Identifier: Apache-2.0
"""§4.7 to more than one: copies, a line and how a set closes, and an ask."""
from __future__ import annotations

from . import tasks as K
from .admit import handler
from .ledger import react
from .state import PLANE, State

LINES = ("one", "k_of_n", "majority", "all", "none")


def open_set(s: State, mid: int, owed_to: str, sender: str, deadline: int, args: dict, expected=None) -> int:
    sets = s.x.setdefault("sets", {})
    sid = len(sets) + 1
    sets[sid] = {"sid": sid, "msg": mid, "line": args.get("line"), "k": args.get("k", 1), "copies": [],
                 "expected": list(expected) if expected is not None else None, "answers": {}, "late": [],
                 "counts": args.get("counts", "yes"), "stop": args.get("stop"), "stop_n": args.get("stop_n", 1),
                 "default": args.get("default", "stop"), "rest": args.get("rest", "cancel"),
                 "quorum": args.get("quorum", 1), "deadline": deadline, "closed": None, "closes": 0,
                 "counted": [], "task": None, "owed_to": owed_to}
    if args.get("line") is not None:  # with a line the plane holds one more task for the set
        tid = len(K.T(s)) + 1
        K.T(s)[tid] = K.Task(tid, mid, PLANE, owed_to, sender, s.time, deadline, in_set=sid)
        sets[sid]["task"] = tid
    return sid


def counted(s: State, st: dict) -> list:
    """Who counts towards the line: each principal at most once (§4.7, §6.3)."""
    if st["expected"] is None:
        done = [K.T(s)[tid].done_by for tid in st["copies"]
                if K.T(s)[tid].ending and K.T(s)[tid].ending[0] == "completed"]  # A18: every completion
    else:
        done = [p for (p, kind, _) in st["answers"].values() if kind == st["counts"]]
    return done if s.sw.bug("count_twice") else sorted(set(done), key=done.index)


def met(s: State, st: dict) -> bool:
    n = len(st["copies"]) if st["expected"] is None else len(st["expected"])
    c, line = len(counted(s, st)), st["line"]
    return {"one": c >= 1, "k_of_n": c >= st["k"], "majority": 2 * c > n, "all": n > 0 and c >= n,
            "none": False}[line]


def settle(s: State, st: dict) -> None:
    """Close the set once: when the line is crossed; when its stop kind reaches its number; or
    at the deadline, or as soon as every copy has ended with the line unmet."""
    if st["line"] is None or (st["closed"] is not None and not s.sw.bug("close_twice")):
        return
    stops = [p for (p, kind, _) in st["answers"].values() if kind == st["stop"]]
    ended = st["expected"] is None and all(K.T(s)[tid].ending for tid in st["copies"])
    if st["line"] == "none" and s.sw.fix("none_runs_to_deadline"):
        ended = False  # E4: `none` "closes on no number, so that the set runs to its deadline"
    if met(s, st):
        close(s, st, "completed", "met")
    elif st["stop"] is not None and len(set(stops)) >= st["stop_n"]:
        close(s, st, "completed", "stopped")  # its default does not apply
    elif s.time >= st["deadline"] or ended:
        default = st["default"]
        if default == "proceed" and st["expected"] is not None and shown(s, st) < st["quorum"]:
            default = "stop"  # where `proceed` does not apply, the default is `stop`
        close(s, st, "expired", default)


def shown(s: State, st: dict) -> int:
    """How many of the expected set were shown the question (their shown cursor passed it)."""
    n = 0
    for seat in st["expected"]:
        head = s.x.get("heads", {}).get(seat, [])
        at = next((i for i, (kind, ref, _) in enumerate(head) if kind == "ask" and ref == st["sid"]), None)
        seen = max([c[1] for (p, cs), c in s.x.get("cursors", {}).items() if cs == seat] + [0])
        n += at is not None and seen > at
    return n


def close(s: State, st: dict, way: str, tally: str) -> None:
    react(s, "close", f"{st['sid']}:{st['closes']}", (("set", st["sid"]), ("way", way), ("tally", tally)), (), s.time)
    st["closed"], st["closes"] = (way, tally, s.time), st["closes"] + 1
    st["counted"] = counted(s, st)  # nothing counts after the close
    K.serve(s, st["owed_to"], "ending", ("set", st["sid"], way, tally))  # one ending, with its tally
    task = K.T(s)[st["task"]]
    task.ending, task.ends, task.gen = (way, tally, s.time), task.ends + 1, task.gen + 1
    task.end_rev = (s.gen, s.rev)
    for tid in st["copies"]:
        t = K.T(s)[tid]
        if t.ending is None and st["rest"] == "cancel":
            K.end_task(s, t, "canceled", "set closed")
        elif t.ending is None and s.sw.fix("detach_deadline"):
            t.deadline = st["deadline"]  # E3: a detached copy has no deadline of its own


def on_task_end(s: State, t) -> None:
    if t.in_set is not None and t.address != PLANE:
        settle(s, s.x["sets"][t.in_set])


K.TASK_END.append(on_task_end)


@handler("ask")
def ask(s: State, a, args: dict, chain: list):
    """`ask`: no copies and a line. Every member is told, any member may answer, a rule closes it."""
    from .acts_say import message, party
    expected = tuple(args["to"])
    if args.get("line") not in LINES:
        return ("refuse", "no_line", "§4.7", "an ask names a closing rule", LINES)

    def apply(s: State, e):
        mid = message(s, a, e, args)
        sid = open_set(s, mid, party(a), a.principal, s.time + args.get("deadline", 100), args, expected)
        for seat in expected:
            K.serve(s, seat, "ask", sid)
        return [(("set", sid), 1)]
    return ("ok", apply)


def answer_ask(s: State, a, args: dict, chain: list):
    from .acts_say import message, party
    st = s.x.get("sets", {}).get(args["ask"])
    if st is None or st["expected"] is None:
        return ("refuse", "no_such_ask", "§4.7", "name an open ask", tuple(s.x.get("sets", {})))
    if party(a) not in st["expected"]:
        return ("refuse", "not_expected", "§4.7", "only the expected set answers", tuple(st["expected"]))

    def apply(s: State, e):
        mid = message(s, a, e, args)
        if st["closed"] is not None and not s.sw.bug("count_late"):
            st["late"].append(mid)  # after the close: recorded as late, counts for nothing
            return []
        st["answers"][party(a)] = (a.principal, args.get("kind", "yes"), mid)  # a later one replaces
        settle(s, st)
        return [(("set", st["sid"]), 1)]
    return ("ok", apply)
