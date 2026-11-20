# SPDX-License-Identifier: Apache-2.0
"""§5 a gated act and its pass; §6 clauses: layers, rollout, confidential and judged clauses."""
from __future__ import annotations

from . import holds as H
from .acts_holds import power
from .admit import GATE, HANDLERS, JUDGES, handler
from .ledger import react
from .state import State
from .step import REACTORS

HOLDS: dict = {}  # condition kind -> fn(s, gated, waits) -> bool


def G(s: State) -> dict:
    return s.x.setdefault("gated", {})


def store(s: State, a, e, verdict) -> None:
    """The entry says what it waits for and when it expires (§5)."""
    G(s)[e.rev] = {"key": e.rev, "act": a, "waits": verdict[1], "expires": verdict[2], "status": "waiting",
                   "passes": 0, "stamp": e.author[3], "epoch": s.x.get("epoch", 0), "made": s.time, "gen": s.gen}


GATE.append(store)


def by_author(s: State, a, args, chain, verdict):
    """`--not-before <time>` and `--plan`: the author itself asks to wait (§5)."""
    if verdict[0] != "ok" or s.x.get("passing") is not None:
        return verdict
    if args.get("not_before") is not None and s.time < args["not_before"]:
        return ("gate", ("time", args["not_before"]), args.get("expires", args["not_before"] + 50))
    if args.get("plan"):
        return ("gate", ("apply",), args.get("expires", s.time + 50))
    return verdict


def clauses(s: State, a, args, chain, verdict):
    """§8.1 step 5: the norms that match. A30: refuse over gate over log, whatever the layer."""
    if verdict[0] == "refuse":
        return verdict
    for name, c in sorted(s.x.get("clauses", {}).items(), key=lambda kv: kv[1]["layer"]):
        if c["on"] not in (a.kind, "*") or not matches(c, args) or c.get("suspended"):
            continue
        if c["rollout"] == "log" or c["effect"] == "log":  # a clause in `log` stops nothing
            s.x.setdefault("breaches", []).append((name, a.principal, a.id))
            continue
        if c["effect"] == "refuse":
            if c["confidential"]:  # shown that it exists and that it refused, never what it says
                return ("refuse", "confidential", name, "", ())
            return ("refuse", "rule", name, c.get("fix", "see the clause"), ())
        if c["judged"] and s.x.get("passing") is None and verdict[0] == "ok":
            verdict = ("gate", ("judged", name), s.time + c["wait"])
        elif not c["judged"] and s.x.get("passing") is None and verdict[0] == "ok":
            verdict = ("gate", ("clause", name), s.time + c.get("wait", 50))
    return verdict


def matches(c: dict, args: dict) -> bool:
    """§6.2: a condition reads the fields of the act (here: one field compared with one value)."""
    if c["cond"] is None:
        return True
    field, op, value = c["cond"]
    got = args.get(field)
    return got is not None and {"gt": got > value, "eq": got == value, "lt": got < value}[op]


JUDGES.extend([by_author, clauses])


def holds_now(s: State, g: dict) -> bool:
    kind = g["waits"][0]
    if kind == "time":
        return s.time >= g["waits"][1]
    if kind == "apply":
        return g.get("applied", False)
    if kind == "place":
        role, region = g["waits"][1], g["waits"][2]
        hi = s.roles[role].hi
        return hi is None or H.peak(s, role, region) + dict(g["act"].declared).get("units", 1) <= hi
    return HOLDS[kind](s, g, g["waits"]) if kind in HOLDS else False


def passing(s: State) -> None:
    """§5, §8.2: let a gated act pass. At the pass the plane reads again the state the act names,
    the capacity at the generation it named, and every measure. If one fails, the act ends."""
    for key in sorted(G(s)):
        g = G(s)[key]
        if g["gen"] != s.gen or (g["status"] != "waiting" and not (s.sw.bug("pass_twice") and g["status"] == "passed")):
            continue
        a = g["act"]
        if s.time >= g["expires"] and not s.sw.bug("pass_after_expiry"):
            if g["waits"][0] in SILENCE and SILENCE[g["waits"][0]](s, g):
                continue
            react(s, "gate_expired", f"{key}", (("gated", key),), (), g["expires"])
            g["status"] = "expired"
            s.notices.append((a.principal, ("gate_expired", key)))
            continue
        if not holds_now(s, g) and not s.sw.bug("pass_no_condition"):
            continue
        chain = H.chain(s, a.principal, a.seat, a.capacity)
        live = chain is not None and tuple((h.hid, h.gen) for h in chain) == g["stamp"]
        s.x["passing"] = key
        verdict = HANDLERS[a.kind](s, a, dict(a.declared), chain or []) if live or s.sw.bug("pass_unchecked") else ("refuse", "hold_ended")
        for judge in JUDGES:
            verdict = judge(s, a, dict(a.declared), chain or [], verdict) if verdict[0] != "refuse" else verdict
        s.x["passing"] = None
        if verdict[0] != "ok":  # it ends, and its author is told
            react(s, "gate_failed", f"{key}", (("gated", key), ("why", verdict[1])), (), s.time)
            g["status"] = "failed"
            s.notices.append((a.principal, ("gate_failed", key, verdict[1])))
            continue
        e = react(s, "pass", f"{key}:{g['passes']}", (("gated", key),), (), s.time)
        g["status"], g["passes"], g["passed_at"], g["held"] = "passed", g["passes"] + 1, s.time, holds_now(s, g)
        g["authority"] = live
        verdict[1](s, e)


SILENCE: dict = {}  # condition kind -> what the end of the wait does instead of expiring (§6.4 rule 3)
REACTORS.insert(0, passing)


@handler("apply")
def apply_plan(s: State, a, args: dict, chain: list):
    """`apply` confirms a plan of its author's own, by the same digest (§5, §7)."""
    mine = [g for g in G(s).values() if g["status"] == "waiting" and g["waits"] == ("apply",)
            and (g["act"].principal, g["act"].seat, g["act"].id) == (a.principal, a.seat, args.get("of"))]
    if not mine:
        return ("refuse", "no_plan", "§5", "name a plan of your own", ())
    return ("ok", lambda s, e: (mine[0].update(applied=True), passing(s), [])[2])


@handler("rule")
def rule(s: State, a, args: dict, chain: list):
    from .records import declare_error
    if not power(s, chain, "rule"):
        return ("refuse", "no_power", "§6.1", "only the owner writes a charter", ())
    bad = declare_error(s, args)
    if bad:
        return ("refuse", bad, "§6", "see the four rules of §6.4 and §6.5", ())

    def change(s: State, e):
        from .records import declare
        s.x["epoch"] = s.x.get("epoch", 0) + 1  # every change to a rule starts a new epoch
        declare(s, args)
        return []
    return ("ok", change)
