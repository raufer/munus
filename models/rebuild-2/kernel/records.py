# SPDX-License-Identifier: Apache-2.0
"""§6.3 distinct parties, §6.4 judged records and their four rules, §6.5, §6.6 declarations."""
from __future__ import annotations

from . import tasks as K
from .acts_holds import power
from .admit import JUDGES, handler
from .ledger import react
from .rules import G, HOLDS, SILENCE, passing
from .state import State


def involved(s: State, thing) -> set:
    """§6.3: everyone who held custody of the thing or supplied evidence about it. A22: the
    message that opened a task is not evidence about it; a witness's own records are not either."""
    if thing[0] == "act":
        g = G(s).get(thing[1])
        return {g["act"].principal} if g else set()
    tid = thing[1]
    said = {m["author"][0] for m in K.M(s).values() if m["joined"] == tid or (m["about"] == tid and m["kind"] == "send")}
    waiting = {g["act"].principal for g in G(s).values() if g["waits"] == ("witness", tid)}  # §6.4: not the act's author
    return said | waiting | {r[0] for r in s.x.get("reports", []) if r[2] == tid} | s.x.get("held", {}).get(tid, set())


def counting(s: State, thing, kind=None, accepts=None) -> dict | None:
    """The record that counts for a thing now, if any. A person's record with a reason settles it."""
    best = None
    for r in s.x.get("records", []):
        if r["about"] != thing or r["void"] or (kind and r["kind"] != kind):
            continue
        if r["principal"] in involved(s, thing) and not s.sw.bug("witness_is_performer"):
            continue  # judged both ways: it stops counting in the step its witness does either
        if r["settles"]:
            return r if r["belief"] == 1 else None
        floor = 1 if accepts is None else dict(accepts).get(r["by"])
        if floor is not None and r["belief"] >= floor:
            best = r
    return best


def declare_error(s: State, args: dict) -> str | None:
    what, kinds, cl = args.get("what"), s.x.get("kinds", {}), s.x.get("clauses", {})
    if what == "clause":
        if args.get("confidential") and (args.get("effect", "refuse") != "refuse" or args.get("judged")):
            return "confidential_only_refuses"  # it must not gate, sanction or count against a party
        if args.get("effect") == "gate" and args.get("reads") and not args.get("binds"):
            return "unbound_field"  # a field that a gate reads must state what binds it to the content
        if args.get("judged"):
            kind = kinds.get(args["judged"])
            if kind is None or not kind["judged"]:
                return "undeclared_kind"
            if {side for (_, side) in kind["planted"]} != {"holds", "not"}:
                return "no_planted_cases"
            if args.get("effect") not in ("gate", "log") and not s.sw.bug("judged_refuses"):
                return "judged_only_narrows"  # rule 1
            if args.get("rollout", "log") != "log":
                return "judged_starts_in_log"  # rule 2
            if not args.get("accepts"):
                return "no_accepts"
            if args.get("on") == "take" and s.sw.fix("judged_never_gates_take"):
                return "judged_never_gates_take"  # E9: so that no hold begins by a judged record (P17)
    if what == "rollout":
        c = cl.get(args.get("name"))
        if c is None:
            return "no_such_clause"
        if args.get("to") == "enforce" and c["judged"] and not s.sw.bug("enforce_uncalibrated"):
            for answerer, floor in c["accepts"]:  # each planted case on the expected side of each floor
                for over, side in kinds[c["judged"]]["planted"]:
                    hit = [r for r in s.x.get("records", []) if r["by"] == answerer and r["over"] == over
                           and (r["belief"] >= floor) == (side == "holds")]
                    if not hit:
                        return "not_calibrated"
    if what == "measure" and args.get("group_by") in s.x.get("required", {}) and not args.get("absent"):
        return "absence_unstated"  # §6.6: it must say how it treats the field's absence
    if what == "field" and args.get("kind") not in kinds:
        return "undeclared_kind"
    return None


def declare(s: State, args: dict) -> None:
    what = args["what"]
    if what == "kind":
        s.x.setdefault("kinds", {})[args["name"]] = {"judged": bool(args.get("judged")), "planted": args.get("planted", ())}
    elif what == "clause":
        s.x.setdefault("clauses", {})[args["name"]] = {
            "on": args.get("on", "*"), "effect": args.get("effect", "refuse"), "cond": args.get("cond"),
            "layer": args.get("layer", 1), "confidential": bool(args.get("confidential")),
            "judged": args.get("judged"), "accepts": args.get("accepts", ()), "wait": args.get("wait", 60),
            "on_silence": args.get("on_silence", "stop"), "epoch": s.x["epoch"], "fix": args.get("fix", "see the clause"),
            "rollout": args.get("rollout", "log" if args.get("judged") else "enforce")}
    elif what == "rollout":
        s.x["clauses"][args["name"]]["rollout"] = args["to"]
    elif what == "field":  # a kind may gain a required field at a new epoch
        s.x.setdefault("required", {})[args["field"]] = (args["kind"], s.x["epoch"])
        s.x.setdefault("unread", set()).add(args["field"]) if not args.get("readers") else None
    elif what == "meter":
        s.x.setdefault("meters", {})[args["name"]] = set(args.get("parties", ()))


@handler("witness")
def witness(s: State, a, args: dict, chain: list):
    kind = s.x.get("kinds", {}).get(args.get("kind"))
    settles = bool(args.get("reason")) and power(s, chain, "settle")
    if not power(s, chain, "witness") and not settles:
        return ("refuse", "no_power", "§12 witness", "name a seat with the power to witness", ())
    if kind is None:
        from .budgets import nearest
        return ("refuse", "undeclared", "§6.6", "declare the kind", nearest(args.get("kind"), s.x.get("kinds", {})))
    belief, thing = args.get("belief", 1), tuple(args["about"])
    if belief not in (0, 1) and not kind["judged"]:
        return ("refuse", "belief_needs_a_judged_kind", "§6.4", "state 0 or 1", ())
    if a.principal in involved(s, thing) and not s.sw.bug("witness_is_performer"):
        return ("refuse", "not_distinct", "§6.3", "the witness is never the performer", ())

    def change(s: State, e):
        s.x.setdefault("records", []).append({
            "principal": a.principal, "kind": args["kind"], "about": thing, "over": args.get("over"),
            "belief": belief, "by": args.get("by", a.principal), "rev": (s.gen, e.rev), "void": False,
            "settles": settles})
        passing(s)  # the gate's condition is the record: what waited on it passes in this step
        return []
    return ("ok", change)


def judged_holds(s: State, g: dict, waits) -> bool:
    c = s.x["clauses"][waits[1]]
    if g.get("proceed") or (s.sw.bug("belief_from_signal") and s.signals.get(("belief", g["key"]), 0) >= 0.5):
        return True
    r = counting(s, ("act", g["key"]), c["judged"], c["accepts"])
    g["used"] = r["rev"] if r else None
    return r is not None


def judged_silence(s: State, g: dict) -> bool:
    """§6.4 rule 3: when the wait ends with no record, the plane applies `on_silence`, as its own entry."""
    c = s.x["clauses"][g["waits"][1]]
    if any(r["about"] == ("act", g["key"]) for r in s.x.get("records", [])) or c["on_silence"] == "stop":
        return False  # A23: a record below the floor is not silence; the act ends with its wait
    if c["on_silence"] == "escalate" and g.get("escalated"):
        return False  # A24: after it "waits once more", the act ends
    react(s, "on_silence", f"{g['key']}:{c['on_silence']}", (("gated", g["key"]),), (), g["expires"])
    if c["on_silence"] == "escalate":
        g["escalated"], g["expires"] = True, g["expires"] + c["wait"]
        s.notices.append((s.roles.get("judge").vacant if "judge" in s.roles else "owner", ("unjudged", g["key"])))
    else:  # proceed: the act passes, and a breach `unjudged` is recorded
        g["proceed"], g["expires"] = True, 10**9
        s.x.setdefault("breaches", []).append((g["waits"][1], "unjudged", g["key"]))
    return True


HOLDS["judged"], SILENCE["judged"] = judged_holds, judged_silence
HOLDS["clause"] = lambda s, g, waits: s.x["clauses"][waits[1]]["rollout"] != "enforce"
HOLDS["witness"] = lambda s, g, waits: (g.update(used=(counting(s, ("task", waits[1])) or {}).get("rev")), counting(s, ("task", waits[1])) is not None)[1]


def needs_witness(s: State, a, args, chain, verdict):
    """§4.5: where a rule requires a witness, a completion is gated, and the task reads `unverified`."""
    done = a.kind in ("answer", "attend") or (a.kind == "report" and args.get("kind") == "completion")
    tid = args.get("task")
    if verdict[0] != "ok" or not done or tid not in s.x.get("needs_witness", set()) or s.x.get("passing") is not None:
        return verdict
    t = K.T(s)[tid]
    if t.ending is not None or counting(s, ("task", tid)) is not None:
        return verdict
    return ("gate", ("witness", tid), (t.deadline or s.time) + s.x.get("grace", 0) + 1)


JUDGES.append(needs_witness)


def stays_out(s: State, a, args, chain, verdict):
    """Fix `witness_stays_out` (E6): evidence about a closed task from the principal whose
    record let it close is refused, so that P13 and P4 both hold."""
    tid = args.get("about") if a.kind == "send" else args.get("task") if a.kind == "report" else None
    t = K.T(s).get(tid)
    if verdict[0] != "ok" or not s.sw.fix("witness_stays_out") or t is None or t.ending is None:
        return verdict
    used = {g.get("used") for g in G(s).values() if g["status"] == "passed" and g["waits"] == ("witness", tid)}
    if any(r["rev"] in used and r["principal"] == a.principal for r in s.x.get("records", [])):
        return ("refuse", "witness_stays_out", "§6.3", "its record let the task close", ())
    return verdict


JUDGES.append(stays_out)
