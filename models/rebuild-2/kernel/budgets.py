# SPDX-License-Identifier: Apache-2.0
"""§1.5 meters and budgets; §6.6 names and candidates on a miss; §6.7 two of the default guards."""
from __future__ import annotations

from . import tasks as K
from .acts_say import SENT, party, side
from .admit import JUDGES, handler
from .rules import G, HOLDS
from .state import State


def canon(name) -> str:
    return "".join(ch for ch in str(name).lower() if ch.isalnum())


def distance(a: str, b: str) -> int:
    row = list(range(len(b) + 1))
    for i, ca in enumerate(a, 1):
        row, last = [i] + [0] * len(b), row
        for j, cb in enumerate(b, 1):
            row[j] = min(last[j] + 1, row[j - 1] + 1, last[j - 1] + (ca != cb))
    return row[-1]


def nearest(name, names, visible=None) -> tuple:
    """§8.1: the nearest valid values, by canonical form and edit distance, with no model, and
    only among what the reader may see. The plane proposes, and never picks."""
    seen = [n for n in names if visible is None or n in visible]
    near = sorted((distance(canon(name), canon(n)), str(n)) for n in seen)
    return tuple(n for d, n in near if d <= 2)[:3]


def children(s: State, tid: int) -> list:
    return [k for k, p in s.x.get("parent", {}).items() if p == tid]


def spent(s: State, tid: int, meter: str) -> int:
    """What is used: the costs recorded against it, and against the tasks under it that have ended."""
    own = sum(n for (t, m, n, _) in s.x.get("costs", []) if t == tid and m == meter)
    return own + sum(spent(s, k, meter) for k in children(s, tid) if K.T(s)[k].ending is not None)


def left(s: State, tid: int, meter: str) -> int:
    """§1.5: what it has left is the budget less what is allotted and what is used."""
    given = sum(dict(s.x["budgets"].get(k, ())).get(meter, 0) for k in children(s, tid) if K.T(s)[k].ending is None)
    return dict(s.x.get("budgets", {}).get(tid, ())).get(meter, 0) - given - spent(s, tid, meter)


def unattended(s: State, address: str, sender: str | None = None) -> int:
    """A27: `unattended` is not defined. Here: open at the address and not taken on."""
    return len([t for t in K.T(s).values() if t.address == address and t.ending is None
                and t.taken_on is None and (sender is None or t.sender == sender)])


def peers(s: State, seat: str) -> set:
    """Guards count principals: whoever attends the seat, or the seats that hold it."""
    if K.is_agent(s, seat):
        return set(K.holders(s, seat))
    return {p for agent in K.holders(s, seat) for p in K.holders(s, agent)}


def guards(s: State, a, args, chain, verdict):
    if a.kind != "send" or verdict[0] != "ok":
        return verdict
    t = K.T(s).get(args.get("about"))
    joined, passing = side(s, a, t) is not None, s.x.get("passing")
    epoch = G(s)[passing]["epoch"] if passing is not None else s.x.get("epoch", 0)
    for field, (kind, since) in s.x.get("required", {}).items():
        if kind == args.get("mkind") and field not in args and epoch >= since:
            return ("refuse", "missing_field", "§6.6", f"state {field}", ())  # judged by its own epoch
    to = (t.owed_to if party(a) == t.address else t.address,) if joined else (
        args["to"] if isinstance(args["to"], tuple) else (args["to"],))
    window, now = s.x.get("pair_window", 24), s.time
    for q in {p for seat in to for p in peers(s, seat)} - {a.principal}:
        pair = frozenset({a.principal, q})
        used = len([1 for (at, who) in s.x.get("exchanges", []) if who == pair and now - at < window])
        if used >= s.x.get("pair_limit", 20) and not s.sw.bug("no_pair_budget"):
            return ("refuse", "pair_budget", "§6.7", "wait: exchanges between two principals are bounded", ())
    if joined or passing is not None:
        return verdict  # nothing on a reply path is gated by the cap (§9 clause 8)
    parent = K.T(s).get(args.get("parent"))
    if args.get("parent") is not None and (parent is None or party(a) != parent.address):
        return ("refuse", "not_your_parent", "§10", "the parent is the task the turn was shown", ())
    for meter, amount in args.get("budget", ()):
        if args.get("parent") is not None and amount > left(s, args["parent"], meter) and not s.sw.bug("overspend"):
            return ("refuse", "over_budget", "§1.5", "a child is never given more than its parent has left", ())
    for seat in to:
        over = unattended(s, seat) >= s.x.get("cap", 20) or unattended(s, seat, a.principal) >= s.x.get("share", 20)
        if over and not s.sw.bug("no_cap"):
            return ("gate", ("cap", seat), s.time + args.get("deadline", 100))  # past the cap, new tasks are gated
    return verdict


JUDGES.append(guards)
HOLDS["cap"] = lambda s, g, waits: unattended(s, waits[1]) < s.x.get("cap", 20) and \
    unattended(s, waits[1], g["act"].principal) < s.x.get("share", 20)


def on_send(s: State, a, args: dict, made: list, joined) -> None:
    """Measures are brought up to date in the step of the entry that changes them (§1.4)."""
    to = [joined.owed_to if party(a) == joined.address else joined.address] if joined else [t.address for t in made]
    for q in {p for seat in to for p in peers(s, seat)} - {a.principal}:
        s.x.setdefault("exchanges", []).append((s.time, frozenset({a.principal, q})))
    for t in made:
        if args.get("budget"):
            s.x.setdefault("budgets", {})[t.tid] = tuple(args["budget"])
        if args.get("parent") is not None:
            s.x.setdefault("parent", {})[t.tid] = args["parent"]
        if args.get("witness"):
            s.x.setdefault("needs_witness", set()).add(t.tid)


SENT.append(on_send)


@handler("cost")
def cost(s: State, a, args: dict, chain: list):
    """§1.5: a cost is an amount on a meter, written as a record by a party that the meter names."""
    meter, tid, amount = args.get("meter"), args.get("about"), args.get("amount", 0)
    meters = {"money": None, "tokens": None, **s.x.get("meters", {})}
    if meter not in meters:
        return ("refuse", "undeclared", "§6.6", "declare the meter", nearest(meter, meters))
    if meters[meter] is not None and party(a) not in meters[meter]:
        return ("refuse", "not_named_by_meter", "§1.5", "only a party the meter names records usage", ())
    if tid not in K.T(s):
        return ("refuse", "no_such_task", "§8.1", "name a task", tuple(K.T(s))[-3:])
    if s.sw.fix("cost_capped") and tid in s.x.get("budgets", {}) and amount > left(s, tid, meter):
        return ("refuse", "over_budget", "§1.5", "a cost above what the task has left", ())
    return ("ok", lambda s, e: (s.x.setdefault("costs", []).append((tid, meter, amount, a.principal)), [])[1])
