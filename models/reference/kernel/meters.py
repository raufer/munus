# SPDX-License-Identifier: Apache-2.0
"""Meters, costs and budgets (specification §1.5). On each meter a budget only narrows.

Two meters are built in, `money` and `tokens`. Any other is a declared name. Nothing here converts
one meter into another: a rate would be the owner's declaration, and the model has none.
"""
from .guards import exact, shown
from .tasks import send as _send
from .world import OWNER, PLANE

BUILT_IN = ("money", "tokens")


def records(w, principal):
    """Whether a meter names `principal` as its recorder, who may record a cost on every task (§1.5), and so sees it
    (§8.3)."""
    return any(principal in d["recorders"] for d in _m(w)["declared"].values())


def _m(w):
    if not hasattr(w, "meters"):
        w.meters = dict(declared={k: dict(unit=k, recorders=set()) for k in BUILT_IN}, budgets={}, costs=[], overruns=set())
    return w.meters


def declare_meter(w, by, name, unit, recorders):
    """An adopter's own measure of cost: a unit, and who may record usage against it."""
    w = w.clone()
    if name in BUILT_IN:
        w.refuse("built_in", name=name)
    _m(w)["declared"][name] = dict(unit=unit, recorders=set(recorders))
    w.entry(by, ("rule", "meter", name))
    return w


def name_recorders(w, by, meter, recorders):
    """Who may record against a built-in meter is the space's to say."""
    w = w.clone()
    _m(w)["declared"][meter]["recorders"] = set(recorders)
    w.entry(by, ("rule", "meter", meter))
    return w


def _amounts(w, key):
    m = _m(w)
    return m["budgets"][key]["amounts"] if key in m["budgets"] else {}


def _children(w, key, meter=None):
    """The budgets drawn on this one: on a meter, those whose source on it is this budget."""
    return [c for c, b in _m(w)["budgets"].items()
            if (b.get("source", {}).get(meter) if meter is not None else b["parent"]) == key]


def _ended(w, key):
    """A task that has ended; or a gated act that ended without passing, whose held draw is released (§1.5)."""
    if key in w.tasks:
        return not w.tasks[key]["open"]
    g = getattr(w, "gated", {}).get(key)
    return g is not None and g["state"] not in ("waiting", "passing", "passed")


def used(w, key, meter):
    """§1.5: the costs that count against this budget (each counts against the nearest budget at or above its task),
    and what was used under each budget drawn on it whose task has ended, in place of what was allotted to it. Money is
    exact: each amount is read as written and summed exactly, so 0.1 and 0.2 make 0.3."""
    own = sum(exact(c[2]) for c in _m(w)["costs"] if c[1] == meter and c[3] == key)
    return own + sum(used(w, c, meter) for c in _children(w, key, meter) if _ended(w, c))


def allotted(w, key, meter):
    """What its open children were given on that meter; and, by §1.5 (`ended_child_budgets`), what an
    ended child's own open children still hold, so that a budget never gives again what a grandchild holds."""
    kept = w.counts.get("ended_child_budgets", OWNER["ended_child_budgets"]) == "kept"
    out = 0
    for c in _children(w, key, meter):
        if not _ended(w, c):
            out += exact(_amounts(w, c).get(meter, 0))
        elif kept:
            out += allotted(w, c, meter)
    return out


def home(w, tid, meter):
    """§1.5: the budget a cost against this task counts against: the task's own, if it carries one on that meter;
    else the nearest task above it that does. None: no task above carries one."""
    return source(w, tid, meter)


def left(w, key, meter):
    """What a budget has left on a meter, exactly: `shown` gives it as a number."""
    return exact(_amounts(w, key).get(meter, 0)) - used(w, key, meter) - allotted(w, key, meter)


def source(w, start, meter):
    """§1.5: the nearest budget at or above, on one meter: the task itself, or the nearest task above it that carries a
    budget on that meter. None: no task above carries one, and nothing bounds it. A budget is carried by a task, and
    by nothing else; spend at a seat or in a scope is bounded by an owner's line on a measure (§1.4, §6.2)."""
    m = _m(w)
    t = start
    while t is not None:
        if t in m["budgets"] and meter in m["budgets"][t]["amounts"]:
            return t
        t = w.tasks[t].get("cause") if t in w.tasks else None
    return None


def draw(w, cause, budget, n):
    """§1.5: a send that opens n tasks, each carrying `budget`, draws their sum on each meter from the nearest budget
    above, in the step that admits it, and is refused whole past what is left. Returns where each meter was drawn."""
    m = _m(w)
    drawn = {}
    for meter, amount in budget.items():
        if meter not in m["declared"]:
            w.refuse("undeclared_meter", name=meter)
        src = source(w, cause, meter)
        drawn[meter] = src
        if src is None:
            continue
        if (src, meter) in m["overruns"]:
            w.refuse("overrun", meter=meter)
        if exact(amount) * n > left(w, src, meter):     # §1.5: what is left may be drawn whole
            w.refuse("over_budget", meter=meter, left=shown(left(w, src, meter)))
    return drawn


def _drawn(w, amounts):
    """The log of every draw, on each meter, for the conservation of P20."""
    _m(w).setdefault("drawn", []).extend(amounts.items())


def times(budget, n):
    """The sum of n tasks' budgets, on each meter, made and kept exactly: three of 0.1 are 0.3, and three of
    1.0000000000000002 are 3.0000000000000006, which no float is. It is shown only when it is read."""
    return {k: exact(a) * n for k, a in budget.items()}


def give(w, tids, budget, drawn):
    """Each task that opens carries the budget its send stated, drawn where the send drew it."""
    first = next((s for s in drawn.values() if s is not None), None)
    for tid in tids:
        _m(w)["budgets"][tid] = dict(parent=first, amounts=dict(budget), source=dict(drawn))
        _drawn(w, budget)


def hold(w, key, budget, drawn, n):
    """A gated act holds the sum while it waits, as one allotment under `key`."""
    first = next((s for s in drawn.values() if s is not None), None)
    _m(w)["budgets"][key] = dict(parent=first, amounts=times(budget, n), source=dict(drawn), each=dict(budget))
    _drawn(w, times(budget, n))


def send_under(w, principal, as_seat, to, content, budget, parent=None, clause=None, **kw):
    """A send that carries a budget. Under a parent, it is never given more than the parent has left. A judged clause
    in force (`clause`) covers it as any send that says something (§6.4)."""
    w = w.clone()
    m = _m(w)
    from .holds import admitted
    from .tasks import commit_send, judge_send, made_as_unless_retried
    made_as_unless_retried(w, principal, as_seat, kw)   # the seat, but for a retry, then what is due
    # §8.1: every other check first, in the order every send keeps; the budget last
    v = judge_send(w, principal, as_seat, to, content, parent=parent, budgeted=True,
                   budget_part=tuple(sorted(budget.items())), **kw)
    if "known" in v:
        return admitted(w), commit_send(w, v)          # a retry under its id: what was recorded, and nothing drawn
    if v["joins"]:
        w.refuse("budget_without_task", budget=dict(budget))   # a joined message opens no task to carry one (§1.5)
    cause = v["cause"]
    drawn = {}
    for meter, amount in budget.items():
        if meter not in m["declared"]:
            w.refuse("undeclared_meter", name=meter)
        src = source(w, cause, meter)                    # §1.5: the nearest budget above, on this meter
        drawn[meter] = src
        if src is None:
            continue                                   # nothing above carries one: nothing bounds it
        if (src, meter) in m["overruns"]:
            w.refuse("overrun", meter=meter)                 # nothing more is given under a budget that was overrun
        if exact(amount) * kw.get("copies", 1) > left(w, src, meter):   # §1.5: the sum for every task, or nothing
            w.refuse("over_budget", meter=meter, left=shown(left(w, src, meter)))
    from .judged import cover
    after = cover(w, v, clause, principal) if clause is not None else (lambda ref: None)
    ref = commit_send(w, v)
    after(ref)
    first = next((s for s in drawn.values() if s is not None), None)
    n = kw.get("copies", 1)
    if not isinstance(ref, list) and ref in getattr(w, "gated", {}):   # held while it waits: the sum, as one allotment of the act
        _m(w)["budgets"][ref] = dict(parent=first, amounts=times(budget, n), source=drawn, each=dict(budget))
        _drawn(w, times(budget, n))
        return w, ref
    tids = ref if isinstance(ref, list) else (w.sets[ref]["copies"] if ref in w.sets else [ref])
    for tid in tids:                                   # each task it opens carries the budget; a set carries none
        _m(w)["budgets"][tid] = dict(parent=first, amounts=dict(budget), source=dict(drawn))
        _drawn(w, budget)
    return w, ref


def record_cost(w, principal, as_seat, tid, meter, amount):
    """A cost is a record, by a party that held custody of the task as the seat the cost is made as, or one that the
    meter names. It records what happened, so it is never refused for size."""
    w = w.clone()
    m = _m(w)
    if meter not in m["declared"]:
        w.refuse("undeclared_meter", name=meter)       # §6.6: a name declared before it is used
    from .tasks import _custodian
    t = w.tasks.get(tid)
    from .holds import acts_as
    from .tasks import custody_seat
    held = [x for x in (t["custody"] if t is not None else [])   # §1.5: the party that held custody, acting as the
            if x["principal"] == principal and custody_seat(w, t, x) == as_seat   # seat it held it as, and no other
            and acts_as(w, principal, as_seat)]
    if held:
        by = "custodian"                                  # a party that held custody, for what it spent while it held it
    elif principal in m["declared"][meter]["recorders"]:
        by = "witness"                                    # a party with the power to witness cost in the scope
    else:
        w.refuse("no_power", meter=meter)               # §8.1: whose before what is there, an unknown id included
    if t is None:
        w.refuse("no_such_fact", fact=tid)               # a lookup, for a party with the power to witness cost
    if amount < 0:
        w.refuse("negative_cost", amount=amount)        # a cost is an amount spent: at least 0 (§1.5)
    w.entry(principal, ("witness", "cost", tid), meter=meter, amount=amount, by=by)
    m["costs"].append((tid, meter, amount, home(w, tid, meter)))   # counted where it falls, in this step
    settle(w)
    return w


def settle(w):
    """Record an overrun, as the plane's own entry, for every budget that what was used has passed."""
    m = _m(w)
    if not w.sw["overrun_recorded"]:
        return
    holders = [(k, b["amounts"]) for k, b in m["budgets"].items()]
    for tid, amounts in holders:
        for meter, amount in amounts.items():
            if used(w, tid, meter) + allotted(w, tid, meter) > exact(amount) and (tid, meter) not in m["overruns"]:
                m["overruns"].add((tid, meter))
                w.entry(PLANE, ("overrun", tid, meter))


def check(w):
    """P19: what a task's open children were given, with what was used under it, exceeds its budget only
    where an overrun is recorded. (No child is given more than its parent had left: `send_under` refuses it.)"""
    bad = []
    holders = [(k, b["amounts"]) for k, b in _m(w)["budgets"].items()]
    for tid, amounts in holders:
        for meter, amount in amounts.items():
            if allotted(w, tid, meter) > exact(amount) - used(w, tid, meter) and (tid, meter) not in _m(w)["overruns"]:
                bad.append("P19 budgets: %s gave its children %s %s with %s left"
                           % (tid, shown(allotted(w, tid, meter)), meter, shown(exact(amount) - used(w, tid, meter))))
    return bad
