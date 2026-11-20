# SPDX-License-Identifier: Apache-2.0
"""Who records a cost (§1.5): a party that held custody of the task, for what it spent while it held it, even
after that custody ended, or a party with the power to witness cost; the record says which."""
import pytest

from kernel import door as D, grants as G, holds as H, meters as M, tasks as T, wakes as W
from kernel.props import check
from kernel.world import Refused, World

ANA, RUN = ("agent", "ana"), ("agent", "run")
ASKER = ("agent", "assistant")
BO = ("agent", "bo")


def space():
    w = World()
    H.declare(w, "agent", "owner", scope="key", eligible="any")
    for p, k in (("assistant", "assistant"), ("runtime", "run"), ("ana", "ana"), ("bo", "bo")):
        w, _ = H.take(w, p, "agent", k)
    return G.grant(w, "ana", "assistant", acts={"send"})


def code(fn, *a, **kw):
    with pytest.raises(Refused) as r:
        fn(*a, **kw)
    return r.value.code


def space_with_a_door(push=False, **card):
    w = World()
    H.declare(w, "agent", "owner", scope="key", eligible="any")
    w, _ = H.take(w, "ana", "agent", "ana")
    w, b = H.take(w, "runtime", "agent", "run")
    w = W.card(w, "runtime", b, **card)
    return D.open_door(w, "runtime", b, push=push), b


def take_all(w, b, tids):
    for t in tids:
        w = D.reply(D.react(w), b, t, "taken")
    return w


def fleet_of_three(n=3):
    w = World()
    H.declare(w, "agent", "owner", scope="key", eligible="any")
    w, _ = H.take(w, "assistant", "agent", "assistant")
    for i in range(1, n + 1):
        w, _ = H.take(w, "p%d" % i, "agent", "k%d" % i)
    return w


def space_of_four(**lines):
    w = World()
    H.declare(w, "agent", "owner", scope="key", eligible="any")
    for p in ("ana", "bo", "cy", "dee"):
        w, _ = H.take(w, p, "agent", p)
    w.counts.update(lines)
    return w


# ---- a custodian records the cost of its own task, and a named party may witness cost (§1.5) ----
def test_a_custodian_records_the_cost_of_its_own_task_on_a_built_in_meter():
    w = fleet_of_three()
    w, t = T.send(w, "assistant", ASKER, ("agent", "k1"), "work that costs")
    w = T.take_task(w, "p1", t, via="agent")
    w = M.record_cost(w, "p1", t, "money", 29)
    assert w.entries[-1]["act"] == ("witness", "cost", t)


def test_a_custodian_records_the_cost_of_its_own_task_and_nobody_unnamed_records_on_a_built_in_meter():
    w, _ = space()
    w, t = T.send(w, "ana", ("agent", "ana"), RUN, "work that costs")
    w = T.take_task(w, "runtime", t, via="agent")
    w = M.record_cost(w, "runtime", t, "money", 29)                   # its custodian, for its own task
    assert w.entries[-1]["effects"]["by"] == "custodian"
    assert code(M.record_cost, w, "bo", t, "money", 5) == "no_power"   # a stranger, not named
    w = M.name_recorders(w, "owner", "money", {"bo"})                 # a party the space names to witness cost
    w = M.record_cost(w, "bo", t, "money", 5)
    assert w.entries[-1]["effects"]["by"] == "witness" and check(w) == []
    w = T.complete(T.take_on(w, "runtime", t), "runtime", t)
    w = M.record_cost(w, "runtime", t, "money", 1)                   # a former custodian: a cost is always recorded


def test_a_former_custodian_records_its_cost_after_release_and_after_the_end():
    w, b = space_with_a_door()
    w, t = T.send(w, "ana", ANA, RUN, "work that costs", deadline=10_000)
    w = take_all(w, b, [t])
    w = D.release(w, "runtime", t)
    w = M.record_cost(w, "runtime", t, "money", 29)
    assert w.entries[-1]["effects"]["by"] == "custodian"
    w = T.cancel(w, "ana", t)
    w = M.record_cost(w, "runtime", t, "money", 1)
    with pytest.raises(Refused):
        M.record_cost(w, "ana", t, "money", 5)


# ---- a former custodian records a cost acting as the seat it held the custody at (§1.5) ----
def test_a_former_custodian_records_its_cost_only_while_it_attends_that_seat():
    w = space_of_four()
    w, t = T.send(w, "ana", ANA, BO, "x")
    w = T.release_task(T.take_task(w, "bo", t), "bo", t)
    w = M.record_cost(w, "bo", t, "tokens", 3)
    reg = next(i for i, b in w.bindings.items() if b["holder"] == "bo")
    w = H.release(w, "bo", reg)
    assert code(M.record_cost, w, "bo", t, "tokens", 3) == "no_power"
