# SPDX-License-Identifier: Apache-2.0
"""§11 for stage 3: P3 at the pass, P5, P13, P17, P18, P19. L2 is in `props2.liveness`."""
from __future__ import annotations

from . import tasks as K
from .admit import Act
from .budgets import children, spent
from .props import prop
from .records import involved
from .rules import G
from .step import step


@prop("P3")
def authority_at_the_pass(prev, event, s):
    for key, g in G(s).items():
        if g["status"] == "passed" and not g.get("authority", True):
            return f"gated act {key} passed and its chain of holds was not live"


@prop("P5")
def waiting(prev, event, s):
    for key, g in G(s).items():
        if g["passes"] > 1:
            return f"gated act {key} took effect {g['passes']} times"
        if g["status"] == "passed" and not g.get("held", True):
            return f"gated act {key} passed while its condition did not hold"
        if g["status"] == "passed" and g["passed_at"] >= g["expires"]:
            return f"gated act {key} passed at {g['passed_at']}, after it expired at {g['expires']}"


@prop("P13")
def distinct(prev, event, s):
    records = {r["rev"]: r for r in s.x.get("records", [])}
    for key, g in G(s).items():
        r = records.get(g.get("used"))
        if g["status"] != "passed" or r is None or g["waits"][0] not in ("witness", "judged"):
            continue
        thing = ("task", g["waits"][1]) if g["waits"][0] == "witness" else ("act", key)
        if r["principal"] in involved(s, thing):
            return (f"the record of {r['principal']} counted for {thing}, and {r['principal']} "
                    "held custody of it or supplied evidence about it")


@prop("P17")
def narrowing(prev, event, s):
    judged = [n for n, c in prev.x.get("clauses", {}).items() if c["judged"]]
    if not isinstance(event, Act) or not judged or s.reply.get("outcome") != "refused":
        return None
    if s.reply.get("code") in ("id_reused",) or prev.outage is not None:
        return None
    without = prev.clone()
    for name in judged:
        del without.x["clauses"][name]
    outcome = step(without, event).reply.get("outcome")
    if outcome in ("admitted", "gated"):
        return f"{event.kind} is {outcome} without the judged clauses and refused with them"


@prop("P18")
def verdicts_are_inputs(prev, event, s):
    for key, g in G(s).items():
        if g["status"] != "passed" or g["waits"][0] != "judged" or g.get("proceed"):
            continue
        entry = [e for e in s.entries if (e.gen, e.rev) == g.get("used") and e.act == "witness"]
        if not entry or "belief" not in dict(entry[0].declared):
            return f"gated act {key} passed on a belief that is in no earlier entry"


@prop("P19")
def budgets(prev, event, s):
    for tid, budget in s.x.get("budgets", {}).items():
        for meter, amount in budget:
            given = sum(dict(s.x["budgets"].get(k, ())).get(meter, 0) for k in children(s, tid)
                        if K.T(s)[k].ending is None)
            used = spent(s, tid, meter)
            # the text: `left` is the budget less what is allotted and what is used (§1.5)
            left = amount - used if s.sw.fix("p19_budget_less_used") else amount - given - used
            if given > left:
                return f"task {tid}: its open children were given {given} {meter}, and it has {left} left"
