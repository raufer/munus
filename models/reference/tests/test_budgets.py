# SPDX-License-Identifier: Apache-2.0
"""Budgets (§1.5): a task carries its budget; a send draws the sum for every task it opens on the nearest budget
above, or nothing; a gated send holds its draw while it waits; a cost counts, in its step, against the nearest
budget at or above its task; the overruns of one step come in order; and a send's `declared` holds no budget."""
from fractions import Fraction

import pytest

from kernel import door as D, holds as H, meters as M, surface as S, tasks as T
from kernel.entry import brief
from kernel.props import check
from kernel.world import Refused, World
from record.driver import NO_LINES
from seats import seat_of, set_lines

K1, K2, K3 = ("agent", "k1"), ("agent", "k2"), ("agent", "k3")
ANA, BO, CY, RUN = ("agent", "ana"), ("agent", "bo"), ("agent", "cy"), ("agent", "run")


def space():
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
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


def copies_under(gate=None, copies=3, amount=3, root=10):
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "review", eligible="any", places=3)
    for p in ("ana", "bo"):
        w, _ = H.take(w, p, "agent", p)
    w, t = M.send_under(w, "ana", ANA, BO, "a task with %s" % root, {"money": root})
    w = D.pull(T.take_task(w, "bo", t, via="agent"), "bo", BO, "work", fetch=[t])
    kw = dict(copies=copies, line={"n": 1}, turn="work")
    if gate:
        kw["gate"] = gate
    return w, t, kw, amount


def selection_under(root=10):
    w = space()
    for p in ("dee", "eve"):
        w, _ = H.take(w, p, "agent", p)
    w, t = M.send_under(w, "ana", ANA, BO, "a task with %s" % root, {"money": root})
    w = D.pull(T.take_task(w, "bo", t, via="agent"), "bo", BO, "work", fetch=[t])
    return w, t, [CY, ("agent", "dee"), ("agent", "eve")]


def space_with_counts(**counts):
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    for p in ("ana", "bo", "cy"):
        w, _ = H.take(w, p, "agent", p)
    w = set_lines(w, counts)
    return w


def with_budget(**counts):
    w = space_with_counts(**counts)
    w, t = M.send_under(w, "ana", ANA, BO, "a task with 10", {"money": 10})
    return T.take_task(w, "bo", t, via="agent"), t


def space_of_four(**lines):
    w = World()
    w = S.rule(w, "owner", "role", "agent", carries=("witness",), scope="key", eligible="any")
    for p in ("ana", "bo", "cy", "dee"):
        w, _ = H.take(w, p, "agent", p)
    w = set_lines(w, lines)
    return w


def fleet(**sw):
    w = World(**sw)
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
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
    w = S.witness(w, "cy", seat_of(w, "cy", c), c, meter="money", amount=1000)
    assert M.used(w, t, "money") == 1000 and (t, "money") in M._m(w)["overruns"]
    w = T.complete(w, "cy", c)
    assert M.left(w, t, "money") == -990 and M.check(w) == [] and check(w) == []
    assert code(M.send_under, w, "bo", BO, CY, "more", {"money": 5}, turn="work") == "overrun"


def test_a_cost_under_a_childs_own_budget_reaches_the_budget_above_when_the_child_ends_in_place_of_its_allotment():
    w = space()
    w, t = M.send_under(w, "ana", ANA, BO, "a task with 10", {"money": 10})
    w = D.pull(T.take_task(w, "bo", t, via="agent"), "bo", BO, "work", fetch=[t])
    w, c = M.send_under(w, "bo", BO, CY, "a part with 6", {"money": 6}, turn="work")
    w = (lambda _w: S.witness(_w, "cy", seat_of(_w, "cy", c), c, meter="money", amount=2))(T.take_task(w, "cy", c, via="agent"))
    assert (M.used(w, t, "money"), M.allotted(w, t, "money")) == (0, 6)
    w = T.complete(T.take_on(w, "cy", c), "cy", c)
    assert (M.used(w, t, "money"), M.allotted(w, t, "money"), M.left(w, t, "money")) == (2, 0, 8)


def test_a_cost_recorded_late_against_an_ended_part_counts_where_it_would_have():
    w, t, c = part_with_no_budget()
    w = T.complete(T.take_on(w, "cy", c), "cy", c)
    w = S.witness(w, "cy", seat_of(w, "cy", c), c, meter="money", amount=4)
    assert M.left(w, t, "money") == 6


def test_a_cost_on_a_task_with_no_budgeted_task_above_counts_against_no_budget():
    w = space()
    w, s = T.send(w, "bo", BO, CY, "no budget, and none above")
    w = (lambda _w: S.witness(_w, "cy", seat_of(_w, "cy", s), s, meter="money", amount=15))(T.take_task(w, "cy", s, via="agent"))
    assert M.home(w, s, "money") is None and M._m(w)["overruns"] == set() and M.check(w) == []


def test_a_grandchilds_cost_reaches_the_root_when_both_have_ended():
    w = space_of_four()
    w = S.rule(w, "owner", "recorders", "tokens", recorders={"cy", "dee"})
    w, root = M.send_under(w, "ana", ANA, BO, "root", budget={"tokens": 100})
    w = D.pull(T.take_task(w, "bo", root), "bo", BO, "work", fetch=[root])
    w, child = M.send_under(w, "bo", BO, CY, "child", budget={"tokens": 50}, turn="work")
    w = D.pull(T.take_task(w, "cy", child), "cy", CY, "work", fetch=[child])
    w, grand = M.send_under(w, "cy", CY, ("agent", "dee"), "grandchild", budget={"tokens": 20}, turn="work")
    w = S.witness(w, "dee", seat_of(w, "dee", grand), grand, meter="tokens", amount=7)
    w = T.complete(worked(w, "dee", grand), "dee", grand)
    w = T.complete(T.take_on(w, "cy", child), "cy", child)
    assert M.used(w, root, "tokens") == 7


# ---- an overrun is recorded whenever what is used, with what is allotted, passes the budget (§1.5; P19) ----
def test_a_childs_ending_that_takes_its_parent_past_the_budget_records_the_overrun_in_that_step():
    w = fleet()
    w = S.rule(w, "owner", "recorders", "tokens", recorders={"p2", "p3"})
    w, parent = M.send_under(w, "p1", K1, K2, "a task", budget={"tokens": 10})
    w = D.pull(T.take_task(w, "p2", parent), "p2", K2, "work", fetch=[parent])   # §10: the parent is its turn's task
    w = S.witness(w, "p2", seat_of(w, "p2", parent), parent, meter="tokens", amount=3)
    w, child = M.send_under(w, "p2", K2, K3, "a part of it", budget={"tokens": 6}, parent=parent, turn="work")
    w = S.witness(w, "p3", seat_of(w, "p3", child), child, meter="tokens", amount=8)                  # the child passes its own budget
    assert (child, "tokens") in M._m(w)["overruns"] and (parent, "tokens") not in M._m(w)["overruns"]
    w = T.complete(worked(w, "p3", child), "p3", child)             # it ends: its 8 move into the parent's used
    assert (parent, "tokens") in M._m(w)["overruns"]
    assert M.check(w) == [] and check(w) == []


def test_the_checker_catches_an_overrun_that_is_not_recorded(monkeypatch):
    monkeypatch.setattr(M, "settle", lambda w: None)               # the mistake: no overrun is ever recorded
    w = fleet()
    w = S.rule(w, "owner", "recorders", "tokens", recorders={"p2"})
    w, parent = M.send_under(w, "p1", K1, K2, "a task", budget={"tokens": 10})
    w = D.pull(T.take_task(w, "p2", parent), "p2", K2, "work", fetch=[parent])   # §10: the parent is its turn's task
    w, child = M.send_under(w, "p2", K2, K3, "a part", budget={"tokens": 6}, parent=parent, turn="work")
    w = S.witness(w, "p2", seat_of(w, "p2", parent), parent, meter="tokens", amount=5)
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
    w = S.witness(w, "owner", None, g)
    c = max(w.tasks, key=lambda x: int(x[1:]))
    assert M._m(w)["budgets"][c]["amounts"] == {"money": 4} and M._m(w)["budgets"][c]["source"]["money"] == t
    assert g not in M._m(w)["budgets"] and M.left(w, t, "money") == 6
    w = T.complete(T.take_on((lambda _w: S.witness(_w, "cy", seat_of(_w, "cy", c), c, meter="money", amount=1))(T.take_task(w, "cy", c, via="agent")), "cy", c), "cy", c)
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


def test_a_send_whose_sum_is_exactly_what_is_left_is_admitted_whole():
    """Money is compared as it is written: a send of three copies of 0.1 under a budget of 0.3 draws exactly what is
    left, and is admitted.

    Scenario: ana gives bo a task carrying 0.3 of money, which bo takes and works; bo sends three copies to the review
    seat, each carrying 0.1 (§1.5: the sum for every task it opens, or nothing; §6.2: with no rounding).

    Expected behavior:
    - the send is admitted, each copy carries 0.1, and the task has 0 left.
    """
    w, t, kw, a = copies_under(amount=0.1, root=0.3)
    w, s = M.send_under(w, "bo", BO, ("review", "space"), "three of 0.1", {"money": a}, **kw)
    assert all(M._m(w)["budgets"][c]["amounts"] == {"money": 0.1} for c in w.sets[s]["copies"])
    assert M.left(w, t, "money") == 0 and M.check(w) == [] and check(w) == []


def test_a_gated_send_holds_its_sum_exactly_and_its_copies_carry_it_at_the_pass():
    """A gated send holds the exact sum of its copies' budgets while it waits, and what its copies carry at its pass
    is what it held.

    Scenario: as above, under a budget of 0.3, bo sends three copies of 0.1 behind an approval, and the owner approves
    (§1.5: a gated send holds its draw while it waits; P20: what was drawn equals what is held, given or given back).

    Expected behavior:
    - while it waits it holds 0.3, and the task has 0 left;
    - at its pass each copy carries 0.1, and every property holds.
    """
    w, t, kw, a = copies_under(gate="approval", amount=0.1, root=0.3)
    w, g = M.send_under(w, "bo", BO, ("review", "space"), "three of 0.1", {"money": a}, **kw)
    assert M._m(w)["budgets"][g]["amounts"] == {"money": Fraction("0.3")} and M.left(w, t, "money") == 0
    w = S.witness(w, "owner", None, g)
    s = max(w.sets, key=lambda x: int(x[1:]))
    assert all(M._m(w)["budgets"][c]["amounts"] == {"money": 0.1} for c in w.sets[s]["copies"])
    assert M.check(w) == [] and check(w) == []


def test_a_gated_send_holds_a_sum_past_a_floats_digits_exactly_and_its_parent_keeps_what_it_had_left():
    """A gated send holds the exact sum of its copies' budgets even where no float is that sum, so its parent has the
    same left while it waits and after its pass, and what was drawn is what is held, given or given back.

    Scenario: ana gives bo a task carrying 10 of money, which bo takes and works; bo sends three copies to the review
    seat behind an approval, each carrying 1.0000000000000002 (17 significant digits), and the owner approves (§1.5: a
    gated send holds its draw while it waits; §6.2: with no rounding; P20: what was drawn equals what is held, given
    or given back).

    Expected behavior:
    - while it waits it holds 3.0000000000000006, and the task has 6.9999999999999994 left;
    - after its pass the task has the same left, read as the same number, and every property holds.
    """
    w, t, kw, a = copies_under(gate="approval", amount=1.0000000000000002, root=10)
    w, g = M.send_under(w, "bo", BO, ("review", "space"), "three of 1.0000000000000002", {"money": a}, **kw)
    assert M._m(w)["budgets"][g]["amounts"] == {"money": Fraction("3.0000000000000006")}
    assert M.left(w, t, "money") == Fraction("6.9999999999999994")
    waiting = S.read(w, {"budget": t, "meter": "money"})["left"]
    w = S.witness(w, "owner", None, g)
    assert M.left(w, t, "money") == Fraction("6.9999999999999994")
    assert S.read(w, {"budget": t, "meter": "money"})["left"] == waiting and check(w) == []


def test_a_draw_of_exactly_what_a_budget_has_left_is_admitted():
    """Money is compared as it is written: a part drawing exactly what its parent has left is admitted.

    Scenario: ana gives bo a task carrying 0.3 of money, which bo takes and works; bo sends cy a part carrying 0.1,
    then another carrying 0.2, then a third carrying 0.1 (§1.5: a send is refused past what is left; §6.2: with no
    rounding).

    Expected behavior:
    - the first two parts are admitted, and the task has 0 left;
    - the third is refused `over_budget`, with 0 left.
    """
    w = space()
    w, t = M.send_under(w, "ana", ANA, BO, "a task with 0.3", {"money": 0.3})
    w = D.pull(T.take_task(w, "bo", t, via="agent"), "bo", BO, "work", fetch=[t])
    w, _ = M.send_under(w, "bo", BO, CY, "a part with 0.1", {"money": 0.1}, turn="work")
    w, _ = M.send_under(w, "bo", BO, CY, "a part with 0.2", {"money": 0.2}, turn="work")
    assert M.left(w, t, "money") == 0 and M.check(w) == [] and check(w) == []
    with pytest.raises(Refused) as r:
        M.send_under(w, "bo", BO, CY, "one more with 0.1", {"money": 0.1}, turn="work")
    assert r.value.code == "over_budget" and r.value.details["left"] == 0


def test_costs_that_reach_a_budget_exactly_record_no_overrun():
    """Money is compared as it is written: costs that sum to a budget reach it, and do not pass it.

    Scenario: ana gives bo a task carrying 0.3 of money, which bo takes and works; bo records costs of 0.1, then 0.2,
    on it (§1.5: reaching the budget is not passing it; §6.2: with no rounding).

    Expected behavior:
    - no overrun is recorded, and the task has 0 left.
    """
    w = space()
    w, t = M.send_under(w, "ana", ANA, BO, "a task with 0.3", {"money": 0.3})
    w = D.pull(T.take_task(w, "bo", t, via="agent"), "bo", BO, "work", fetch=[t])
    for amount in (0.1, 0.2):
        w = S.witness(w, "bo", seat_of(w, "bo", t), t, meter="money", amount=amount)
    assert (t, "money") not in M._m(w)["overruns"] and "overrun" not in [e["act"] for e in w.entries]
    assert M.left(w, t, "money") == 0 and M.check(w) == [] and check(w) == []


def test_a_send_whose_sum_is_more_than_is_left_is_refused_whole():
    w, t, kw, a = copies_under(amount=4)
    assert code(M.send_under, w, "bo", BO, ("review", "space"), "three of 4", {"money": a}, **kw) == "over_budget"


def test_a_gated_send_with_copies_holds_the_sum_and_each_copy_carries_its_own_at_the_pass():
    from kernel import rules as R
    w, t, kw, a = copies_under(gate="approval")
    w, g = M.send_under(w, "bo", BO, ("review", "space"), "three reviews", {"money": a}, **kw)
    assert M.left(w, t, "money") == 1
    w = S.witness(w, "owner", None, g)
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
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any", match="prefix")
    w, _ = H.take(w, "ana", "agent", "ana")
    w, _ = H.take(w, "eng", "agent", "fleet")
    w, t = M.send_under(w, "ana", ANA, ("agent", "fleet/a"), "a task with 10", {"money": 10})
    w = D.pull(T.take_task(w, "eng", t, via="agent"), "eng", ("agent", "fleet/a"), "work", fetch=[t])
    seat = ("agent", "fleet/a")
    if how == "after_attend":
        w = D.turn_ended(w, "eng", seat, "work")
    else:
        seat = ("agent", "fleet/b")
    w, c = M.send_under(w, "eng", seat, ANA, "a child of 1000", {"money": 1000},     # bounded only by an owner's line
                        **({"turn": "none"} if how == "as_another_seat" else {}))
    assert M._m(w)["budgets"][c]["source"]["money"] is None and M.left(w, t, "money") == 10


def test_another_runtime_of_a_pool_cannot_draw_on_its_peers_task():
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any", places=2)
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
        T.ask(w, "bo", BO, CY, "may I?", expected=[("agent", "cy")], line={"n": 1}, turn="work", budget={"money": 3})
    assert r.value.code == "budget_without_task" and len(w.sets) == n and M.left(w, t, "money") == 10


# ---- a draw: exactly what is left, held while a gated act waits, given at its pass; an overrun refuses any draw on its meter, and an ended task's open children stay allotted above it (§1.5) ----
def test_a_late_cost_on_an_ended_child_records_the_overrun_at_every_budget_it_passes():
    w = space()
    w, r = M.send_under(w, "ana", ANA, BO, "R", {"money": 5})
    w = D.pull(T.take_task(w, "bo", r, via="agent"), "bo", BO, "u1", fetch=[r])
    w, c = M.send_under(w, "bo", BO, CY, "C", {"money": 5}, turn="u1")
    w = T.complete(T.take_on(T.take_task(w, "cy", c, via="agent"), "cy", c), "cy", c)
    w, d = M.send_under(w, "bo", BO, ANA, "D", {"money": 5}, turn="u1")
    w = S.witness(w, "cy", seat_of(w, "cy", c), c, meter="money", amount=3)                  # late: C has ended, and its used reaches R
    assert M.used(w, r, "money") == 3 and M.left(w, r, "money") == -3
    assert (r, "money") in M._m(w)["overruns"] and (c, "money") not in M._m(w)["overruns"]
    assert M.check(w) == [] and check(w) == []


def test_a_plan_whose_budget_was_held_before_an_overrun_passes_and_gives_nothing_at_its_pass():
    w = space()
    w, r = M.send_under(w, "ana", ANA, BO, "R", {"money": 10})
    w = D.pull(T.take_task(w, "bo", r, via="agent"), "bo", BO, "u1", fetch=[r])
    w, plan = T.plan_send(w, "bo", BO, [CY], "a planned send", turn="u1", budget={"money": 6})
    assert M.left(w, r, "money") == 4                          # given: allotted from the step that admitted it
    w = S.witness(w, "bo", seat_of(w, "bo", r), r, meter="money", amount=5)
    assert (r, "money") in M._m(w)["overruns"] and M.left(w, r, "money") == -1
    w, opened = T.apply_plan(w, "bo", BO, plan["plan"])
    tid = opened[0] if isinstance(opened, list) else opened
    assert M._m(w)["budgets"][tid]["amounts"] == {"money": 6} and M.left(w, r, "money") == -1
    assert M.check(w) == [] and check(w) == []


def test_an_overrun_refuses_a_draw_of_nothing_on_its_meter_and_not_a_send_that_states_none_there():
    w = space()
    w, r = M.send_under(w, "ana", ANA, BO, "R", {"money": 5})
    w = D.pull(T.take_task(w, "bo", r, via="agent"), "bo", BO, "u", fetch=[r])
    w = S.witness(w, "bo", seat_of(w, "bo", r), r, meter="money", amount=9)
    assert code(M.send_under, w, "bo", BO, CY, "zero", {"money": 0}, turn="u") == "overrun"
    w, _ = M.send_under(w, "bo", BO, CY, "on another meter", {"tokens": 3}, turn="u")
    w, _ = T.send(w, "bo", BO, ANA, "with no budget", turn="u")
    assert M.check(w) == [] and check(w) == []


def test_a_send_may_draw_exactly_what_is_left_and_not_one_more():
    w = space()
    w, r = M.send_under(w, "ana", ANA, BO, "R", {"money": 6})
    w = D.pull(T.take_task(w, "bo", r, via="agent"), "bo", BO, "u", fetch=[r])
    assert code(M.send_under, w, "bo", BO, CY, "seven", {"money": 7}, turn="u") == "over_budget"
    w, _ = M.send_under(w, "bo", BO, CY, "six", {"money": 6}, turn="u")
    assert M.left(w, r, "money") == 0 and M._m(w)["overruns"] == set()


def test_every_draw_is_held_given_or_given_back_and_their_sum_is_what_was_drawn():
    w = space()
    w, r = M.send_under(w, "ana", ANA, BO, "R", {"money": 10})
    w = D.pull(T.take_task(w, "bo", r, via="agent"), "bo", BO, "u", fetch=[r])
    w, kept = T.plan_send(w, "bo", BO, [CY], "applied", turn="u", budget={"money": 3})
    w, lapsed = T.plan_send(w, "bo", BO, [ANA], "left to expire", turn="u", budget={"money": 2}, expires=50)
    assert check(w) == []                                       # both held
    w, _ = T.apply_plan(w, "bo", BO, kept["plan"])
    assert check(w) == []                                       # one given, one held
    w = H.courier(H.tick(w, 50))
    assert check(w) == [] and M.left(w, r, "money") == 7        # one given, one given back
    assert sum(a for _, a in M._m(w)["drawn"]) == 15


def test_a_budgeted_selection_or_plan_whose_parent_is_no_longer_held_is_refused():
    w = space()
    w, r = M.send_under(w, "ana", ANA, BO, "R", {"money": 10})
    w = D.pull(T.take_task(w, "bo", r, via="agent"), "bo", BO, "u", fetch=[r])
    w = T.release_task(w, "bo", r)
    assert code(T.send_each, w, "bo", BO, [CY, ANA], "to each", turn="u", budget={"money": 1}) == "not_custodian"
    assert code(T.plan_send, w, "bo", BO, [CY, ANA], "planned", turn="u", budget={"money": 1}) == "not_custodian"


def test_an_overrun_refuses_a_selection_and_a_plan_even_of_nothing():
    w = space()
    w, r = M.send_under(w, "ana", ANA, BO, "R", {"money": 5})
    w = D.pull(T.take_task(w, "bo", r, via="agent"), "bo", BO, "u", fetch=[r])
    w = S.witness(w, "bo", seat_of(w, "bo", r), r, meter="money", amount=9)
    assert code(T.send_each, w, "bo", BO, [CY, ANA], "to each", turn="u", budget={"money": 0}) == "overrun"
    assert code(T.plan_send, w, "bo", BO, [CY, ANA], "planned", turn="u", budget={"money": 1}) == "overrun"


def test_a_selection_may_draw_exactly_what_is_left():
    w = space()
    w, r = M.send_under(w, "ana", ANA, BO, "R", {"money": 6})
    w = D.pull(T.take_task(w, "bo", r, via="agent"), "bo", BO, "u", fetch=[r])
    w, _ = T.send_each(w, "bo", BO, [CY, ANA], "to each", turn="u", budget={"money": 3})
    assert M.left(w, r, "money") == 0 and M._m(w)["overruns"] == set()


@pytest.mark.parametrize("send", [T.send_each, T.plan_send], ids=["selection", "plan"])
def test_a_selection_or_a_plan_whose_sum_is_exactly_what_is_left_is_admitted(send):
    """Money is compared as it is written: a selection or a plan of three tasks of 0.1 under a budget of 0.3 draws
    exactly what is left, and is admitted.

    Scenario: ana gives bo a task carrying 0.3 of money, which bo takes and works; bo sends three seats a notice, each
    task carrying 0.1, as a selection or as a plan (§1.5: the sum for every task it opens, or nothing; §6.2: with no
    rounding).

    Expected behavior:
    - it is admitted, and the task has 0 left.
    """
    w, t, seats = selection_under(root=0.3)
    w, _ = send(w, "bo", BO, seats, "three of 0.1", turn="work", budget={"money": 0.1})
    assert M.left(w, t, "money") == 0 and M.check(w) == [] and check(w) == []


def test_reaching_a_budget_records_nothing_and_passing_it_records_one_overrun_that_is_never_cleared():
    w = space()
    w, r = M.send_under(w, "ana", ANA, BO, "R", {"money": 10})
    w = D.pull(T.take_task(w, "bo", r, via="agent"), "bo", BO, "u", fetch=[r])
    w, c = M.send_under(w, "bo", BO, CY, "C", {"money": 6}, turn="u")
    w = S.witness(w, "bo", seat_of(w, "bo", r), r, meter="money", amount=4)                  # 4 used and 6 allotted: the budget reached
    assert M._m(w)["overruns"] == set()
    w = S.witness(w, "bo", seat_of(w, "bo", r), r, meter="money", amount=1)                  # 11: passed
    w = S.witness(w, "bo", seat_of(w, "bo", r), r, meter="money", amount=1)                  # still passed: no second overrun
    assert [brief(e) for e in w.entries if e["act"] == "overrun"] == [("overrun", r, "money")]
    w = T.complete(T.take_on(T.take_task(w, "cy", c, via="agent"), "cy", c), "cy", c)
    assert M.left(w, r, "money") == 4 and (r, "money") in M._m(w)["overruns"]   # back within, and still overrun


def test_a_negative_cost_is_refused_and_a_cost_of_nothing_is_recorded():
    w = space()
    w, r = M.send_under(w, "ana", ANA, BO, "R", {"money": 10})
    w = T.take_task(w, "bo", r, via="agent")
    assert code(S.witness, w, "bo", seat_of(w, "bo", r), r, meter="money", amount=-50) == "negative_cost"
    w = S.witness(w, "bo", seat_of(w, "bo", r), r, meter="money", amount=0)
    assert M.left(w, r, "money") == 10


def test_a_budget_on_a_joined_message_is_refused():
    w = space()
    w, r = M.send_under(w, "ana", ANA, BO, "R", {"money": 10})
    w = T.take_task(w, "bo", r, via="agent")
    assert code(M.send_under, w, "bo", BO, ANA, "about it", {"money": 1}, about=r) == "budget_without_task"


def test_an_ask_with_a_budget_and_a_line_above_its_members_is_refused_for_its_line():
    w = space()
    assert code(T.ask, w, "ana", ANA, BO, "agree?", expected=[BO], line={"n": 2}, budget={"money": 1}) == "line_past_copies"


def test_an_ended_tasks_open_child_stays_allotted_under_the_budget_above():
    w = space()
    w, r = M.send_under(w, "ana", ANA, BO, "R", {"money": 10})
    w = D.pull(T.take_task(w, "bo", r, via="agent"), "bo", BO, "u", fetch=[r])
    w, c = M.send_under(w, "bo", BO, CY, "C", {"money": 6}, turn="u")
    w = D.pull(T.take_on(T.take_task(w, "cy", c, via="agent"), "cy", c), "cy", CY, "v", fetch=[c])
    w, g = M.send_under(w, "cy", CY, ANA, "G", {"money": 4}, turn="v")
    w = T.complete(w, "cy", c)                                  # C ends; G, drawn on it, is open
    assert M.left(w, r, "money") == 6 and M.check(w) == []
    w.counts["ended_child_budgets"] = "released"                # the other form: G drops out of R's allotted
    assert M.left(w, r, "money") == 10


def test_a_gated_send_still_waiting_under_an_ended_task_stays_allotted_above_it():
    w = space()
    w, r = M.send_under(w, "ana", ANA, BO, "R", {"money": 10})
    w = D.pull(T.take_task(w, "bo", r, via="agent"), "bo", BO, "u", fetch=[r])
    w, c = M.send_under(w, "bo", BO, CY, "C", {"money": 6}, turn="u")
    w = D.pull(T.take_on(T.take_task(w, "cy", c, via="agent"), "cy", c), "cy", CY, "v", fetch=[c])
    w, g = M.send_under(w, "cy", CY, ANA, "gated under C", {"money": 6}, turn="v", gate="approval")
    w = T.complete(w, "cy", c)
    assert M.left(w, r, "money") == 4
    assert code(M.send_under, w, "bo", BO, ANA, "ten", {"money": 10}, turn="u") == "over_budget"


def test_a_task_two_levels_below_an_ended_task_stays_allotted_above_it():
    w = space()
    w, r = M.send_under(w, "ana", ANA, BO, "R", {"money": 10})
    w = D.pull(T.take_task(w, "bo", r, via="agent"), "bo", BO, "u", fetch=[r])
    w, c = M.send_under(w, "bo", BO, CY, "C", {"money": 6}, turn="u")
    w = D.pull(T.take_on(T.take_task(w, "cy", c, via="agent"), "cy", c), "cy", CY, "v", fetch=[c])
    w, g = M.send_under(w, "cy", CY, ANA, "G", {"money": 5}, turn="v")
    w = D.pull(T.take_on(T.take_task(w, "ana", g, via="agent"), "ana", g), "ana", ANA, "x", fetch=[g])
    w, _ = M.send_under(w, "ana", ANA, BO, "H", {"money": 4}, turn="x")
    w = T.complete(T.complete(w, "ana", g), "cy", c)
    assert M.left(w, r, "money") == 6 and M.check(w) == []


def test_an_approved_send_whose_parent_overran_while_it_waited_passes_with_what_it_held():
    w = space()
    w, r = M.send_under(w, "ana", ANA, BO, "R", {"money": 10})
    w = D.pull(T.take_task(w, "bo", r, via="agent"), "bo", BO, "u", fetch=[r])
    w, g = M.send_under(w, "bo", BO, CY, "gated", {"money": 6}, turn="u", gate="approval")
    w = S.witness(w, "bo", seat_of(w, "bo", r), r, meter="money", amount=11)                 # R is past its budget even without the hold
    w = S.witness(w, "owner", None, g)
    t = max(w.tasks, key=lambda x: int(x[1:]))
    assert w.gated[g]["state"] == "passed" and M._m(w)["budgets"][t]["amounts"] == {"money": 6}


# ---- the overruns of one step, in their order; a send's `declared` holds no budget (§1.1, §1.5) ----
def test_the_overruns_of_one_step_follow_their_budgets_in_the_order_given_then_their_meters():
    """The overruns one step records follow the budgets in the order they were given, each in its meters' order.

    Scenario: ana gives bo a task with a budget of 5 tokens and 5 money, stated in that order; in his turn bo gives cy
    a part with the same budget, and in hers cy gives dee a part of that. dee records a cost of 9 on each meter, cy
    completes her part while dee's is open, and then dee completes his. His ending moves what was used under it into
    both budgets above, past each (§1.5).

    Expected behavior:
    - dee's completion records its `report`, the task's `end`, then the overruns of ana's task on tokens and on money,
      then of cy's task on tokens and on money.
    """
    w = S.space()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    for p in ("ana", "bo", "cy", "dee"):
        w, _ = S.take(w, p, "agent", p)
    dee, budget = ("agent", "dee"), {"tokens": 5, "money": 5}
    w, first = S.send(w, "ana", ANA, BO, "the work", budget=budget)
    w, _ = S.take(w, "bo", first, as_seat=BO)
    w, second = S.send(S.pull(w, "bo", BO, "u1", fetch=[first]), "bo", BO, CY, "a part", budget=budget, turn="u1")
    w, _ = S.take(w, "cy", second, as_seat=CY)
    w, third = S.send(S.pull(w, "cy", CY, "u2", fetch=[second]), "cy", CY, dee, "a part of it", budget=budget,
                      turn="u2")
    w, _ = S.take(w, "dee", third, as_seat=dee)
    for meter in ("tokens", "money"):
        w = S.witness(w, "dee", dee, third, meter=meter, amount=9)
    w = S.report(w, "cy", second, completion=True, as_seat=CY)
    n = len(w.entries)
    w = S.report(w, "dee", third, completion=True, as_seat=dee)
    assert [brief(e) for e in w.entries[n:]] == [
        ("report", third, "report"), ("end", third, "completed"), ("overrun", first, "tokens"),
        ("overrun", first, "money"), ("overrun", second, "tokens"), ("overrun", second, "money")]


def test_a_sends_declared_holds_no_budget_which_is_its_tasks():
    """A send's `declared` holds no budget: the budget is the task's, read from the task.

    Scenario: ana sends bo a task with a budget of 5 money, with nothing above it that carries a budget (§1.1, §1.5).

    Expected behavior:
    - the send's entry states the seat it is sent to and nothing else;
    - the task's budget on money reads 5, drawn on none, with nothing allotted or used under it and 5 left.
    """
    w = S.space()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    for p in ("ana", "bo"):
        w, _ = S.take(w, p, "agent", p)
    w, t = S.send(w, "ana", ANA, BO, "the work", budget={"money": 5})
    assert [e for e in w.entries if e["act"] == "send"][-1]["declared"] == [BO]
    assert S.read(w, {"budget": t, "meter": "money"}) == dict(amount=5, drawn_on=None, allotted=0, used=0, left=5,
                                                              overrun=False)


def test_at_a_sets_close_each_copys_overrun_follows_its_own_end():
    """Where a set's close ends two copies whose endings each pass a budget, each overrun is recorded right after the
    end of the copy that passed it: the first before the close, the second after the end the close makes.

    Scenario: under no line of §6.7, `review/space` of two places, held by p1 and p2; ana sends bo R with a budget of 10
    in money and 10 in tokens; bo takes R and pulls it in turn `work`, and in that turn sends two copies to
    `review/space` under the line `one`, 5 of each for each; p1 takes the first copy and records a cost of 7 in money
    against it, p2 takes the second and records 11 in tokens against it; then p1 answers the first (§1.5: where the
    ending of a task passes budgets, an overrun is recorded at each, right after the entry that records the ending, and
    once for each budget and meter; §4.7: the line met, the set closes and its other copy is canceled).

    Expected behavior:
    - the answer's step records, in order, the answer, the first copy's end, the overrun at R in money, the set's
      close, the second copy's end, and the overrun at R in tokens.
    """
    review, k1, k2 = ("review", "space"), ("agent", "k1"), ("agent", "k2")
    w = S.space(**NO_LINES)
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "review", eligible="any", places=2)
    for p, k in (("ana", "ana"), ("bo", "bo"), ("p1", "k1"), ("p2", "k2")):
        w, _ = S.take(w, p, "agent", k)
    for p, k in (("p1", "k1"), ("p2", "k2")):
        w, _ = S.take(w, p, "review", "space", as_seat=("agent", k))
    w, r = S.send(w, "ana", ANA, BO, "a task with 10 of each", budget={"money": 10, "tokens": 10})
    w, _ = S.take(w, "bo", r, as_seat=BO)
    w = S.pull(w, "bo", BO, "work", fetch=[r])
    w, s = S.send(w, "bo", BO, review, "two parts of 5 of each", copies=2, line={"n": 1}, turn="work",
                  budget={"money": 5, "tokens": 5})
    c1, c2 = w.sets[s]["copies"]
    w, _ = S.take(w, "p1", c1, as_seat=k1)
    w, _ = S.take(w, "p2", c2, as_seat=k2)
    w = S.witness(w, "p1", k1, c1, meter="money", amount=7)
    w = S.witness(w, "p2", k2, c2, meter="tokens", amount=11)
    before = len(w.entries)
    w = S.answer(w, "p1", c1, as_seat=k1)
    assert [brief(e) for e in w.entries[before:]] == [
        ("answer", c1, "answer"), ("end", c1, "completed"), ("overrun", r, "money"), ("close", s, "completed"),
        ("end", c2, "canceled"), ("overrun", r, "tokens")]
