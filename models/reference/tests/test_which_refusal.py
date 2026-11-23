# SPDX-License-Identifier: Apache-2.0
"""Which refusal an act gets when it breaks several checks (§8.1): the id first; then the seat acted as; the lookups;
the act's own shape; its parent and turn (§10), the guard on hops last among them; the guards on messages, repeats,
the rate, the burst and the limit for a pair, in that order; the caps; and the budget (§1.5). Admission stops at the
first that refuses. A take checks the seat it is made as before anything is brought up to date, and again first at
its decision, where what fell due on its way may have ended its attending. Each test breaks two checks or more and is
refused by the first, and a take's test says what its refusal keeps of what fell due."""
import pytest

from kernel import surface as S
from seats import set_lines, hold_seat, seat_of
from kernel import door as D, holds as H, meters as M, tasks as T
from kernel.world import Refused, World

ANA, BO, CY = ("agent", "ana"), ("agent", "bo"), ("agent", "cy")
SEAT = ("review", "space")


def space(**lines):
    """ana, bo and cy attend their agents' seats; bo's and cy's seats each hold the review seat."""
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "review", places=2, eligible="any")
    regs = {}
    for p in ("ana", "bo", "cy"):
        w, regs[p] = H.take(w, p, "agent", p)
    for p in ("bo", "cy"):
        w, _ = H.take(w, p, "review", "space", as_seat=("agent", p))
    w = set_lines(w, lines)
    return w, regs


def code(fn, *a, **kw):
    with pytest.raises(Refused) as r:
        fn(*a, **kw)
    return r.value.code


def under_a_turn(w, budget=None):
    """ana gives bo a task (with a budget, if any), which bo takes and pulls in turn `u`."""
    if budget:
        w, t = M.send_under(w, "ana", ANA, BO, "work", budget)
    else:
        w, t = T.send(w, "ana", ANA, BO, "work")
    return D.pull(T.take_task(w, "bo", t, via="agent"), "bo", BO, "u", fetch=[t]), t


def test_the_id_comes_before_the_seat_acted_as():
    w, regs = space()
    w, t = T.send(w, "ana", ANA, BO, "hello", id="i1")
    w = (lambda _w: S.release(_w, "ana", regs["ana"], as_seat=hold_seat(_w, regs["ana"])))(w)                           # ana no longer attends its seat
    w2, again = T.send(w, "ana", ANA, BO, "hello", id="i1")         # a retry: what was recorded, before anything else
    assert again == t
    assert code(T.send, w, "ana", ANA, BO, "reworded", id="i1") == "id_conflict"


def test_the_seat_acted_as_comes_before_a_lookup_that_missed():
    w, _ = space()
    assert code(T.send, w, "ana", BO, ("agnet", "cy"), "x") == "not_holder"


def test_a_lookup_that_missed_comes_before_the_acts_shape():
    w, _ = space()
    assert code(T.send, w, "ana", ANA, ("agnet", "cy"), "x", copies=2, line={"n": 3}) == "undeclared"


def test_the_acts_shape_comes_before_its_turn():
    w, _ = space()
    assert code(T.send, w, "ana", ANA, SEAT, "x", copies=2, line={"n": 3}, turn="none-such") == "line_past_copies"


def test_the_turn_comes_before_the_guards_on_messages():
    w, _ = space(burst=(1, 60))
    w, _ = T.send(w, "ana", ANA, BO, "one")
    assert code(T.send, w, "ana", ANA, CY, "two", turn="none-such") == "no_such_turn"


def test_hops_come_before_repeats():
    w, _ = space(hops=1)
    w, t = under_a_turn(w)
    w2 = w
    assert code(T.send, w2, "bo", BO, CY, "onward", turn="u") == "hops"


def test_repeats_come_before_the_rate():
    w, _ = space(rate=(1, 3600))
    w, _ = T.send(w, "ana", ANA, BO, "the same")
    assert code(T.send, w, "ana", ANA, BO, "the same") == "repeat"


def test_the_rate_comes_before_the_burst():
    w, _ = space(rate=(1, 3600), burst=(1, 60))
    w, _ = T.send(w, "ana", ANA, BO, "one")
    assert code(T.send, w, "ana", ANA, CY, "two") == "rate"


def test_the_burst_comes_before_the_limit_for_a_pair():
    w, _ = space(burst=(1, 60), pair=(1, 86400))
    w, _ = T.send(w, "ana", ANA, BO, "one")
    assert code(T.send, w, "ana", ANA, BO, "two") == "burst"


def test_the_limit_for_a_pair_comes_before_the_caps():
    w, _ = space(pair=(1, 86400), unattended_cap=1, gated_cap=0)
    w, _ = T.send(w, "ana", ANA, BO, "one")
    assert code(T.send, w, "ana", ANA, BO, "two") == "pair"


def test_the_caps_come_before_the_budget():
    w, _ = space()
    w, t = under_a_turn(w, budget={"money": 5})
    w = S.rule(w, "owner", "limit", **{'unattended': 0, 'gated': 0})
    assert code(M.send_under, w, "bo", BO, CY, "too much", {"money": 9}, turn="u") == "cap"


def test_the_parent_held_check_comes_before_hops():
    w, _ = space(hops=1)
    w, t = under_a_turn(w, budget={"money": 5})
    w = T.release_task(w, "bo", t)
    assert code(M.send_under, w, "bo", BO, CY, "onward", {"money": 1}, turn="u") == "not_custodian"


def test_at_one_address_the_cap_of_unattended_tasks_comes_before_the_share():
    w, _ = space(unattended_cap=2, gated_cap=100, share=0.5)
    w, _ = T.send(w, "ana", ANA, BO, "ana's")
    w, _ = T.send(w, "cy", CY, BO, "cy's")
    w, t = T.send(w, "ana", ANA, BO, "past both")
    assert w.tasks[t]["gated"] == "cap"


def test_at_one_address_the_cap_of_gated_tasks_comes_before_the_share():
    w, _ = space(unattended_cap=0, gated_cap=2, share=0.5)
    w, _ = T.send(w, "cy", CY, BO, "cy's")
    w, _ = T.send(w, "ana", ANA, BO, "ana's")
    assert code(T.send, w, "ana", ANA, BO, "past both") == "cap"


def test_a_selections_repeated_seats_come_before_its_size():
    w, _ = space(selection_cap=1)
    assert code(T.send_each, w, "ana", ANA, [BO, BO], "twice") == "selection_repeats"


def test_copies_against_places_come_before_the_line():
    w, _ = space()
    assert code(T.send, w, "ana", ANA, SEAT, "x", copies=3, line={"n": 4}) == "more_copies_than_places"


def test_a_selections_repeated_seats_come_before_its_line():
    w, _ = space()
    assert code(T.send_each, w, "ana", ANA, [BO, BO], "twice", line={"n": 0}) == "selection_repeats"


def test_an_asks_line_comes_before_its_turn():
    w, _ = space()
    assert code(T.ask, w, "ana", ANA, BO, "q", expected=[BO, CY], line={"n": 3}, turn="none-such") == "line_past_copies"


def test_a_plans_turn_comes_before_repeats():
    w, _ = space()
    w, _ = T.plan_send(w, "ana", ANA, [BO, CY], "the notice")
    assert code(T.plan_send, w, "ana", ANA, [BO, CY], "the notice", turn="none-such") == "no_such_turn"


def test_a_plan_is_refused_by_hops_when_it_is_made():
    w, _ = space(hops=1)
    w, t = under_a_turn(w)
    assert code(T.plan_send, w, "bo", BO, [CY, ANA], "onward", turn="u") == "hops"


# ---- a take asks its seat before anything is brought up to date, and before its role and incarnation (§8.1) ----
def test_a_take_is_refused_for_the_seat_it_is_made_as_before_anything_is_due_and_before_its_incarnation():
    """A take made as a seat its principal does not attend is refused `not_holder` before anything is brought up to
    date and before the incarnation it presents is read; made as a seat it attends, it is refused `superseded`.

    Scenario: `agent` declared, and `lock` with a term of 100 seconds; ana registers `agent/ana`, and bo registers
    `agent/bo` and binds `lock/x` as that seat. At once ana and then bo take `lock/x` as `agent/bo`, each presenting the
    incarnation 0, below the binding's generation 1. At 200 seconds, with no courier since, when the binding is past its
    term, ana takes `lock/x` as `agent/bo` again (§3.3, §8.1).

    Expected behavior:
    - ana's take, as a seat she does not attend, is refused `not_holder`;
    - bo's take, as the seat he attends, is refused `superseded`;
    - at 200 seconds ana's take is refused `not_holder`, and its refusal records nothing on its way: the binding past
      its term is not ended by it.
    """
    w = S.space()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "lock", eligible="any", term=100)
    for p in ("ana", "bo"):
        w, _ = S.take(w, p, "agent", p)
    w, _ = S.take(w, "bo", "lock", "x", as_seat=BO)
    assert code(S.take, w, "ana", "lock", "x", as_seat=BO, presenting=0) == "not_holder"
    assert code(S.take, w, "bo", "lock", "x", as_seat=BO, presenting=0) == "superseded"
    with pytest.raises(Refused) as late:
        S.take(S.tick(w, 200), "ana", "lock", "x", as_seat=BO)
    assert (late.value.code, late.value.world) == ("not_holder", None)


def test_a_take_is_refused_for_the_seat_it_is_made_as_before_its_role():
    """A take of a role that is not declared, made as a seat its principal does not attend, is refused `not_holder`:
    the seat it is made as comes before the lookup of the role it names.

    Scenario: `agent` declared; ana registers `agent/ana`, and bo `agent/bo`. With nothing due, ana takes `lokc/x`, of
    a role that is not declared, as `agent/bo` (§2, §8.1).

    Expected behavior:
    - ana's take is refused `not_holder`.
    """
    w = S.space()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    for p in ("ana", "bo"):
        w, _ = S.take(w, p, "agent", p)
    assert code(S.take, w, "ana", "lokc", "x", as_seat=BO) == "not_holder"


def lapsing():
    """Returns the space at 120 seconds, when cy's registration of `runner/cy` is past its lease and di's is not."""
    w = S.space()
    w = S.rule(w, "owner", "role", "runner", scope="key", eligible="any", places=2, lease=100)
    w = S.rule(w, "owner", "role", "lock", eligible="any")
    w, runner = S.take(w, "cy", "runner", "cy")
    w, _ = S.take(w, "cy", "lock", "y", as_seat=("runner", "cy"))
    w, _ = S.take(S.tick(w, 50), "di", "runner", "cy")
    return S.tick(w, 70), runner


def test_a_take_whose_registration_ends_on_its_way_is_refused_for_its_seat_before_its_role():
    """A take made as a seat whose registration ends on its way is refused `not_holder` once that end is recorded,
    before the role it names is looked up.

    Scenario: `runner` declared, whose seats are its keys, with two places and a lease of 100 seconds, and `lock`; cy
    registers `runner/cy` and binds `lock/y` as that seat, and at 50 seconds di registers `runner/cy` too. At 120
    seconds, with no courier since, when cy's registration is past its lease and di's is not, cy takes `lokc/y`, of a
    role that is not declared, as `runner/cy` (§3.2, §8.1).

    Expected behavior:
    - cy's take is refused `not_holder`, and its refusal keeps the end of cy's registration, `lapsed`.
    """
    w, runner = lapsing()
    with pytest.raises(Refused) as r:
        S.take(w, "cy", "lokc", "y", as_seat=("runner", "cy"))
    assert (r.value.code, S.read(r.value.world, {"hold": runner})["ended"]) == ("not_holder", "lapsed")


def test_a_take_whose_registration_ends_on_its_way_is_refused_for_its_seat_before_its_incarnation():
    """A take made as a seat whose registration ends on its way is refused `not_holder` once that end is recorded,
    before the incarnation it presents is read.

    Scenario: `runner` declared, whose seats are its keys, with two places and a lease of 100 seconds, and `lock`; cy
    registers `runner/cy` and binds `lock/y` as that seat, at generation 1, and at 50 seconds di registers `runner/cy`
    too. At 120 seconds, with no courier since, when cy's registration is past its lease and di's is not, cy takes
    `lock/y` as `runner/cy` presenting the incarnation 0 (§3.2, §3.3, §8.1).

    Expected behavior:
    - cy's take is refused `not_holder`, and its refusal keeps the end of cy's registration, `lapsed`.
    """
    w, runner = lapsing()
    with pytest.raises(Refused) as r:
        S.take(w, "cy", "lock", "y", as_seat=("runner", "cy"), presenting=0)
    assert (r.value.code, S.read(r.value.world, {"hold": runner})["ended"]) == ("not_holder", "lapsed")


def test_a_take_of_a_task_whose_registration_ends_on_its_way_is_refused_for_its_seat_before_the_tasks_close():
    """A take of a task made as a seat whose registration ends on its way is refused `not_holder` once that end is
    recorded, before the task's own checks: its close, past its deadline, among them.

    Scenario: `agent` declared, and `runner`, whose seats are its keys, with two places and a lease of 100 seconds; ana
    registers `agent/ana` and bo `runner/bo`, and ana sends bo a task due in 50 seconds; at 50 seconds di registers
    `runner/bo` too. At 120 seconds, with no courier since, when the task is past its deadline and bo's registration
    past its lease, bo takes the task as `runner/bo` (§4.4, §8.1).

    Expected behavior:
    - bo's take is refused `not_holder`, and its refusal keeps the end of bo's registration, `lapsed`, and the task's
      end, `expired`.
    """
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "runner", scope="key", eligible="any", places=2, lease=100)
    w, _ = S.take(w, "ana", "agent", "ana")
    w, runner = S.take(w, "bo", "runner", "bo")
    w, t = S.send(w, "ana", ANA, ("runner", "bo"), "work", deadline=50)
    w, _ = S.take(S.tick(w, 50), "di", "runner", "bo")
    with pytest.raises(Refused) as r:
        S.take(S.tick(w, 70), "bo", t, as_seat=("runner", "bo"))
    kept = (S.read(r.value.world, {"hold": runner})["ended"], S.read(r.value.world, {"task": t})["ending"])
    assert (r.value.code, kept) == ("not_holder", ("lapsed", "expired"))
