# SPDX-License-Identifier: Apache-2.0
"""Who records a cost (§1.5): a party that held custody of the task, for what it spent while it held it, even
after that custody ended, or a party with the power to witness cost; the record says which."""
import pytest

from kernel import door as D, holds as H, surface as S, tasks as T, wakes as W
from kernel.entry import brief, stated
from kernel.props import check
from kernel.world import Refused, World
from seats import hold_seat, seat_of, set_lines

ANA, RUN = ("agent", "ana"), ("agent", "run")
ASKER = ("agent", "eli")
BO = ("agent", "bo")


def space():
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    for p, k in (("eli", "eli"), ("runtime", "run"), ("ana", "ana"), ("bo", "bo")):
        w, _ = H.take(w, p, "agent", k)
    return S.grant(w, "ana", "eli", {"send"}, as_seat=seat_of(w, "ana"))


def code(fn, *a, **kw):
    with pytest.raises(Refused) as r:
        fn(*a, **kw)
    return r.value.code


def space_with_a_door(push=False, **card):
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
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
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w, _ = H.take(w, "eli", "agent", "eli")
    for i in range(1, n + 1):
        w, _ = H.take(w, "p%d" % i, "agent", "k%d" % i)
    return w


def space_of_four(**lines):
    w = World()
    w = S.rule(w, "owner", "role", "agent", carries=("witness",), scope="key", eligible="any")
    for p in ("ana", "bo", "cy", "dee"):
        w, _ = H.take(w, p, "agent", p)
    w = set_lines(w, lines)
    return w


# ---- a custodian records the cost of its own task, and a named party may witness cost (§1.5) ----
def test_a_custodian_records_the_cost_of_its_own_task_on_a_built_in_meter():
    w = fleet_of_three()
    w, t = T.send(w, "eli", ASKER, ("agent", "k1"), "work that costs")
    w = T.take_task(w, "p1", t, via="agent")
    w = S.witness(w, "p1", seat_of(w, "p1", t), t, meter="money", amount=29)
    assert brief(w.entries[-1]) == ("witness", t, "cost")


def test_a_custodian_records_the_cost_of_its_own_task_and_nobody_unnamed_records_on_a_built_in_meter():
    w, _ = space()
    w, t = T.send(w, "ana", ("agent", "ana"), RUN, "work that costs")
    w = T.take_task(w, "runtime", t, via="agent")
    w = S.witness(w, "runtime", seat_of(w, "runtime", t), t, meter="money", amount=29)                   # its custodian, for its own task
    assert stated(w.entries[-1])["by"] == "custodian"
    assert code(S.witness, w, "bo", seat_of(w, "bo", t), t, meter="money", amount=5) == "no_power"   # a stranger, not named
    w = S.rule(w, "owner", "recorders", "money", recorders={"bo"})                 # a party the space names to witness cost
    w = S.witness(w, "bo", seat_of(w, "bo", t), t, meter="money", amount=5)
    assert stated(w.entries[-1])["by"] == "witness" and check(w) == []
    w = T.complete(T.take_on(w, "runtime", t), "runtime", t)
    w = S.witness(w, "runtime", seat_of(w, "runtime", t), t, meter="money", amount=1)                   # a former custodian: a cost is always recorded


def test_a_former_custodian_records_its_cost_after_release_and_after_the_end():
    w, b = space_with_a_door()
    w, t = T.send(w, "ana", ANA, RUN, "work that costs", deadline=10_000)
    w = take_all(w, b, [t])
    w = D.release(w, "runtime", t)
    w = S.witness(w, "runtime", seat_of(w, "runtime", t), t, meter="money", amount=29)
    assert stated(w.entries[-1])["by"] == "custodian"
    w = T.cancel(w, "ana", t)
    w = S.witness(w, "runtime", seat_of(w, "runtime", t), t, meter="money", amount=1)
    with pytest.raises(Refused):
        S.witness(w, "ana", seat_of(w, "ana", t), t, meter="money", amount=5)


# ---- a former custodian records a cost acting as the seat it held the custody at (§1.5) ----
def test_a_former_custodian_records_its_cost_only_while_it_attends_that_seat():
    w = space_of_four()
    w, t = T.send(w, "ana", ANA, BO, "x")
    w = T.release_task(T.take_task(w, "bo", t), "bo", t)
    w = S.witness(w, "bo", seat_of(w, "bo", t), t, meter="tokens", amount=3)
    reg = next(i for i, b in w.bindings.items() if b["holder"] == "bo")
    w = (lambda _w: S.release(_w, "bo", reg, as_seat=hold_seat(_w, reg)))(w)
    assert code(S.witness, w, "bo", seat_of(w, "bo", t), t, meter="tokens", amount=3) == "not_holder"   # §8.1: the seat acted as is decided first


# ---- a custodian records a cost only as the seat it held the custody as (§1.5, §4.4) ----
def test_a_custodian_records_a_cost_as_the_seat_it_held_the_task_as_and_not_as_its_other_seat():
    """A principal that holds a task as one of its agent's seats records a cost on it as that seat; made as another
    seat it attends, the cost is no custodian's, and the principal has no power over the meter.

    Scenario: lu registers `agent/lu` and `agent/lu-2`, and binds `desk/front`, a seat that parties hold, as
    `agent/lu`. ana sends one task to `agent/lu`, which lu's runtime takes, and one to `desk/front`, which lu takes as
    `agent/lu`. lu records a cost of 2 on `money` on each task, as `agent/lu-2` and then as `agent/lu` (§1.5: a cost is
    recorded acting as the seat its author held the task as; §4.4: the custody is held as the seat the take was made
    as).

    Expected behavior:
    - each cost made as `agent/lu-2` is refused `no_power`;
    - each cost made as `agent/lu` is admitted, by its custodian.
    """
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "desk", eligible="any")
    LU, LU2 = ("agent", "lu"), ("agent", "lu-2")
    for p, k in (("ana", "ana"), ("lu", "lu"), ("lu", "lu-2")):
        w, _ = H.take(w, p, "agent", k)
    w, _ = S.take(w, "lu", "desk", "front", as_seat=LU)
    w, own = T.send(w, "ana", ANA, LU, "at its own seat")
    w, front = T.send(w, "ana", ANA, ("desk", "front"), "at the desk")
    w, _ = S.take(T.take_task(w, "lu", own, via="agent"), "lu", front, as_seat=LU)
    assert [code(S.witness, w, "lu", LU2, t, meter="money", amount=2) for t in (own, front)] == ["no_power"] * 2
    for t in (own, front):
        w = S.witness(w, "lu", LU, t, meter="money", amount=2)
        assert stated(w.entries[-1])["by"] == "custodian"
    assert check(w) == []
