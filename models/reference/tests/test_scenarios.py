# SPDX-License-Identifier: Apache-2.0
"""Scenarios, each a test through `kernel/surface.py` alone: places where a sentence had to be read with care, rules
that a faulty implementation could pass, the rows of the text's tables of examples, and further rules, one scenario
each, which name their own sections. §1.5, §3.2, §4.3 to §4.7, §6.3, §6.7, §8.2, §10."""
import pytest

from kernel import surface as S
from kernel.world import Refused

import spec

ANA, BO, CY, DEE = ("agent", "ana"), ("agent", "bo"), ("agent", "cy"), ("agent", "dee")
SEAT = ("review", "space")


def space(places=2, members=("bo", "cy"), **lines):
    """ana, bo, cy and dee attend their agents' seats; each member's seat holds the review seat."""
    w = S.space(**lines)
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "review", places=places, eligible="any")
    regs = {}
    for p in ("ana", "bo", "cy", "dee"):
        w, regs[p] = S.take(w, p, "agent", p)
    for p in members:
        w, _ = S.take(w, p, "review", "space", as_seat=("agent", p))
    return w, regs


def code(fn, *a, **kw):
    with pytest.raises(Refused) as r:
        fn(*a, **kw)
    return r.value.code


def task(w, t):
    return S.read(w, {"task": t})


# ---------------------------------------------------------------- places where a sentence is read with care
def test_an_ask_counts_once_against_the_limit_for_a_pair_with_the_party_it_is_to():
    w, _ = space(**{"limit for a pair": (1, 86400)})
    w, s = S.ask(w, "ana", ANA, BO, "which?", expected=[BO, CY], line={"n": "all"})
    w, _ = S.send(w, "ana", ANA, CY, "to a member the ask is not to")
    assert code(S.send, w, "ana", ANA, BO, "to the party the ask is to") == "pair"


def test_the_senders_message_about_a_copy_under_a_line_joins_it_and_a_question_pauses_it():
    w, _ = space()
    w, s = S.send(w, "ana", ANA, SEAT, "review this", copies=2, line={"n": "all"}, deadline=1000)
    c1 = S.read(w, {"set": s})["copies"][0]
    w, _ = S.take(w, "bo", c1, as_seat=("agent", "bo"))
    w, m = S.send(w, "ana", ANA, SEAT, "and the appendix", about=c1)
    assert S.read(w, {"message": m}) is not None and len(w.tasks) == 2
    w, _ = S.send(w, "bo", BO, ANA, "which appendix?", about=c1, reply_by=500)
    assert task(w, c1)["input_required"]
    w = S.courier(S.tick(w, 1000))
    assert task(w, c1)["position"] == "closed" and S.read(w, {"set": s})["ending"] == "expired"


def test_a_revoked_principals_member_seat_is_answered_by_its_next_principal():
    w, _ = space()
    w, s = S.ask(w, "ana", ANA, ANA, "agree?", expected=[BO, CY], line={"n": "all"})
    w = S.revoke(w, "owner", "bo")
    w, _ = S.take(w, "eve", "agent", "bo")
    w = S.answer(S.answer(w, "eve", s, as_seat=BO), "cy", s, as_seat=CY)
    assert S.read(w, {"set": s})["ending"] == "completed"


def test_an_escalation_to_a_seat_that_parties_hold_makes_it_one_member_nobody_answers_as():
    w, _ = space()
    w, s = S.ask(w, "ana", ANA, DEE, "approve?", expected=[DEE], line={"n": "all"}, deadline=100,
                 default="escalate", escalation=[SEAT])
    w, g = S.send(w, "ana", ANA, CY, "after the approval", gate=("set", s))
    w = S.courier(S.tick(w, 100))
    s2 = S.read(w, {"gated": g})["after"]
    assert s2 != s and S.read(w, {"set": s2})["expected"] == [SEAT]
    assert code(S.answer, w, "bo", s2, as_seat=SEAT) == "not_asked"


def under_a_turn(w, budget, deadline=None):
    """ana gives bo a task R carrying `budget`, which bo takes and pulls in turn `u`."""
    w, r = S.send(w, "ana", ANA, BO, "R", budget=budget, deadline=deadline)
    w, _ = S.take(w, "bo", r, as_seat=("agent", "bo"))
    return S.pull(w, "bo", BO, "u", fetch=[r]), r


def test_a_send_in_a_turn_does_not_name_its_parent_so_a_parent_past_its_deadline_still_gives():
    w, _ = space()
    w, r = under_a_turn(w, {"money": 10}, deadline=100)
    w = S.tick(w, 200)
    w, c = S.send(w, "bo", BO, CY, "part", budget={"money": 3}, turn="u")
    assert task(w, r)["position"] != "closed" and S.read(w, {"budget": r, "meter": "money"})["left"] == 7


def test_the_budget_is_checked_meter_by_meter_in_the_authors_order_overrun_first():
    w, _ = space()
    w, r = under_a_turn(w, {"money": 10, "tokens": 10})
    w = S.witness(w, "bo", BO, r, meter="money", amount=11)
    assert code(S.send, w, "bo", BO, CY, "a", budget={"tokens": 20, "money": 1}, turn="u") == "over_budget"
    assert code(S.send, w, "bo", BO, CY, "b", budget={"money": 1, "tokens": 20}, turn="u") == "overrun"


def test_a_cost_on_a_task_handed_and_not_taken_is_refused_and_lands_no_take():
    w, regs = space()
    w = S.door(w, "bo", regs["bo"])
    w, t = S.send(w, "ana", ANA, BO, "work")
    w = S.courier(w)
    assert code(S.witness, w, "bo", BO, t, meter="money", amount=1) == "no_power"
    assert task(w, t)["custodian"] is None


def test_a_message_of_several_tasks_is_a_repeat_while_any_of_them_is_unattended():
    w, _ = space()
    w, s = S.send(w, "ana", ANA, SEAT, "same words", copies=2)
    w, _ = S.take(w, "bo", s[0], as_seat=("agent", "bo"))
    assert code(S.send, w, "ana", ANA, SEAT, "same words") == "repeat"


def test_a_turn_pulled_at_a_seat_that_parties_hold_is_not_open_at_the_agents_seat():
    w, _ = space()
    w, t = S.send(w, "ana", ANA, SEAT, "for the team")
    w, _ = S.take(w, "bo", t, as_seat=("agent", "bo"))
    w = S.pull(w, "bo", SEAT, "u", fetch=[t])
    w, c = S.send(w, "bo", BO, CY, "said nothing of a turn")
    assert task(w, c)["parent"] is None


def test_an_assign_of_a_seat_that_is_not_an_agents_names_a_principal_whose_agent_seat_takes_it():
    w, _ = space()
    w = S.rule(w, "owner", "role", "desk", eligible="registrant")
    w = S.assign(w, "owner", "desk", "front", "cy")
    assert code(S.take, w, "dee", "desk", "front", as_seat=DEE) == "not_eligible"
    w, b = S.take(w, "cy", "desk", "front", as_seat=CY)
    assert S.read(w, {"hold": b})["holder"] == CY


def test_a_grantee_may_witness_its_grantors_own_act():
    w, _ = space()
    w, gr = S.grant(w, "ana", "bo", {"send"}, as_seat=ANA)
    w, g = S.send(w, "ana", ANA, CY, "needs bo's", gate=("approval", {"bo"}))
    w = S.witness(w, "bo", BO, g)
    assert S.read(w, {"gated": g})["state"] == "passed"


def test_only_an_amend_moves_a_tasks_generation():
    w, _ = space(unattended=1, share=1)
    w, t1 = S.send(w, "ana", ANA, BO, "one")
    w, t2 = S.send(w, "cy", CY, BO, "two")
    w, _ = S.take(w, "bo", t1, as_seat=("agent", "bo"))
    w = S.courier(w)
    w = S.amend(w, "ana", t1, task(w, t1)["deadline"] + 10, as_seat=("agent", "ana"))
    assert task(w, t1)["generation"] == 2 and task(w, t2)["generation"] == 1


def test_a_revoked_principal_takes_nothing_again():
    w, _ = space()
    w = S.revoke(w, "owner", "dee")
    assert code(S.take, w, "dee", "agent", "dee") == "revoked"


def test_an_ask_of_one_member_under_a_line_is_admitted():
    w, _ = space()
    w, s = S.ask(w, "ana", ANA, BO, "yes?", expected=[BO], line={"n": 1})
    assert S.read(w, {"set": s})["open"]


def test_attend_completes_no_task_that_was_given_back_after_its_fetch():
    w, regs = space()
    w = S.door(w, "bo", regs["bo"])
    w, t = S.send(w, "ana", ANA, BO, "work")
    w = S.reply(S.courier(w), regs["bo"], t, "taken")
    w = S.cursor(S.pull(w, "bo", BO, "u", fetch=[t]), "bo", t)
    w = S.attend(S.release(w, "bo", t, as_seat=("agent", "bo")), "bo", BO, "u")
    assert task(w, t)["position"] != "closed" and task(w, t)["custodian"] is None


# ---------------------------------------------------------------- rules that a faulty implementation could pass
def test_the_parent_held_check_comes_before_hops_after_a_release():
    w, _ = space(places=3, members=("bo", "cy", "dee"), hops=1)
    w, t = S.send(w, "ana", ANA, BO, "work", budget={"money": 5})
    w, _ = S.take(w, "bo", t, as_seat=("agent", "bo"))
    w = S.release(S.pull(w, "bo", BO, "u", fetch=[t]), "bo", t, as_seat=("agent", "bo"))
    assert code(S.send, w, "bo", BO, CY, "onward", budget={"money": 1}, turn="u") == "not_custodian"


def test_a_principal_that_released_its_copy_may_take_another_and_one_whose_copy_ended_may_not():
    w, _ = space(places=3, members=("bo", "cy", "dee"))
    w, s = S.send(w, "ana", ANA, SEAT, "two reviews", copies=3, line={"n": 2}, deadline=100)
    t1, t2, t3 = S.read(w, {"set": s})["copies"]
    w, _ = S.take(w, "bo", t1, as_seat=("agent", "bo"))
    w = S.refuse(w, "bo", t1, as_seat=("agent", "bo"))
    assert code(S.take, w, "bo", t2, as_seat=("agent", "bo")) == "one_copy_each"
    w, _ = S.take(w, "cy", t2, as_seat=("agent", "cy"))
    w = S.release(w, "cy", t2, as_seat=("agent", "cy"))
    w, _ = S.take(w, "cy", t3, as_seat=("agent", "cy"))
    assert task(w, t3)["custodian"] == "cy"


def test_a_late_courier_runs_a_questions_clock_again_and_then_expires_the_task_in_one_pass():
    w, _ = space()
    w, t = S.send(w, "ana", ANA, BO, "work", deadline=20)
    w, _ = S.take(w, "bo", t, as_seat=("agent", "bo"))
    w, _ = S.send(w, "bo", BO, ANA, "which part?", about=t, reply_by=10)
    w = S.courier(S.tick(w, 35))
    assert task(w, t)["ending"] == "expired"


def test_a_question_whose_time_ran_out_moves_the_deadline_before_the_deadline_is_read():
    w, _ = space()
    w, t = S.send(w, "ana", ANA, BO, "work", deadline=20)
    w, _ = S.take(w, "bo", t, as_seat=("agent", "bo"))
    w, _ = S.send(w, "bo", BO, ANA, "which part?", about=t, reply_by=30)
    w = S.courier(S.tick(w, 25))
    assert task(w, t)["position"] != "closed" and task(w, t)["deadline"] == 40


def test_a_deadline_that_frees_a_place_lets_a_gated_task_start_in_the_same_pass():
    w, _ = space(unattended=1, share=1)
    w, t1 = S.send(w, "ana", ANA, BO, "one", deadline=10)
    w, t2 = S.send(w, "cy", CY, BO, "two")
    assert task(w, t2)["position"] == "gated"
    w = S.courier(S.tick(w, 10))
    assert task(w, t1)["ending"] == "expired" and task(w, t2)["position"] != "gated"


def test_a_gated_task_whose_deadline_has_passed_expires_and_never_starts():
    w, _ = space(unattended=1, share=1)
    w, t1 = S.send(w, "ana", ANA, BO, "one")
    w, t2 = S.send(w, "cy", CY, BO, "two", deadline=10)
    w = S.tick(w, 5)
    w, _ = S.take(w, "bo", t1, as_seat=("agent", "bo"))
    w = S.report(w, "bo", t1, completion=True, as_seat=("agent", "bo"))
    assert task(w, t2)["position"] == "gated"
    w = S.courier(S.tick(w, 5))
    assert task(w, t2)["ending"] == "expired"
    assert not [e for e in w.entries if e["act"] == "pass" and {"kind": "task", "id": t2} in e["effects"]]


def test_an_empty_asserted_value_is_no_value():
    """A value asserted empty is no value, so the guards count its principal alone.

    Scenario: `svc1` and `svc2` attend every run's seat (`workflow/run`, by prefix) and bo attends `agent/bo`, under
    a cap of 8 unattended tasks and a share of a quarter, the guards counting by the attribute `run` (§6.7, §10).
    `svc1` sends bo three tasks as `workflow/run/c`: the first asserts `run` as the empty string, the second as none,
    the third asserts nothing.

    Expected behavior:
    - the third task is gated: all three count as `svc1`'s own, and its share is full.
    """
    w = S.space()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "workflow", scope="key", eligible="any", match="prefix", places=2)
    w, _ = S.take(w, "svc1", "workflow", "run")
    w, _ = S.take(w, "svc2", "workflow", "run")
    w, _ = S.take(w, "bo", "agent", "bo")
    w = S.rule(w, "owner", "limit", **{"unattended": 8, "share": 0.25})
    w = S.rule(w, "owner", "count_by", "run")
    run = ("workflow", "run/c")
    w, _ = S.send(w, "svc1", run, BO, "one", asserted={"run": ""})
    w, _ = S.send(w, "svc1", run, BO, "two", asserted={"run": None})
    w, t = S.send(w, "svc1", run, BO, "three")                        # all three are svc1 itself: its share is full
    assert S.read(w, {"task": t})["position"] == "gated"


def test_a_tasks_own_deadline_does_not_run_while_its_question_is_open():
    """A task's own deadline does not run while its question is open.

    Scenario: ana sends bo a task due at 100, which bo takes. At 50 bo asks ana which part, about the task, with a
    reply due by 500, so the question pauses the task until 150, the task's own length. The courier passes at 120,
    past the deadline the task was sent with (§4.3).

    Expected behavior:
    - the task reads `input-required`;
    - it has no ending.
    """
    w = S.space()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    for p in ("ana", "bo"):
        w, _ = S.take(w, p, "agent", p)
    w, t = S.send(w, "ana", ("agent", "ana"), BO, "the work", deadline=100)
    w, _ = S.take(w, "bo", t, as_seat=BO)
    w, _ = S.send(S.tick(w, 50), "bo", BO, ("agent", "ana"), "which part?", about=t, reply_by=500)   # open until 150,
    w = S.courier(S.tick(w, 70))                                      # the task's own length; at 120, past the deadline
    assert S.read(w, {"task": t})["position"] == "input-required"
    assert S.read(w, {"task": t})["ending"] is None


def test_the_limit_for_a_pair_counts_seats():
    """The limit for a pair counts the pair of seats, so one principal's two seats are two senders.

    Scenario: ana attends `agent/ana` and `agent/ana-2`, and bo attends `agent/bo`, under a limit for a pair of one
    message a day. ana sends bo one message from each of her seats, then a third from `agent/ana` (§6.7).

    Expected behavior:
    - the task that the second message opens, from her other seat, has no ending;
    - the third message, from a seat that already sent one, is refused `pair`.
    """
    w = S.space()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    for p, point in (("ana", "ana"), ("ana", "ana-2"), ("bo", "bo")):
        w, _ = S.take(w, p, "agent", point)
    w = S.rule(w, "owner", "limit", **{"limit for a pair": (1, 86400)})
    w, _ = S.send(w, "ana", ("agent", "ana"), BO, "one")
    w, t = S.send(w, "ana", ("agent", "ana-2"), BO, "two")            # another seat: another pair
    assert S.read(w, {"task": t})["ending"] is None
    assert code(S.send, w, "ana", ("agent", "ana"), BO, "three") == "pair"


# ---------------------------------------------------------------- the tables of examples
def test_every_row_of_the_texts_tables_of_examples():
    """The rows are written by `tables/examples.py` by running the model; run here inside a test."""
    tables = spec.generated("examples")
    spec_text = spec.text()
    assert all(text in spec_text for text in tables.values())


# ---------------------------------------------------------------- further rules, one scenario each
def test_a_heartbeat_on_a_binding_is_taken_from_any_principal_that_attends_the_seat_that_holds_it():
    """A heartbeat on a binding is taken from any principal that attends the seat that holds it, and from no other; a
    heartbeat on a registration, from its own principal alone.

    Scenario: `agent` declared with two places, and `lock` and `runner`, the second's seats its keys, each with a lease
    of 100 seconds that work or a heartbeat breaks. ana and bo each register `agent/k1`, and cy `agent/cy`; ana binds
    `lock/x` as `agent/k1`, and registers `runner/r1`. At 60 seconds bo, who attends `agent/k1` and did not take the
    binding, sends a heartbeat that names it, and one that names ana's registration of `runner/r1`; the courier
    passes at 120 seconds. At 150 seconds cy, who attends no seat that holds the binding, sends a heartbeat that names
    it, and the courier passes at 170 seconds (§3.1, §3.2).

    Expected behavior:
    - at 120 seconds the binding is live, 60 after bo's heartbeat;
    - at 120 seconds ana's registration of `runner/r1` has lapsed, due at 100, which bo's heartbeat did not renew;
    - at 170 seconds the binding has lapsed, due at 160, 100 after bo's heartbeat.
    """
    w = S.space()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any", places=2)
    w = S.rule(w, "owner", "role", "lock", eligible="any", lease=100)
    w = S.rule(w, "owner", "role", "runner", scope="key", eligible="any", lease=100)
    for p, point in (("ana", "k1"), ("bo", "k1"), ("cy", "cy")):
        w, _ = S.take(w, p, "agent", point)
    w, b = S.take(w, "ana", "lock", "x", as_seat=("agent", "k1"))
    w, runner = S.take(w, "ana", "runner", "r1")
    w = S.courier(S.tick(S.heartbeat(S.heartbeat(S.tick(w, 60), "bo", b), "bo", runner), 60))
    ended = ("live", "ended", "ended_at")
    assert S.read(w, {"hold": b})["live"]
    assert {k: S.read(w, {"hold": runner})[k] for k in ended} == {"live": False, "ended": "lapsed", "ended_at": 100}
    w = S.courier(S.tick(S.heartbeat(S.tick(w, 30), "cy", b), 20))
    assert {k: S.read(w, {"hold": b})[k] for k in ended} == {"live": False, "ended": "lapsed", "ended_at": 160}


@pytest.mark.parametrize("act", ["answer", "completion report", "refuse", "release", "take of the amendment"])
def test_an_act_on_a_task_by_its_holder_is_work_that_renews_the_lease_of_the_binding_it_is_made_under(act):
    """An answer, a completion report, a refuse, a release and a take of an amendment are each work under the binding
    they are made under, and renew its lease.

    Scenario: ana and bo attend their agents' seats, and `review` is declared with a lease of 100 seconds that work
    breaks; bo's seat binds `review/space`. ana sends a task to `review/space`, which bo takes as `agent/bo` at once,
    and at 50 seconds she offers an earlier deadline for it. At 60 seconds bo makes one act on the task as `agent/bo`,
    and the courier passes at 130 seconds, 130 after the take and 70 after the act (§3.2). What varies is the act: an
    answer, a completion report, a refuse, a release, or a take of the amendment offered.

    Expected behavior:
    - the binding is live, whichever the act.
    """
    w = S.space()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "review", eligible="any", lease=100)
    for p in ("ana", "bo"):
        w, _ = S.take(w, p, "agent", p)
    w, b = S.take(w, "bo", "review", "space", as_seat=BO)
    w, t = S.send(w, "ana", ANA, SEAT, "review this", deadline=1000)
    w, _ = S.take(w, "bo", t, as_seat=BO)
    w = S.tick(S.amend(S.tick(w, 50), "ana", t, 900, as_seat=ANA), 10)
    if act == "answer":
        w = S.answer(w, "bo", t, as_seat=BO)
    elif act == "completion report":
        w = S.report(w, "bo", t, completion=True, as_seat=BO)
    elif act == "refuse":
        w = S.refuse(w, "bo", t, as_seat=BO)
    elif act == "release":
        w = S.release(w, "bo", t, as_seat=BO)
    else:
        w, _ = S.take(w, "bo", t, as_seat=BO, amend=True)
    w = S.courier(S.tick(w, 70))
    assert S.read(w, {"hold": b})["live"]


def test_an_answer_naming_a_set_as_a_seat_its_author_does_not_attend_or_as_none_is_refused_for_the_set():
    """An answer naming a set, made as a seat its author does not attend or as no seat, is refused for what the set
    is, or for the member seat it names.

    Scenario: ana, bo and cy attend their agents' seats, and bo's holds `review/space`. ana sends two copies to
    `review/space` under the line `one`, which opens a set of copies, and asks `agent/bo`, expecting `agent/bo` and
    `agent/cy`. cy answers the set of copies as `agent/bo`, a seat cy does not attend; answers the ask as `agent/zed`,
    a seat cy does not attend and no member of its expected set; and answers the ask stating no seat (§4.7, §8.1).

    Expected behavior:
    - the answer of the set of copies is refused `answer_a_copy`;
    - the answer of the ask as `agent/zed` is refused `not_asked`;
    - the answer of the ask that states no seat is refused `not_asked`.
    """
    w, _ = space(places=2, members=("bo",))
    w, copies = S.send(w, "ana", ANA, SEAT, "one of two", copies=2, line={"n": 1})
    w, asked = S.ask(w, "ana", ANA, BO, "which?", expected=[BO, CY], line={"n": "all"})
    assert code(S.answer, w, "cy", copies, as_seat=BO) == "answer_a_copy"
    assert code(S.answer, w, "cy", asked, as_seat=("agent", "zed")) == "not_asked"
    assert code(S.answer, w, "cy", asked) == "not_asked"


def test_an_answer_naming_a_set_as_a_seat_whose_registration_ends_on_its_way_is_refused_for_the_set():
    """An answer naming a set, made as a seat whose registration ends on the act's way, is refused for what the set
    is, or for the member seat it names.

    Scenario: `runner` declared, whose seats are its keys, with a lease of 100 seconds that work or a heartbeat breaks;
    ana, bo and cy attend their agents' seats, bo's holds `review/space`, and cy registers `runner/cy`. ana sends two
    copies to `review/space` under the line `one`, and asks `agent/bo`, expecting `agent/bo` alone. At 200 seconds,
    with no courier since, cy answers the set of copies as `runner/cy`, and the ask as `runner/cy`, no member of its
    expected set (§4.7, §8.1).

    Expected behavior:
    - the answer of the set of copies is refused `answer_a_copy`;
    - the answer of the ask is refused `not_asked`.
    """
    w, _ = space(places=2, members=("bo",))
    w = S.rule(w, "owner", "role", "runner", scope="key", eligible="any", lease=100)
    w, _ = S.take(w, "cy", "runner", "cy")
    w, copies = S.send(w, "ana", ANA, SEAT, "one of two", copies=2, line={"n": 1})
    w, asked = S.ask(w, "ana", ANA, BO, "which?", expected=[BO], line={"n": "all"})
    w = S.tick(w, 200)
    assert code(S.answer, w, "cy", copies, as_seat=("runner", "cy")) == "answer_a_copy"
    assert code(S.answer, w, "cy", asked, as_seat=("runner", "cy")) == "not_asked"
