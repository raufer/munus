# SPDX-License-Identifier: Apache-2.0
"""Budgets (§1.5): a task carries its budget; a send draws the sum for every task it opens on the nearest budget
above, or nothing; a gated send holds its draw while it waits; and a cost counts, in its step, against the
nearest budget at or above its task."""
import pytest

from kernel import door as D, holds as H, meters as M, rules as R, tasks as T
from kernel.props import check
from kernel.world import Refused, World

K1, K2, K3 = ("agent", "k1"), ("agent", "k2"), ("agent", "k3")
ANA, BO, CY, RUN = ("agent", "ana"), ("agent", "bo"), ("agent", "cy"), ("agent", "run")


def space():
    w = World()
    H.declare(w, "agent", "owner", scope="key", eligible="any")
    for p in ("ana", "bo", "cy"):
        w, _ = H.take(w, p, "agent", p)
    return w


def code(fn, *a, **kw):
    with pytest.raises(Refused) as r:
        fn(*a, **kw)
    return r.value.code


def part_with_no_budget():
    w = space()
    w, t = M.send_under(w, "ana", ANA, BO, "a task with 10", {"money": 10})
    w = D.pull(T.take_task(w, "bo", t, via="agent"), "bo", BO, "work", fetch=[t])
    w, c = T.send(w, "bo", BO, CY, "a part, with no budget", turn="work")
    return T.take_task(w, "cy", c, via="agent"), t, c


def gated_child(**kw):
    w = space()
    w, t = M.send_under(w, "ana", ANA, BO, "a task with 10", {"money": 10})
    w = D.pull(T.take_task(w, "bo", t, via="agent"), "bo", BO, "work", fetch=[t])
    w, g = M.send_under(w, "bo", BO, CY, "a gated part of 4", {"money": 4}, turn="work", gate="approval", **kw)
    return w, t, g


def copies_under(gate=None, copies=3, amount=3):
    w = World()
    H.declare(w, "agent", "owner", scope="key", eligible="any")
    H.declare(w, "review", "owner", eligible="any", places=3)
    for p in ("ana", "bo"):
        w, _ = H.take(w, p, "agent", p)
    w, t = M.send_under(w, "ana", ANA, BO, "a task with 10", {"money": 10})
    w = D.pull(T.take_task(w, "bo", t, via="agent"), "bo", BO, "work", fetch=[t])
    kw = dict(copies=copies, line={"n": 1}, turn="work")
    if gate:
        kw["gate"] = gate
    return w, t, kw, amount


def selection_under():
    w = space()
    for p in ("dee", "eve"):
        w, _ = H.take(w, p, "agent", p)
    w, t = M.send_under(w, "ana", ANA, BO, "a task with 10", {"money": 10})
    w = D.pull(T.take_task(w, "bo", t, via="agent"), "bo", BO, "work", fetch=[t])
    return w, t, [CY, ("agent", "dee"), ("agent", "eve")]


def space_with_counts(**counts):
    w = World()
    H.declare(w, "agent", "owner", scope="key", eligible="any")
    for p in ("ana", "bo", "cy"):
        w, _ = H.take(w, p, "agent", p)
    w.counts.update(counts)
    return w


def with_budget(**counts):
    w = space_with_counts(**counts)
    w, t = M.send_under(w, "ana", ANA, BO, "a task with 10", {"money": 10})
    return T.take_task(w, "bo", t, via="agent"), t


def space_of_four(**lines):
    w = World()
    H.declare(w, "agent", "owner", scope="key", eligible="any")
    for p in ("ana", "bo", "cy", "dee"):
        w, _ = H.take(w, p, "agent", p)
    w.counts.update(lines)
    return w


def fleet(**sw):
    w = World(**sw)
    H.declare(w, "agent", "owner", scope="key", eligible="any")
    for p, k in (("p1", "k1"), ("p2", "k2"), ("p3", "k3")):
        w, _ = H.take(w, p, "agent", k)
    return w


def first(bad, prefix):
    return [b for b in bad if b.startswith(prefix)]


def worked(w, principal, t):
    return T.take_on(T.take_task(w, principal, t, via="agent"), principal, t)


# ---- a cost counts, in its step, against the nearest budget at or above its task (§1.5) ----
def test_a_cost_on_a_part_with_no_budget_counts_at_once_against_the_budget_above_and_records_its_overrun():
    w, t, c = part_with_no_budget()
    w = M.record_cost(w, "cy", c, "money", 1000)
    assert M.used(w, t, "money") == 1000 and (t, "money") in M._m(w)["overruns"]
    w = T.complete(w, "cy", c)
    assert M.left(w, t, "money") == -990 and M.check(w) == [] and check(w) == []
    assert code(M.send_under, w, "bo", BO, CY, "more", {"money": 5}, turn="work") == "overrun"


def test_a_cost_under_a_childs_own_budget_reaches_the_budget_above_when_the_child_ends_in_place_of_its_allotment():
    w = space()
    w, t = M.send_under(w, "ana", ANA, BO, "a task with 10", {"money": 10})
    w = D.pull(T.take_task(w, "bo", t, via="agent"), "bo", BO, "work", fetch=[t])
    w, c = M.send_under(w, "bo", BO, CY, "a part with 6", {"money": 6}, turn="work")
    w = M.record_cost(T.take_task(w, "cy", c, via="agent"), "cy", c, "money", 2)
    assert (M.used(w, t, "money"), M.allotted(w, t, "money")) == (0, 6)
    w = T.complete(T.take_on(w, "cy", c), "cy", c)
    assert (M.used(w, t, "money"), M.allotted(w, t, "money"), M.left(w, t, "money")) == (2, 0, 8)


def test_a_cost_recorded_late_against_an_ended_part_counts_where_it_would_have():
    w, t, c = part_with_no_budget()
    w = T.complete(T.take_on(w, "cy", c), "cy", c)
    w = M.record_cost(w, "cy", c, "money", 4)
    assert M.left(w, t, "money") == 6


def test_a_cost_on_a_task_with_no_budgeted_task_above_counts_against_no_budget():
    w = space()
    w, s = T.send(w, "bo", BO, CY, "no budget, and none above")
    w = M.record_cost(T.take_task(w, "cy", s, via="agent"), "cy", s, "money", 15)
    assert M.home(w, s, "money") is None and M._m(w)["overruns"] == set() and M.check(w) == []


def test_a_grandchilds_cost_reaches_the_root_when_both_have_ended():
    w = space_of_four()
    w = M.name_recorders(w, "owner", "tokens", {"cy", "dee"})
    w, root = M.send_under(w, "ana", ANA, BO, "root", budget={"tokens": 100})
    w = D.pull(T.take_task(w, "bo", root), "bo", BO, "work", fetch=[root])
    w, child = M.send_under(w, "bo", BO, CY, "child", budget={"tokens": 50}, turn="work")
    w = D.pull(T.take_task(w, "cy", child), "cy", CY, "work", fetch=[child])
    w, grand = M.send_under(w, "cy", CY, ("agent", "dee"), "grandchild", budget={"tokens": 20}, turn="work")
    w = M.record_cost(w, "dee", grand, "tokens", 7)
    w = T.complete(worked(w, "dee", grand), "dee", grand)
    w = T.complete(T.take_on(w, "cy", child), "cy", child)
    assert M.used(w, root, "tokens") == 7


# ---- an overrun is recorded whenever what is used, with what is allotted, passes the budget (§1.5; P19) ----
def test_a_childs_ending_that_takes_its_parent_past_the_budget_records_the_overrun_in_that_step():
    w = fleet()
    w = M.name_recorders(w, "owner", "tokens", {"p2", "p3"})
    w, parent = M.send_under(w, "p1", K1, K2, "a task", budget={"tokens": 10})
    w = D.pull(T.take_task(w, "p2", parent), "p2", K2, "work", fetch=[parent])   # §10: the parent is its turn's task
    w = M.record_cost(w, "p2", parent, "tokens", 3)
    w, child = M.send_under(w, "p2", K2, K3, "a part of it", budget={"tokens": 6}, parent=parent, turn="work")
    w = M.record_cost(w, "p3", child, "tokens", 8)                  # the child passes its own budget
    assert (child, "tokens") in M._m(w)["overruns"] and (parent, "tokens") not in M._m(w)["overruns"]
    w = T.complete(worked(w, "p3", child), "p3", child)             # it ends: its 8 move into the parent's used
    assert (parent, "tokens") in M._m(w)["overruns"]
    assert M.check(w) == [] and check(w) == []


def test_the_checker_catches_an_overrun_that_is_not_recorded(monkeypatch):
    monkeypatch.setattr(M, "settle", lambda w: None)               # the mistake: no overrun is ever recorded
    w = fleet()
    w = M.name_recorders(w, "owner", "tokens", {"p2"})
    w, parent = M.send_under(w, "p1", K1, K2, "a task", budget={"tokens": 10})
    w = D.pull(T.take_task(w, "p2", parent), "p2", K2, "work", fetch=[parent])   # §10: the parent is its turn's task
    w, child = M.send_under(w, "p2", K2, K3, "a part", budget={"tokens": 6}, parent=parent, turn="work")
    w = M.record_cost(w, "p2", parent, "tokens", 5)
    assert first(M.check(w), "P19 budgets")


# ---- a gated send's budget is drawn when it is admitted, held while it waits, and carried at the pass (§1.5, §5) ----
def test_a_gated_sends_budget_is_held_while_it_waits():
    w, t, g = gated_child()
    assert M.left(w, t, "money") == 6
    assert code(M.send_under, w, "bo", BO, CY, "a part of 7", {"money": 7}, turn="work") == "over_budget"


def test_at_the_pass_the_task_carries_the_budget_drawn_at_admission():
    from kernel import rules as R
    w, t, g = gated_child()
    w = D.turn_ended(w, "bo", BO, "work")                             # nothing of the turn is read again
    w = R.approve(w, "ana", g)
    c = max(w.tasks, key=lambda x: int(x[1:]))
    assert M._m(w)["budgets"][c]["amounts"] == {"money": 4} and M._m(w)["budgets"][c]["source"]["money"] == t
    assert g not in M._m(w)["budgets"] and M.left(w, t, "money") == 6
    w = T.complete(T.take_on(M.record_cost(T.take_task(w, "cy", c, via="agent"), "cy", c, "money", 1), "cy", c), "cy", c)
    assert M.left(w, t, "money") == 9 and M.check(w) == []            # its allotment gave way to what it used


def test_a_gated_send_that_ends_without_passing_releases_what_was_held():
    w, t, g = gated_child(expires=600)
    w = H.courier(H.tick(w, 601))
    assert w.gated[g]["state"] == "expired" and M.left(w, t, "money") == 10


# ---- the budget a send states is given to each task it opens, and the send draws their sum (§1.5) ----
def test_each_copy_carries_the_budget_and_the_send_draws_their_sum():
    w, t, kw, a = copies_under()
    w, s = M.send_under(w, "bo", BO, ("review", "space"), "three reviews", {"money": a}, **kw)
    assert s not in M._m(w)["budgets"]                                 # a set carries no budget
    assert all(M._m(w)["budgets"][c]["amounts"] == {"money": 3} for c in w.sets[s]["copies"])
    assert M.left(w, t, "money") == 1 and M.check(w) == []


def test_a_send_whose_sum_is_more_than_is_left_is_refused_whole():
    w, t, kw, a = copies_under(amount=4)
    assert code(M.send_under, w, "bo", BO, ("review", "space"), "three of 4", {"money": a}, **kw) == "over_budget"


def test_a_gated_send_with_copies_holds_the_sum_and_each_copy_carries_its_own_at_the_pass():
    from kernel import rules as R
    w, t, kw, a = copies_under(gate="approval")
    w, g = M.send_under(w, "bo", BO, ("review", "space"), "three reviews", {"money": a}, **kw)
    assert M.left(w, t, "money") == 1
    w = R.approve(w, "ana", g)
    s = max(w.sets, key=lambda x: int(x[1:]))
    assert all(M._m(w)["budgets"][c]["amounts"] == {"money": 3} for c in w.sets[s]["copies"])
    assert M.left(w, t, "money") == 1 and M.check(w) == []


def test_a_selection_within_what_is_left_gives_each_task_its_budget():
    w, t, seats = selection_under()
    w, ts = T.send_each(w, "bo", BO, seats, "a notice to each", turn="work", budget={"money": 3})
    assert all(M._m(w)["budgets"][x]["amounts"] == {"money": 3} for x in ts)
    assert M.left(w, t, "money") == 1 and M.check(w) == []


def test_a_selection_past_what_is_left_is_refused_whole_and_opens_no_task():
    w, t, seats = selection_under()
    n = len(w.tasks)
    with pytest.raises(Refused) as r:
        T.send_each(w, "bo", BO, seats, "a notice to each", turn="work", budget={"money": 4})
    assert r.value.code == "over_budget" and len(w.tasks) == n


def test_a_plan_draws_when_it_is_made_and_its_apply_opens_tasks_that_carry_it():
    w, t, seats = selection_under()
    w, plan = T.plan_send(w, "bo", BO, seats, "a planned notice", turn="work", budget={"money": 3})
    assert M.left(w, t, "money") == 1
    w = D.turn_ended(w, "bo", BO, "work")
    w, ts = T.apply_plan(w, "bo", BO, plan["plan"])
    assert all(M._m(w)["budgets"][x]["amounts"] == {"money": 3} for x in ts)
    assert M.left(w, t, "money") == 1 and M.check(w) == []


def test_a_plan_that_expires_releases_what_it_drew():
    w, t, seats = selection_under()
    w, plan = T.plan_send(w, "bo", BO, seats, "a planned notice", turn="work", budget={"money": 3}, expires=600)
    w = H.courier(H.tick(w, 601))
    assert M.left(w, t, "money") == 10
    assert code(T.apply_plan, w, "bo", BO, plan["plan"]) == "plan_ended"


# ---- where a budget is drawn from: the nearest above, by the runtime that took the parent (§1.5, §10) ----
def test_a_send_outside_any_budgeted_task_may_carry_any_budget_with_nothing_declared():
    w, t = with_budget()
    assert code(M.send_under, w, "bo", BO, CY, "a parent with no turn", {"money": 1000}, parent=t) == "parent_without_turn"
    w2, c = M.send_under(w, "bo", BO, CY, "nothing above carries a budget", {"money": 1000})
    assert M._m(w2)["budgets"][c]["source"]["money"] is None and M.check(w2) == []


def test_a_relay_through_a_child_with_no_budget_draws_on_the_grandparents():
    w, t = with_budget()
    w = D.pull(w, "bo", BO, "work", fetch=[t])
    w, c = T.send(w, "bo", BO, CY, "a part, with no budget", turn="work")
    w = D.pull(T.take_task(w, "cy", c, via="agent"), "cy", CY, "w2", fetch=[c])
    assert code(M.send_under, w, "cy", CY, ANA, "a grandchild of 1000", {"money": 1000}, turn="w2") == "over_budget"
    w, g = M.send_under(w, "cy", CY, ANA, "a grandchild within it", {"money": 6}, turn="w2")
    assert M._m(w)["budgets"][g]["source"]["money"] == t and M.left(w, t, "money") == 4


@pytest.mark.parametrize("how", ["after_attend", "as_another_seat"])
def test_a_send_after_attend_or_as_another_seat_escapes_its_tasks_budget_and_nothing_declared_bounds_it(how):
    w = World()
    H.declare(w, "agent", "owner", scope="key", eligible="any", match="prefix")
    w, _ = H.take(w, "ana", "agent", "ana")
    w, _ = H.take(w, "eng", "agent", "fleet")
    w, t = M.send_under(w, "ana", ANA, ("agent", "fleet/a"), "a task with 10", {"money": 10})
    w = D.pull(T.take_task(w, "eng", t, via="agent"), "eng", ("agent", "fleet/a"), "work", fetch=[t])
    seat = ("agent", "fleet/a")
    if how == "after_attend":
        w = D.turn_ended(w, "eng", seat, "work")
    else:
        seat = ("agent", "fleet/b")
    w, c = M.send_under(w, "eng", seat, ANA, "a child of 1000", {"money": 1000})   # bounded only by an owner's line
    assert M._m(w)["budgets"][c]["source"]["money"] is None and M.left(w, t, "money") == 10


def test_another_runtime_of_a_pool_cannot_draw_on_its_peers_task():
    w = World()
    H.declare(w, "agent", "owner", scope="key", eligible="any", places=2)
    w, _ = H.take(w, "ana", "agent", "ana")
    for p in ("r1", "r2"):
        w, _ = H.take(w, p, "agent", "run")
    w.counts["parent_by"] = "named"
    w, t = M.send_under(w, "ana", ANA, RUN, "a task with 10", {"money": 10})
    w = T.take_task(w, "r1", t, via="agent")
    assert code(M.send_under, w, "r2", RUN, ANA, "on r1's task", {"money": 1}, parent=t) == "not_custodian"


# ---- an ask carries no budget (§1.5) ----
def test_an_ask_that_states_a_budget_is_refused_and_opens_nothing():
    w, t, seats = selection_under()
    n = len(w.sets)
    with pytest.raises(Refused) as r:
        T.ask(w, "bo", BO, CY, "may I?", expected=["cy"], line={"n": 1}, turn="work", budget={"money": 3})
    assert r.value.code == "not_custodian" and len(w.sets) == n and M.left(w, t, "money") == 10
