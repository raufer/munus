# SPDX-License-Identifier: Apache-2.0
"""Who acts as what (§2, §3.3, §3.4, §4.4, §4.6, §8.1): a take of a task is made as the seat it names, and a
successor holds the custody as that seat; a transfer names another principal; a pull is made as the seat it names; a
door opens only on its opener's registration; and whose a fact is comes before what state it is in."""
import pytest

from kernel import door as D, surface as S, tasks as T
from kernel.entry import stated
from kernel.props import check
from kernel.world import Refused, World

ANA, BO, BO2, CY, X = ("agent", "ana"), ("agent", "bo"), ("agent", "bo-2"), ("agent", "cy"), ("agent", "x")
SEAT = ("review", "space")


def code(fn, *a, **kw):
    with pytest.raises(Refused) as r:
        fn(*a, **kw)
    return r.value.code


def handed(**send):
    """ana at `agent/ana`, bo at `agent/x` (two places), cy at `agent/cy`; ana sends `agent/x` a task, which bo takes
    and transfers to cy."""
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any", places=2)
    for p, k in (("ana", "ana"), ("bo", "x"), ("cy", "cy")):
        w, _ = S.take(w, p, "agent", k)
    w, t = S.send(w, "ana", ANA, X, "job", **send)
    w, _ = S.take(w, "bo", t, as_seat=X)
    w = S.transfer(w, "bo", t, "cy", as_seat=X)
    return w, t


def two_seats():
    """bo registers `agent/bo` and `agent/bo-2`, and both of them hold `review/space`, a seat with two places."""
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "review", places=2, eligible="any")
    for p, k in (("ana", "ana"), ("bo", "bo"), ("bo", "bo-2")):
        w, _ = S.take(w, p, "agent", k)
    for s in (BO, BO2):
        w, _ = S.take(w, "bo", "review", "space", as_seat=s)
    return w


def strangers():
    """ana, bo and cy, each at its own agent's seat."""
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    for p in ("ana", "bo", "cy"):
        w, _ = S.take(w, p, "agent", p)
    return w


# ---- a successor holds the custody as the seat its take names (§3.3, §4.4) ----
def test_a_successor_holds_the_custody_as_the_seat_its_take_names_and_acts_only_as_that_seat():
    """A successor's take is made as the agent's seat it names, and the successor then acts on the task only as that
    seat, even once it holds the task's seat too.

    Scenario: bo, at `agent/x`, took ana's task and transferred it to cy. cy takes it as `agent/x`, which it does not
    attend; then as `agent/cy`; then cy registers `agent/x` too, and reports on the task as `agent/x` and as
    `agent/cy` (§4.4: a take of a task is made as the agent's seat it names, and the custody is held as that seat; a
    successor acts on it only as that seat).

    Expected behavior:
    - the take as `agent/x` is refused `not_holder`;
    - the report as `agent/x` is refused `not_custodian`, and the report as `agent/cy` is admitted;
    - every property holds of the last state.
    """
    w, t = handed()
    assert code(S.take, w, "cy", t, as_seat=X) == "not_holder"
    w, _ = S.take(w, "cy", t, as_seat=CY)
    w, _ = S.take(w, "cy", "agent", "x")
    assert code(S.report, w, "cy", t, as_seat=X) == "not_custodian"
    w = S.report(w, "cy", t, as_seat=CY)
    assert check(w) == []


def test_a_successor_acts_only_as_the_seat_it_took_the_task_as_among_its_own():
    """A successor that attends two agent's seats acts on its task only as the one its take named.

    Scenario: bo transferred ana's task to cy; cy also registers `agent/cy-2`, takes the task as `agent/cy`, and
    reports on it as `agent/cy-2` (§4.4).

    Expected behavior:
    - the report as `agent/cy-2` is refused `not_custodian`.
    """
    w, t = handed()
    w, _ = S.take(w, "cy", "agent", "cy-2")
    w, _ = S.take(w, "cy", t, as_seat=CY)
    assert code(S.report, w, "cy", t, as_seat=("agent", "cy-2")) == "not_custodian"


def test_a_successors_take_takes_nothing_on():
    """A successor's take takes nothing on: a transfer moves custody, not duty.

    Scenario: bo took ana's task at `agent/x`, an agent's own seat, so nothing was taken on, and transferred it to cy,
    which takes it as `agent/cy` (§4.4: nor a successor's take).

    Expected behavior:
    - cy's custody is not taken on, and the task's position is `taken`.
    """
    w, t = handed()
    w, _ = S.take(w, "cy", t, as_seat=CY)
    assert not T._custodian(w.tasks[t])["taken_on"] and S.read(w, {"task": t})["position"] == "taken"


def test_a_successor_keeps_the_taking_on_of_a_transferer_that_had_taken_on():
    """The task keeps whether its seat had taken it on: a successor of a transferer that had taken it on holds it
    taken on.

    Scenario: bo, as `agent/bo`, holds `review/space`, a seat that parties hold; bo takes ana's task there, which takes
    it on, and transfers it to cy, which takes it as `agent/cy` (§4.4).

    Expected behavior:
    - cy's custody is taken on, and the task's position is `working`.
    """
    w = strangers()
    w = S.rule(w, "owner", "role", "review", places=2, eligible="any")
    w, _ = S.take(w, "bo", "review", "space", as_seat=BO)
    w, t = S.send(w, "ana", ANA, SEAT, "job")
    w, _ = S.take(w, "bo", t, as_seat=BO)
    w = S.transfer(w, "bo", t, "cy", as_seat=BO)
    w, _ = S.take(w, "cy", t, as_seat=CY)
    c = T._custodian(w.tasks[t])
    assert (c["principal"], c["taken_on"], S.read(w, {"task": t})["position"]) == ("cy", True, "working")


def test_a_successors_custody_outlives_a_new_start_and_returns_when_its_registration_ends():
    """A successor's custody is held under its registration of the seat its take named: it survives that
    registration's new start, and goes back to the task's seat when the registration ends.

    Scenario: bo transferred ana's task to cy, which took it as `agent/cy`. From that state: cy starts `agent/cy`
    again and answers the task; and, apart, cy releases its registration of `agent/cy` (§3.1: across its
    registration's new starts).

    Expected behavior:
    - after the new start, cy's answer completes the task;
    - after the release, the task has no custodian and is still open.
    """
    w, t = handed()
    w, _ = S.take(w, "cy", t, as_seat=CY)
    w0, r = w, [b for b in w.bindings.values() if b["principal"] == "cy" and b["live"]][0]["id"]
    w, _ = S.take(w, "cy", "agent", "cy")
    w = S.answer(w, "cy", t, as_seat=CY)
    assert w.tasks[t]["ending"] == "completed"
    w = S.release(w0, "cy", r, as_seat=CY)
    assert T._custodian(w.tasks[t]) is None and w.tasks[t]["open"]


def test_a_successors_turn_is_its_own_registrations_and_its_attend_charges_no_showing():
    """A successor pulls its task in a turn of its own registration, and its attend completes the task by attention
    with no showing charged.

    Scenario: bo transferred ana's task at `agent/x` to cy, which took it as `agent/cy`; cy pulls it at `agent/x`, made
    as `agent/cy`, reports its cursor, and attends the turn (§4.6).

    Expected behavior:
    - the task is completed by `attention`, and its count of showings is 0.
    """
    w, t = handed()
    w, _ = S.take(w, "cy", t, as_seat=CY)
    w = S.pull(w, "cy", X, "u", fetch=[t], as_seat=CY)
    w = S.cursor(w, "cy", t)
    w = S.attend(w, "cy", CY, "u")
    assert (w.tasks[t]["ending"], w.tasks[t]["by"]) == ("completed", "attention")
    assert D.counts(w, t)["showings"] == 0


def test_a_successors_own_act_in_its_turn_finishes_the_turn_for_the_task():
    """A successor's own act on its task in its turn finishes the turn for the task.

    Scenario: bo transferred ana's task at `agent/x` to cy, which took it as `agent/cy`; cy pulls it as `agent/cy` in
    turn `u`, reports on it, and after the hour pulls it again in turn `v` (§4.5: a turn finished for the task when
    its registration made an act on the task while the turn was open).

    Expected behavior:
    - the task's count of showings is 0.
    """
    w, t = handed()
    w, _ = S.take(w, "cy", t, as_seat=CY)
    w = S.pull(w, "cy", X, "u", fetch=[t], as_seat=CY)
    w = S.report(w, "cy", t, as_seat=CY)
    w = S.tick(w, 3700)
    w = S.pull(w, "cy", X, "v", fetch=[t], as_seat=CY)
    assert D.counts(w, t)["showings"] == 0


def test_a_successors_cost_is_its_custodians():
    """A successor records a cost on its task as its custodian, with no recorder named.

    Scenario: bo transferred ana's task to cy, which took it as `agent/cy`; the meter `minutes` names no recorder; cy
    records 3 minutes on the task as `agent/cy` (§1.5).

    Expected behavior:
    - the cost is admitted, recorded by its custodian.
    """
    w, t = handed()
    w = S.rule(w, "owner", "meter", "minutes", recorders=())
    w, _ = S.take(w, "cy", t, as_seat=CY)
    w = S.witness(w, "cy", CY, t, meter="minutes", amount=3)
    assert stated(w.entries[-1])["by"] == "custodian"


def test_a_successor_draws_on_its_tasks_budget_in_its_turn():
    """A successor's send in the turn that fetched its task takes the task as its parent, and draws on its budget.

    Scenario: ana sends `agent/x` a task with a budget of 100 tokens; bo takes it and transfers it to cy, which takes
    it as `agent/cy`, pulls it at `agent/x` as `agent/cy` in turn `u`, and sends ana a part with a budget of 10 tokens
    in that turn (§1.5, §10).

    Expected behavior:
    - the part's parent is the task.
    """
    w, t = handed(budget={"tokens": 100})
    w, _ = S.take(w, "cy", t, as_seat=CY)
    w = S.pull(w, "cy", X, "u", fetch=[t], as_seat=CY)
    w, c = S.send(w, "cy", CY, ANA, "a part", budget={"tokens": 10}, turn="u")
    assert S.read(w, {"task": c})["parent"] == t


# ---- a transfer names another principal (§3.3) ----
def test_a_transfer_to_its_own_principal_is_refused():
    """A transfer makes one more principal eligible, never its own.

    Scenario: bo registers `agent/bo` and `agent/bo-2`, takes ana's task as `agent/bo`, and transfers it to bo (§3.3).

    Expected behavior:
    - the transfer is refused `cannot_hand`.
    """
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    for p, k in (("ana", "ana"), ("bo", "bo"), ("bo", "bo-2")):
        w, _ = S.take(w, p, "agent", k)
    w, t = S.send(w, "ana", ANA, BO, "job")
    w, _ = S.take(w, "bo", t, as_seat=BO)
    assert code(S.transfer, w, "bo", t, "bo", as_seat=BO) == "cannot_hand"


# ---- a pull is made as the seat it names (§4.6) ----
def test_a_pull_is_made_as_the_seat_it_names_and_a_task_held_as_another_of_its_authors_seats_is_not_held():
    """A pull's turn is the registration of the agent's seat it is made as, and a task its author holds as another of
    its seats is not held for it.

    Scenario: bo's `agent/bo` and `agent/bo-2` both hold `review/space`; bo takes ana's task there as `agent/bo-2`.
    bo pulls it at `review/space` made as `agent/bo`, then made as `agent/bo-2`; then sends ana a message as
    `agent/bo-2` naming no turn, attends `u` as `agent/bo`, and attends it as `agent/bo-2` (§4.6).

    Expected behavior:
    - the pull as `agent/bo` is refused `not_held`, and the pull as `agent/bo-2` is admitted;
    - the send naming no turn is refused `turn_unnamed`;
    - the attend as `agent/bo` is refused `no_such_turn`, and the attend as `agent/bo-2` is admitted.
    """
    w = two_seats()
    w, t = S.send(w, "ana", ANA, SEAT, "job")
    w, _ = S.take(w, "bo", t, as_seat=BO2)
    assert code(S.pull, w, "bo", SEAT, "u", fetch=[t], as_seat=BO) == "not_held"
    w = S.pull(w, "bo", SEAT, "u", fetch=[t], as_seat=BO2)
    assert code(S.send, w, "bo", BO2, ANA, "q") == "turn_unnamed"
    assert code(S.attend, w, "bo", BO, "u") == "no_such_turn"
    S.attend(w, "bo", BO2, "u")


def test_a_pull_of_tasks_held_as_two_of_its_authors_seats_is_refused_whatever_the_order():
    """A pull of a task held as each of two of its author's seats is refused whole, and its refusal does not depend on
    the order it names them in.

    Scenario: bo's `agent/bo` and `agent/bo-2` both hold `review/space`; bo takes t1 as `agent/bo` and t2 as
    `agent/bo-2`. bo pulls `[t1, t2]` and `[t2, t1]` at `review/space`, made as each seat; then `agent/bo` pulls t1 in
    turn `u` and attends it, and bo pulls both again in both orders, made as each seat (§4.6, §8.1).

    Expected behavior:
    - before the turn ends, each pull is refused `not_held`;
    - once `agent/bo`'s turn `u` has ended, each pull made as `agent/bo` is refused `turn_ended`, and each made as
      `agent/bo-2` `not_held`, in either order.
    """
    w = two_seats()
    w, t1 = S.send(w, "ana", ANA, SEAT, "one")
    w, t2 = S.send(w, "ana", ANA, SEAT, "two")
    w, _ = S.take(w, "bo", t1, as_seat=BO)
    w, _ = S.take(w, "bo", t2, as_seat=BO2)
    for fetch in ([t1, t2], [t2, t1]):
        assert [code(S.pull, w, "bo", SEAT, "u", fetch=fetch, as_seat=s) for s in (BO, BO2)] == ["not_held"] * 2
    w = S.attend(S.pull(w, "bo", SEAT, "u", fetch=[t1], as_seat=BO), "bo", BO, "u")
    for fetch in ([t1, t2], [t2, t1]):
        assert [code(S.pull, w, "bo", SEAT, "u", fetch=fetch, as_seat=s) for s in (BO, BO2)] == \
            ["turn_ended", "not_held"]


def test_a_task_held_as_a_seat_its_puller_no_longer_attends_is_not_pulled():
    """A pull is made as a seat its author attends: once the registration a task is held under has ended, neither it
    nor another of the author's seats pulls the task.

    Scenario: bo's `agent/bo` and `agent/bo-2` both hold `review/space`; bo takes ana's task there as `agent/bo`, then
    releases its registration of `agent/bo`. bo pulls the task made as `agent/bo`, and made as `agent/bo-2` (§4.6).

    Expected behavior:
    - the pull as `agent/bo` is refused `not_holder`, and the pull as `agent/bo-2` `not_held`.
    """
    w = two_seats()
    w, t = S.send(w, "ana", ANA, SEAT, "job")
    w, _ = S.take(w, "bo", t, as_seat=BO)
    reg = [b["id"] for b in w.bindings.values() if b["principal"] == "bo" and b["role"] == "agent"
           and b["region"] == "bo"][0]
    w = S.release(w, "bo", reg, as_seat=BO)
    assert code(S.pull, w, "bo", SEAT, "u", fetch=[t], as_seat=BO) == "not_holder"
    assert code(S.pull, w, "bo", SEAT, "u", fetch=[t], as_seat=BO2) == "not_held"


def test_a_task_its_puller_holds_at_its_own_agents_seat_is_not_held_by_a_pull_at_another_seat():
    """A pull names the seat its tasks are at: a task the puller holds at its own agent's seat is not held at a seat
    that parties hold.

    Scenario: bo's `agent/bo` holds `review/space`; ana sends `agent/bo` a task, which bo takes as `agent/bo`. bo
    pulls it at `review/space`, made as `agent/bo`, and then at `agent/bo` (§4.6).

    Expected behavior:
    - the pull at `review/space` is refused `not_held`;
    - the pull at `agent/bo` is admitted.
    """
    w = two_seats()
    w, t = S.send(w, "ana", ANA, BO, "job")
    w, _ = S.take(w, "bo", t, as_seat=BO)
    assert code(S.pull, w, "bo", SEAT, "u", fetch=[t], as_seat=BO) == "not_held"
    S.pull(w, "bo", BO, "u", fetch=[t])


def test_a_pull_made_as_a_seat_that_parties_hold_is_refused():
    """A pull is made as an agent's seat: one made as a seat that parties hold is made under no registration.

    Scenario: bo's `agent/bo` holds `review/space`, and bo takes ana's task there as `agent/bo`. bo pulls it at
    `review/space` made as `review/space` (§3.4: only a registration pulls; §4.6).

    Expected behavior:
    - the pull is refused `not_holder`.
    """
    w = two_seats()
    w, t = S.send(w, "ana", ANA, SEAT, "job")
    w, _ = S.take(w, "bo", t, as_seat=BO)
    assert code(S.pull, w, "bo", SEAT, "u", fetch=[t], as_seat=SEAT) == "not_holder"


def test_one_registration_of_a_region_pulls_its_tasks_held_as_two_keys_in_one_turn_open_at_every_seat_it_covers():
    """One registration of a region pulls tasks held as two of its keys in one turn, which is open at the
    registration's own seat and at every seat it covers.

    Scenario: `agent` matches by prefix; bo registers the region `agent/bo`, and its keys `agent/bo/one` and
    `agent/bo/two` each hold `review/space`; bo takes t1 as `agent/bo/one` and t2 as `agent/bo/two`, and pulls both at
    `review/space` made as `agent/bo`. bo then sends ana a message naming no turn as `agent/bo/one`, `agent/bo/two`,
    `agent/bo` and `agent/bo/three` (§4.6: open at that seat and at every seat that registration covers; §10).

    Expected behavior:
    - each of the four sends is refused `turn_unnamed`.
    """
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any", match="prefix")
    w = S.rule(w, "owner", "role", "review", places=2, eligible="any")
    w, _ = S.take(w, "ana", "agent", "ana")
    w, _ = S.take(w, "bo", "agent", "bo")
    for k in ("bo/one", "bo/two"):
        w, _ = S.take(w, "bo", "review", "space", as_seat=("agent", k))
    w, t1 = S.send(w, "ana", ANA, SEAT, "one")
    w, t2 = S.send(w, "ana", ANA, SEAT, "two")
    w, _ = S.take(w, "bo", t1, as_seat=("agent", "bo/one"))
    w, _ = S.take(w, "bo", t2, as_seat=("agent", "bo/two"))
    w = S.pull(w, "bo", SEAT, "u", fetch=[t1, t2], as_seat=("agent", "bo"))
    for k in ("bo/one", "bo/two", "bo", "bo/three"):
        assert code(S.send, w, "bo", ("agent", k), ANA, "q") == "turn_unnamed"


@pytest.mark.parametrize("fetch", ["the_later_first", "the_earlier_twice"])
def test_a_pull_fetches_its_tasks_in_the_order_of_the_seats_head_whatever_the_order_it_names(fetch):
    """A pull fetches its tasks in the order of the seat's head, each once, whatever the order it names them in, and
    that order is not the order of their ids.

    Scenario: ana sends bo ten tasks, t1 to t10, and bo takes t9, then t10, as `agent/bo`; so its head holds t9 before
    t10, and by id `t10` comes before `t9`. bo pulls `[t10, t9]`, or `[t9, t10, t9]`, at `agent/bo`, and its turn is
    read (§4.6: in the order of the seat's head, each once; §13).

    Expected behavior:
    - the turn's `fetched` is `[t9, t10]`.
    """
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    for p in ("ana", "bo"):
        w, _ = S.take(w, p, "agent", p)
    tasks = []
    for i in range(10):
        w, t = S.send(w, "ana", ANA, BO, "task %d" % i)
        tasks.append(t)
    t9, t10 = tasks[8], tasks[9]
    for t in (t9, t10):
        w, _ = S.take(w, "bo", t, as_seat=BO)
    reg = [b["id"] for b in w.bindings.values() if b["principal"] == "bo"][0]
    w = S.pull(w, "bo", BO, "u", fetch=[t10, t9] if fetch == "the_later_first" else [t9, t10, t9])
    assert sorted([t9, t10]) == [t10, t9]               # their ids sort the other way
    assert S.read(w, {"turn": "u", "registration": reg, "incarnation": 1})["fetched"] == [t9, t10]


# ---- a door opens only on its opener's registration (§3.4) ----
def test_a_door_opens_only_on_its_openers_registration():
    """A door opens on its opener's own registration: an id that names no hold and another's hold are each refused
    `not_holder`, and its opener's own hold that is no registration `not_a_registration`.

    Scenario: bo's `agent/bo` and `agent/bo-2` both hold `review/space`. bo opens a door on `b99`, which names nothing;
    bo opens one on its binding of `review/space`; ana opens one on that binding; and bo opens one on ana's
    registration (§3.4; §8.1: whose before what).

    Expected behavior:
    - bo on `b99`: `not_holder`; bo on its binding: `not_a_registration`; ana on bo's binding: `not_holder`; bo on
      ana's registration: `not_holder`.
    """
    w = two_seats()
    held = [b["id"] for b in w.bindings.values() if b["role"] == "review"][0]
    ana = [b["id"] for b in w.bindings.values() if b["principal"] == "ana"][0]
    assert [code(S.door, w, by, hold) for by, hold in (("bo", "b99"), ("bo", held), ("ana", held), ("bo", ana))] == \
        ["not_holder", "not_a_registration", "not_holder", "not_holder"]


# ---- the owner acts with no seat (§2) ----
def test_the_owners_grant_with_no_seat_is_admitted():
    """The scope's owner acts with no seat: its grant names none, and is admitted.

    Scenario: bo registers `agent/bo`; the owner grants bo `send`, naming no seat (§2).

    Expected behavior:
    - the grant is admitted, and every property holds.
    """
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w, _ = S.take(w, "bo", "agent", "bo")
    w, _ = S.grant(w, "owner", "bo", {"send"})
    assert check(w) == []


# ---- whose before what state (§8.1) ----
def test_whose_comes_before_what_state_for_a_stranger_on_a_closed_task_an_unknown_one_and_a_cost():
    """A stranger is told it is no party to a task, whether the task is open, closed or names nothing; and a cost
    from a party with no power over the meter is `no_power`, whether or not the id names a task.

    Scenario: bo took ana's task `done` and answered it; ana sends bo another task, which waits. cy takes `done`, and
    takes `t99`, which names no task, each as `agent/cy`; cy records a cost on `t99` and on the waiting task; then ana
    is named a recorder of `money`, and records a cost on `t99` (§8.1: whose before what; a take names a task by its
    form).

    Expected behavior:
    - cy's take of the closed task and of `t99` are each refused `not_holder`;
    - cy's costs are each refused `no_power`;
    - ana's cost on `t99` is refused `no_such_fact`.
    """
    w = strangers()
    w, closed = S.send(w, "ana", ANA, BO, "done")
    w, _ = S.take(w, "bo", closed, as_seat=BO)
    w = S.answer(w, "bo", closed, as_seat=BO)
    w, waits = S.send(w, "ana", ANA, BO, "one")
    assert [code(S.take, w, "cy", t, as_seat=CY, task=True) for t in (closed, "t99")] == ["not_holder"] * 2
    assert [code(S.witness, w, "cy", CY, t, meter="money", amount=1) for t in ("t99", waits)] == ["no_power"] * 2
    w = S.rule(w, "owner", "recorders", "money", recorders={"ana"})
    assert code(S.witness, w, "ana", ANA, "t99", meter="money", amount=1) == "no_such_fact"


def test_whose_comes_before_what_state_for_a_stranger_on_a_task_that_waits_at_a_cap():
    """A stranger is told it is no party to a task gated at a cap, where its own agent is told it is gated.

    Scenario: the limit of unattended tasks is 1; ana sends bo two tasks, and the second is gated. cy takes it,
    answers it and refuses it as `agent/cy`; bo answers it and refuses it as `agent/bo` (§6.7, §8.1).

    Expected behavior:
    - cy's take is refused `not_holder`, and its answer and refuse `not_custodian`;
    - bo's answer and refuse are each refused `gated`.
    """
    w = strangers()
    w = S.rule(w, "owner", "limit", unattended=1)
    w, _ = S.send(w, "ana", ANA, BO, "one")
    w, gated = S.send(w, "ana", ANA, BO, "two")
    assert S.read(w, {"task": gated})["position"] == "gated"
    assert code(S.take, w, "cy", gated, as_seat=CY) == "not_holder"
    assert [code(f, w, "cy", gated, as_seat=CY) for f in (S.answer, S.refuse)] == ["not_custodian"] * 2
    assert [code(f, w, "bo", gated, as_seat=BO) for f in (S.answer, S.refuse)] == ["gated"] * 2


def test_whose_comes_before_what_state_for_an_approval_by_one_who_is_no_witness():
    """One who is no witness of a gated act is told `no_power`, whether the act waits or has passed; a witness is
    told the act has closed.

    Scenario: ana sends bo a message gated on bo's approval, and bo approves it, so it passes. cy, no witness, approves
    it before and after the pass, as `agent/cy`; bo approves it again after the pass (§5: until it passes, only its
    author and its witnesses can see it; §8.1: whose before what).

    Expected behavior:
    - cy's approvals are each refused `no_power`;
    - bo's second approval is refused `closed`.
    """
    w = strangers()
    w, gid = S.send(w, "ana", ANA, BO, "x", gate=("approval", {"bo"}))
    passed = S.witness(w, "bo", BO, gid)
    assert [code(S.witness, at, "cy", CY, gid) for at in (w, passed)] == ["no_power"] * 2
    assert code(S.witness, passed, "bo", BO, gid) == "closed"
