# SPDX-License-Identifier: Apache-2.0
"""Scenarios, each a test through `kernel/surface.py` alone that names the sections it holds: places where a sentence
had to be read with care, rules that a faulty implementation could pass, the rows of the text's tables of examples, and
what the model decides where the text says less than it does."""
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


# ---------------------------------------------------------------- entries, holds and names: what the model decides
def test_a_long_names_nearest_values_set_no_character_aside():
    """The nearest valid values of a name of 200 characters or more are found as a short name's are.

    Scenario: the owner declares a role named `q` and 209 `r`s. bo takes a seat of the role named 209 `r`s and `q`,
    which is not declared. The two names have a block of 209 characters in common, so their ratio is above 0.6 by
    Ratcliff and Obershelp's method, which sets no character aside (§8.1).

    Expected behavior:
    - the take is refused `undeclared`, with the declared role as its one nearest value.
    """
    w, _ = space(members=())
    declared = "q" + "r" * 209
    w = S.rule(w, "owner", "role", declared)
    with pytest.raises(Refused) as r:
        S.take(w, "bo", "r" * 209 + "q", "x", as_seat=BO)
    assert (r.value.code, r.value.details["candidates"]) == ("undeclared", [declared])


def test_a_holds_generation_never_repeats_at_its_seat():
    """A hold begun at a seat takes one more than the highest generation begun there, a new start's included.

    Scenario: bo attends `agent/bo`, at generation 1, and takes it again presenting no incarnation, a new start. bo
    then releases the registration and takes the seat once more, a hold of its own (§3.3, rule 3).

    Expected behavior:
    - the new start reads generation 2;
    - the hold taken after the release reads generation 3.
    """
    w, _ = space(members=())
    w, again = S.take(w, "bo", "agent", "bo")
    assert S.read(w, {"hold": again})["generation"] == 2
    w = S.release(w, "bo", again, as_seat=BO)
    w, third = S.take(w, "bo", "agent", "bo")
    assert S.read(w, {"hold": third})["generation"] == 3


def test_a_record_over_a_task_is_named_by_its_entry_and_read():
    """A record over a task is named by the entry of the `witness` that made it, and is read as a fact.

    Scenario: the agents' role carries the power to witness. ana sends bo a task, and dee, who never held it, witnesses
    it: a record over the task (§1.1, §1.2, §6.3, §13).

    Expected behavior:
    - the witness's entry names the task, then the record;
    - the record reads the task it is over, dee as its witness, and that it counts.
    """
    w = S.space()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any", carries=("witness",))
    for p in ("ana", "bo", "dee"):
        w, _ = S.take(w, p, "agent", p)
    w, t = S.send(w, "ana", ANA, BO, "the report")
    w = S.witness(w, "dee", DEE, t)
    effects = w.entries[-1]["effects"]
    assert [f["kind"] for f in effects] == ["task", "record"] and effects[0]["id"] == t
    assert S.read(w, {"record": effects[1]["id"]}) == {"task": t, "witness": "dee", "counts": True}


def test_equal_nearest_values_come_in_descending_canonical_form_and_one_form_keeps_its_first_name():
    """Equal nearest values come in descending order of their canonical forms, and one form keeps its first name.

    Scenario: the owner declares the roles `abce`, `abcf` and `abcg`, each as near to `abcd` as the others, and the
    roles `Desk` and `desk`, which have one canonical form. bo takes a seat of `abcd`, and then one of `dsk`, neither
    declared (§8.1).

    Expected behavior:
    - the take of `abcd` is refused `undeclared`, its nearest values `abcg`, `abcf` and `abce`, in that order;
    - the take of `dsk` is refused `undeclared`, its one nearest value `Desk`, the first of the two names in order.
    """
    w, _ = space(members=())
    for role in ("abce", "abcf", "abcg", "Desk", "desk"):
        w = S.rule(w, "owner", "role", role)
    found = []
    for missed in ("abcd", "dsk"):
        with pytest.raises(Refused) as r:
            S.take(w, "bo", missed, "x", as_seat=BO)
        found.append((r.value.code, r.value.details["candidates"]))
    assert found == [("undeclared", ["abcg", "abcf", "abce"]), ("undeclared", ["Desk"])]


def test_the_overruns_of_one_step_follow_their_budgets_in_the_order_given_then_their_meters():
    """The overruns one step records follow the budgets in the order they were given, each in its meters' order.

    Scenario: ana gives bo a task with a budget of 5 tokens and 5 money, stated in that order; in its turn bo gives cy
    a part with the same budget, and in hers cy gives dee a part of that. dee records a cost of 9 on each meter, cy
    completes her part while dee's is open, and then dee completes his. His ending moves what was used under it into
    both budgets above, past each (§1.5).

    Expected behavior:
    - dee's completion records its `report`, the task's `end`, then the overruns of ana's task on tokens and on money,
      then of cy's task on tokens and on money.
    """
    w, _ = space(members=())
    budget = {"tokens": 5, "money": 5}
    w, first = S.send(w, "ana", ANA, BO, "the work", budget=budget)
    w, _ = S.take(w, "bo", first, as_seat=BO)
    w, second = S.send(S.pull(w, "bo", BO, "u1", fetch=[first]), "bo", BO, CY, "a part", budget=budget, turn="u1")
    w, _ = S.take(w, "cy", second, as_seat=CY)
    w, third = S.send(S.pull(w, "cy", CY, "u2", fetch=[second]), "cy", CY, DEE, "a part of it", budget=budget,
                      turn="u2")
    w, _ = S.take(w, "dee", third, as_seat=DEE)
    for meter in ("tokens", "money"):
        w = S.witness(w, "dee", DEE, third, meter=meter, amount=9)
    w = S.report(w, "cy", second, completion=True, as_seat=CY)
    n = len(w.entries)
    w = S.report(w, "dee", third, completion=True, as_seat=DEE)
    assert [(e["act"], e["effects"][0]["id"], e["declared"][0]) for e in w.entries[n:]] == [
        ("report", third, "report"), ("end", third, "completed"), ("overrun", first, "tokens"),
        ("overrun", first, "money"), ("overrun", second, "tokens"), ("overrun", second, "money")]


def test_an_act_is_made_under_the_exact_hold_of_its_seat_else_under_the_one_taken_first():
    """An act at a seat that several holds cover is made under the hold of exactly that seat, else the one taken first.

    Scenario: `files` matches by prefix, has two places, and its leases are broken by work after 100 s of silence. At 0
    bo's seat takes `files/src`, then `files/src/a`. At 60 bo takes a task sent to `files/src/a`, and at 70 one sent to
    `files/src/a/x`; each take is work under the hold it is made under. The courier passes at 165 (§2, §3.1, §3.2).

    Expected behavior:
    - `files/src` is live, renewed at 70 by the take at `files/src/a/x`, though `files/src/a` covers that seat too;
    - `files/src/a` has lapsed at 160, renewed at 60 by the take at its own seat, though `files/src` covers it too.
    """
    w, _ = space(members=())
    w = S.rule(w, "owner", "role", "files", match="prefix", places=2, eligible="any", lease=100)
    w, wide = S.take(w, "bo", "files", "src", as_seat=BO)
    w, narrow = S.take(w, "bo", "files", "src/a", as_seat=BO)
    w, exact = S.send(S.tick(w, 60), "ana", ANA, ("files", "src/a"), "one")
    w, _ = S.take(w, "bo", exact, as_seat=BO)
    w, below = S.send(S.tick(w, 10), "ana", ANA, ("files", "src/a/x"), "two")
    w, _ = S.take(w, "bo", below, as_seat=BO)
    w = S.courier(S.tick(w, 95))
    assert S.read(w, {"hold": wide})["live"]
    assert (S.read(w, {"hold": narrow})["ended"], S.read(w, {"hold": narrow})["ended_at"]) == ("lapsed", 160)


def test_an_offer_of_a_seat_stands_after_its_take():
    """An offer of a seat stands after the take it let land, so its taker may take the seat again.

    Scenario: the owner declares the agents' role, whose seats only its declarer and whom it offers may take, and
    offers `agent/bo` to bo by `assign`. bo takes the seat, releases it and takes it again; cy, offered nothing, takes
    `agent/cy` (§3.2, §3.3 rule 1, §7).

    Expected behavior:
    - bo's second take is admitted, and its registration is live;
    - cy's take is refused `not_eligible`.
    """
    w = S.space()
    w = S.rule(w, "owner", "role", "agent", scope="key")
    w = S.assign(w, "owner", "agent", "bo", "bo")
    w, first = S.take(w, "bo", "agent", "bo")
    w = S.release(w, "bo", first, as_seat=BO)
    w, again = S.take(w, "bo", "agent", "bo")
    assert S.read(w, {"hold": again})["live"]
    assert code(S.take, w, "cy", "agent", "cy") == "not_eligible"


def test_a_child_task_stays_open_when_the_task_it_was_sent_under_ends():
    """A task sent under another stays open when that one ends, until an end of its own.

    Scenario: ana sends bo a task, which bo takes and pulls in his turn `u`. In that turn bo sends cy a task, its child,
    and then answers ana's task (§4.2, §5, §10).

    Expected behavior:
    - ana's task ends `completed`;
    - bo's task to cy has no ending, and reads ana's task as its parent.
    """
    w, _ = space(members=())
    w, parent = S.send(w, "ana", ANA, BO, "the work")
    w, _ = S.take(w, "bo", parent, as_seat=BO)
    w, child = S.send(S.pull(w, "bo", BO, "u", fetch=[parent]), "bo", BO, CY, "a part", turn="u")
    w = S.answer(w, "bo", parent, as_seat=BO)
    assert task(w, parent)["ending"] == "completed"
    assert (task(w, child)["ending"], task(w, child)["parent"]) == (None, parent)


def test_an_interval_of_seats_is_over_numbers_up_to_its_last():
    """An interval of seats runs over numbers, from its first up to, and not including, its last.

    Scenario: `room` matches by interval, with one place. bo's seat takes the interval from 2 to 10 of `room/r`; then
    cy's seat takes the interval from 10 to 20, and ana's the one from 9 to 10. As text, `9` would sort after `10`
    (§3.1).

    Expected behavior:
    - cy's take is admitted, and its hold is live;
    - ana's take is refused `full`, naming `agent/bo` as the holder.
    """
    w, _ = space(members=())
    w = S.rule(w, "owner", "role", "room", match="interval")
    w, _ = S.take(w, "bo", "room", ("r", 2, 10), as_seat=BO)
    w, beside = S.take(w, "cy", "room", ("r", 10, 20), as_seat=CY)
    assert S.read(w, {"hold": beside})["live"]
    with pytest.raises(Refused) as r:
        S.take(w, "ana", "room", ("r", 9, 10), as_seat=ANA)
    assert (r.value.code, r.value.details["holders"]) == ("full", ["agent/bo"])


def test_a_read_of_a_hold_whose_holder_nobody_attends_is_answered_whole():
    """A read names no reader: a hold whose holder no principal attends is read whole, as the plane holds it.

    Scenario: bo's seat takes the lock `lock/r`, whose role states no lease, and bo then releases his registration of
    `agent/bo`, so no principal attends the lock's holder. The lock is read with no reader (§8.3, §13).

    Expected behavior:
    - the read gives the lock's seat, `agent/bo` as its holder, live, at generation 1, of one unit, with no principal
      acting under it.
    """
    w, regs = space(members=())
    w = S.rule(w, "owner", "role", "lock")
    w, lock = S.take(w, "bo", "lock", "r", as_seat=BO)
    w = S.release(w, "bo", regs["bo"], as_seat=BO)
    assert S.read(w, {"hold": lock}) == dict(seat=("lock", "r"), holder=BO, live=True, ended=None, ended_at=None,
                                             generation=1, units=1, token={})


def test_a_sends_declared_holds_no_budget_which_is_its_tasks():
    """A send's `declared` holds no budget: the budget is the task's, read from the task.

    Scenario: ana sends bo a task with a budget of 5 money (§1.1, §1.5).

    Expected behavior:
    - the send's entry states the seat it is sent to and nothing else;
    - the task's budget on money reads 5.
    """
    w, _ = space(members=())
    w, t = S.send(w, "ana", ANA, BO, "the work", budget={"money": 5})
    assert [e for e in w.entries if e["act"] == "send"][-1]["declared"] == [BO]
    assert S.read(w, {"budget": t, "meter": "money"})["amount"] == 5


def test_a_crossing_is_told_to_the_two_holders_alone():
    """A take that crosses another hold is told to the two holders and to no other seat.

    Scenario: `charting` is an advisory claim, with no upper end to its places. bo's seat takes `charting/p1`, then
    cy's seat takes it too (§3.2, §3.3 rule 6, §4.6).

    Expected behavior:
    - `agent/bo`'s head holds one `crossing`, naming cy's hold;
    - `agent/cy`'s head holds one `crossing`, naming bo's hold;
    - `agent/ana`'s head holds nothing.
    """
    w, _ = space(members=())
    w = S.rule(w, "owner", "role", "charting", places=None, eligible="any")
    w, bos = S.take(w, "bo", "charting", "p1", as_seat=BO)
    w, cys = S.take(w, "cy", "charting", "p1", as_seat=CY)
    assert S.read(w, {"head": BO}) == [{"word": "crossing", "fact": cys}]
    assert S.read(w, {"head": CY}) == [{"word": "crossing", "fact": bos}]
    assert S.read(w, {"head": ANA}) == []


def test_a_capacity_may_be_named_by_its_holds_id():
    """A capacity may be named by the id of the hold that carries it.

    Scenario: bo's seat holds `review/space`. bo sends cy a task as `agent/bo`, naming that hold's id as his capacity
    (§2, §8.1 step 5).

    Expected behavior:
    - the task opens, waiting at `agent/cy`;
    - the send's entry names bo, `agent/bo` and the hold's id as its author.
    """
    w, _ = space(members=())
    w, held = S.take(w, "bo", "review", "space", as_seat=BO)
    w, t = S.send(w, "bo", BO, CY, "for the team", capacity=held)
    assert (task(w, t)["position"], task(w, t)["to"]) == ("waiting", CY)
    assert [e for e in w.entries if e["act"] == "send"][-1]["author"] == {"principal": "bo", "seat": BO,
                                                                       "capacity": held}
