# SPDX-License-Identifier: Apache-2.0
"""Rules that each had no test of their own, one test each. §1.5, §3.3, §4.5, §4.7, §5, §6.3, §6.4, §6.7, §8.2, §9."""
import pytest

from kernel import door as D, holds as H, rules as R, surface as S, tasks as T
from kernel.entry import brief
from kernel.props import check
from kernel.world import Refused, World
from seats import seat_of, set_lines

SEAT = ("review", "space")
ANA, BO, CY = ("agent", "ana"), ("agent", "bo"), ("agent", "cy")


def team(n=4):
    w = World()
    w = S.rule(w, "owner", "role", "agent", carries=("witness",), scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "review", places=n)
    for i in range(1, n + 1):
        w, _ = H.take(w, "p%d" % i, "agent", "k%d" % i)
        w, _ = H.take(w, "p%d" % i, "review", "space", as_seat=("agent", "k%d" % i))
    w, _ = H.take(w, "asker", "agent", "asker")
    return w


def space(**lines):
    w = World()
    w = S.rule(w, "owner", "role", "agent", carries=("witness",), scope="key", eligible="any")
    for p in ("ana", "bo", "cy", "dee"):
        w, _ = H.take(w, p, "agent", p)
    w = set_lines(w, lines)
    return w


def code(fn, *a, **kw):
    with pytest.raises(Refused) as r:
        fn(*a, **kw)
    return r.value.code


def escalating(line, escalation):
    w = space()
    w, s = T.ask(w, "ana", ANA, BO, "agree?", expected=[BO, CY], line=line, deadline=100, default="escalate",
                 escalation=escalation)
    w, g = T.send(w, "ana", ANA, CY, "after the ask", gate=("set", s), expires=1000)
    return H.courier(H.tick(w, 100)), s, g


def with_a_lapsing_claim():
    """ana's seat holds a claim whose lease of 5 is broken only by work under it."""
    w = space()
    w = S.rule(w, "owner", "role", "edit", eligible="any", lease=5, keepalive=False)
    w, bid = H.take(w, "ana", "edit", "/a", as_seat=ANA)
    return w, bid


# ---- one rule, one test ----
def test_a_revoke_of_a_principal_returns_what_it_held_at_a_seat_that_parties_hold_and_the_binding_stays():
    w = team()
    w, t = T.send(w, "asker", ("agent", "asker"), SEAT, "a review")
    w = T.take_task(w, "p1", t, via="agent")
    seat_binding = T._custodian(w.tasks[t])["binding"]
    w = S.revoke(w, "owner", "p1")
    assert T._custodian(w.tasks[t]) is None and w.tasks[t]["open"]
    assert w.bindings[seat_binding]["live"] and check(w) == []


def test_a_half_share_of_an_odd_cap_gates_a_principals_eleventh_task():
    w = space(unattended_cap=21, gated_cap=100, share=0.5)
    for i in range(10):
        w, t = T.send(w, "ana", ANA, BO, "task %d" % i)
        assert not w.tasks[t].get("gated")
    w, t = T.send(w, "ana", ANA, BO, "the eleventh")
    assert w.tasks[t]["gated"] == "share"


def test_an_act_gated_on_a_set_that_expires_when_the_set_does_ends_expired_and_its_default_never_applies():
    w = space()
    w, s = T.ask(w, "ana", ANA, BO, "agree?", expected=[BO, CY], line={"n": "all"}, deadline=100, default="proceed")
    w, g = T.send(w, "ana", ANA, CY, "after the ask", gate=("set", s), expires=100)
    w = H.courier(H.tick(w, 100))
    assert w.sets[s]["ending"] == "expired" and w.gated[g]["state"] == "expired" and check(w) == []


def test_the_rates_window_leaves_out_a_message_exactly_its_length_before():
    w = space(rate=(1, 3600))
    w, _ = T.send(w, "ana", ANA, BO, "one")
    w = H.tick(w, 3600)
    w, _ = T.send(w, "ana", ANA, CY, "two")


def test_the_repeats_window_leaves_out_a_message_exactly_its_length_before():
    w = space()
    w, _ = T.send(w, "ana", ANA, BO, "the same")
    w = H.tick(w, 86400)
    w, _ = T.send(w, "ana", ANA, BO, "the same")


def test_a_selection_of_exactly_its_line_is_admitted_and_one_more_refused():
    w = space(selection_cap=2)
    w, _ = T.send_each(w, "ana", ANA, [BO, CY], "to two")
    assert code(T.send_each, w, "ana", ANA, [BO, CY, ("agent", "dee")], "to three") == "selection_cap"


def test_a_line_over_a_selection_of_one_or_of_no_number_is_refused():
    w = space()
    assert code(T.send_each, w, "ana", ANA, [BO], "one", line={"n": 1}) == "line_over_one_copy"
    assert code(T.send_each, w, "ana", ANA, [BO, CY], "none", line={"n": 0}) == "line_below_one"


def test_an_escalation_puts_the_same_line_to_the_next_party():
    w, s, g = escalating({"n": "all"}, [("agent", "dee")])
    assert w.gated[g]["state"] == "waiting"
    new = w.gated[g]["gate"][1]
    assert w.sets[new]["line"] == {"n": "all"} and w.sets[new]["expected"] == [("agent", "dee")]


def test_an_escalation_with_no_party_left_reads_as_stop():
    w, s, g = escalating({"n": "all"}, [])
    assert w.gated[g]["state"] == "ended"


def test_an_escalation_whose_line_is_above_its_new_expected_set_reads_as_stop():
    w, s, g = escalating({"n": 2}, [("agent", "dee")])
    assert w.gated[g]["state"] == "ended" and len(w.sets) == 1


def test_a_registrations_lapse_returns_its_task_before_the_tasks_deadline_at_the_same_instant():
    w = World()
    w = S.rule(w, "owner", "role", "agent", carries=("witness",), scope="key", eligible="any", lease=5)
    for p in ("ana", "bo"):
        w, _ = H.take(w, p, "agent", p)
    w = H.heartbeat(w, "ana", [b for b, x in w.bindings.items() if x["principal"] == "ana"][0])
    w, t = T.send(w, "ana", ANA, BO, "x", deadline=5)
    w = T.take_task(w, "bo", t, via="agent")
    w = H.courier(H.tick(w, 5))
    assert w.tasks[t]["custody"][-1]["outcome"] == "returned" and w.tasks[t]["ending"] == "expired"


def test_a_gated_task_starts_in_the_step_a_deadline_frees_its_place():
    w = space(unattended_cap=1, gated_cap=10, share=1)
    w, t1 = T.send(w, "ana", ANA, BO, "first", deadline=100)
    w, t2 = T.send(w, "ana", ANA, BO, "second")
    assert w.tasks[t2]["gated"]
    w = H.courier(H.tick(w, 100))
    assert w.tasks[t1]["ending"] == "expired" and not w.tasks[t2]["gated"]


def test_at_the_sets_deadline_it_closes_expired_and_cancels_its_copies_and_detached_ones_expire():
    w = team(4)
    w, s = T.send(w, "asker", ("agent", "asker"), SEAT, "two", copies=2, line={"n": 2}, deadline=100)
    w, d = T.send(w, "asker", ("agent", "asker"), SEAT, "two more", copies=2, line={"n": 2}, deadline=100, rest="detach")
    w = H.courier(H.tick(w, 100))
    assert w.sets[s]["ending"] == "expired" and w.sets[d]["ending"] == "expired"
    assert {w.tasks[c]["ending"] for c in w.sets[s]["copies"]} == {"canceled"}
    assert {w.tasks[c]["ending"] for c in w.sets[d]["copies"]} == {"expired"}


def test_a_witness_that_held_a_task_opened_under_the_thing_is_not_distinct_and_its_earlier_record_stops_counting():
    w = space()
    w, r = T.send(w, "ana", ANA, BO, "R")
    w = D.pull(T.take_task(w, "bo", r, via="agent"), "bo", BO, "u", fetch=[r])
    w, c = T.send(w, "bo", BO, CY, "a part of R", turn="u")
    w = R.witness(w, "cy", CY, r)                               # before: cy held nothing under R
    w = T.take_task(w, "cy", c, via="agent")
    assert [f.get("void", False) for f in w.evidence if f["kind"] == "record"] == [True]
    assert code(R.witness, w, "cy", CY, r) == "not_distinct"


def test_a_revoked_principals_earlier_answer_still_counts():
    w = space()
    w, s = T.ask(w, "ana", ANA, BO, "agree?", expected=[BO, CY], line={"n": 2}, deadline=100)
    w = (lambda _w: S.answer(_w, "bo", s, as_seat=BO))(w)
    w = S.revoke(w, "owner", "bo")
    w = (lambda _w: S.answer(_w, "cy", s, as_seat=CY))(w)
    assert w.sets[s]["ending"] == "completed"


def test_a_plan_that_repeats_a_waiting_plan_is_refused_when_it_is_made():
    w = space()
    w, _ = T.plan_send(w, "ana", ANA, [BO, CY], "the notice")
    assert code(T.plan_send, w, "ana", ANA, [BO, CY], "the notice") == "repeat"


def test_a_selection_to_an_undeclared_role_is_refused_with_candidates():
    w = space()
    with pytest.raises(Refused) as r:
        T.send_each(w, "ana", ANA, [BO, ("agnet", "cy")], "to each")
    assert r.value.code == "undeclared" and r.value.details["candidates"] == ["agent"]


def test_a_gated_act_that_repeats_an_unattended_message_ends_at_its_pass():
    w = space()
    w, g1 = T.send(w, "ana", ANA, BO, "the same", gate="approval", expires=10 ** 6)
    w = H.tick(w, 86401)                                        # g1 no longer counts for repeats at admission
    w, g2 = T.send(w, "ana", ANA, BO, "the same", gate="approval", expires=10 ** 6)
    w = S.witness(w, "owner", None, g1)                                  # g2 waits, saying the same, and counts: g1 ends
    assert w.gated[g1]["state"] == "ended" and any(brief(e) == ("end", g1, "repeat") for e in w.entries)
    w = S.witness(w, "owner", None, g2)                                  # g1 counts no more: g2 passes
    assert w.gated[g2]["state"] == "passed"


def test_an_act_applies_what_is_due_only_on_what_it_names_and_the_courier_applies_the_rest():
    w = space()
    w, t1 = T.send(w, "ana", ANA, BO, "due at 10", deadline=10)
    w, t2 = T.send(w, "ana", ANA, BO, "also due at 10", deadline=10)
    w = H.tick(w, 10)
    w, _ = T.send(w, "cy", CY, ("agent", "dee"), "unrelated")       # names neither task: both stay open
    assert w.tasks[t1]["open"] and w.tasks[t2]["open"]
    assert code(T.take_task, w, "bo", t1, via="agent") == "closed"  # a take names t1: its deadline is applied first
    w = H.courier(w)
    assert not w.tasks[t2]["open"] and w.tasks[t2]["ending"] == "expired"


def test_a_late_courier_ends_the_tasks_due_in_the_order_they_were_made_whatever_their_deadlines():
    """§8.2: within one kind, reactions follow the order of the revisions that made the facts. A courier that runs late
    meets two deadlines in one pass, and ends first the task made first, though its deadline is the later."""
    w = space()
    w, first = T.send(w, "ana", ANA, BO, "made first, due later", deadline=50)
    w = H.tick(w, 1)
    w, second = T.send(w, "ana", ANA, CY, "made second, due earlier", deadline=40)
    w = H.tick(w, 59)
    w = H.courier(w)
    ends = [(e["effects"][0]["id"], e["due"]) for e in w.entries if e["act"] == "end"]
    assert ends == [(first, 50), (second, 40)]


def test_two_principals_at_one_seat_each_have_their_own_ids():
    w = World()
    w = S.rule(w, "owner", "role", "agent", carries=("witness",), scope="key", eligible="any", places=2)
    for p, k in (("r1", "pool"), ("r2", "pool"), ("ana", "ana")):
        w, _ = H.take(w, p, "agent", k)
    POOL = ("agent", "pool")
    w, a = T.send(w, "r1", POOL, ANA, "r1's words", id="i1")
    w, b = T.send(w, "r2", POOL, ANA, "r2's words", id="i1")          # the same id, another principal: a new act
    w, again = T.send(w, "r1", POOL, ANA, "r1's words", id="i1")      # r1's retry: what was recorded
    assert a != b and again == a


def test_taking_on_or_completing_a_task_one_does_not_hold_is_refused():
    w = space()
    w, t = T.send(w, "ana", ANA, BO, "x")
    assert code(T.take_on, w, "cy", t) == "not_custodian"
    assert code(T.complete, w, "cy", t) == "not_custodian"
    w = T.take_task(w, "bo", t, via="agent")
    assert code(T.complete, w, "cy", t) == "not_custodian"
    w = T.complete(w, "bo", t)                                        # its custodian's completion report completes it
    assert w.tasks[t]["ending"] == "completed"


def test_an_author_never_approves_its_own_act_and_a_gate_that_names_its_witnesses_takes_only_theirs():
    w = space()
    w, g = T.send(w, "ana", ANA, BO, "needs approval", gate="approval")
    assert code(S.witness, w, "ana", ("agent", "ana"), g) == "not_distinct"
    w, h = T.send(w, "ana", ANA, CY, "needs cy's", gate=("approval", {"cy"}))
    assert code(S.witness, w, "bo", ("agent", "bo"), h) == "no_power" and code(S.witness, w, "owner", None, h) == "no_power"
    assert code(S.witness, w, "bo", ("agent", "bo"), g) == "no_power"              # a rule that names no witness: the owner alone
    w = S.witness(S.witness(w, "owner", None, g), "cy", ("agent", "cy"), h)
    assert w.gated[g]["state"] == "passed" and w.gated[h]["state"] == "passed"
    assert code(S.witness, w, "cy", ("agent", "cy"), h) == "closed"


def test_an_act_that_names_no_hold_leaves_an_unrelated_lapse_to_the_courier():
    w, bid = with_a_lapsing_claim()
    w = H.tick(w, 5)
    w, _ = T.send(w, "cy", CY, BO, "unrelated")                       # cy's act names nothing of ana's
    assert w.bindings[bid]["live"]
    w = H.courier(w)
    assert not w.bindings[bid]["live"] and w.bindings[bid]["how"] == "lapsed"


def test_a_gated_eleventh_task_under_a_half_share_of_21_does_not_start():
    w = space(unattended_cap=21, gated_cap=100, share=0.5)
    for i in range(10):
        w, _ = T.send(w, "ana", ANA, BO, "task %d" % i)
    w, t = T.send(w, "ana", ANA, BO, "the eleventh")
    w = H.courier(w)
    assert w.tasks[t]["gated"] == "share"


def test_a_gated_task_whose_place_an_act_freed_starts_at_the_courier_and_not_at_a_later_act():
    w = space(unattended_cap=1, gated_cap=10, share=1)
    w, t1 = T.send(w, "ana", ANA, BO, "first")
    w, t2 = T.send(w, "ana", ANA, BO, "second")
    w = T.complete(T.take_on(T.take_task(w, "bo", t1, via="agent"), "bo", t1), "bo", t1)
    w, _ = T.send(w, "cy", CY, ("agent", "dee"), "unrelated")
    assert w.tasks[t2]["gated"]
    w = H.courier(w)
    assert not w.tasks[t2]["gated"]


def test_an_approval_at_the_instant_its_act_expires_is_refused():
    w = space()
    w, g = T.send(w, "ana", ANA, BO, "needs approval", gate="approval", expires=10)
    w = H.tick(w, 10)
    assert code(S.witness, w, "owner", None, g) == "closed"


def test_an_answer_at_the_instant_its_task_expires_is_late():
    w = space()
    w, t = T.send(w, "ana", ANA, BO, "x", deadline=10)
    w = T.take_task(w, "bo", t, via="agent")
    w = (lambda _w: S.answer(_w, "bo", t, as_seat=seat_of(_w, "bo", t)))(H.tick(w, 10))
    assert w.tasks[t]["ending"] == "expired"


def test_a_cancel_of_the_root_ends_every_copy_under_detach_too():
    w = team()
    w, s = T.send(w, "asker", ("agent", "asker"), SEAT, "two", copies=2, line={"n": 2}, rest="detach")
    w = T.cancel(w, "asker", s)
    assert {w.tasks[c]["ending"] for c in w.sets[s]["copies"]} == {"canceled"}


def test_a_principal_that_transferred_its_copy_may_take_another():
    w = team()
    w, s = T.send(w, "asker", ("agent", "asker"), SEAT, "two", copies=2, line={"n": 1})
    a, b = w.sets[s]["copies"]
    w = R.hand_task(T.take_task(w, "p1", a, via="agent"), "p1", a, SEAT, "p2")
    w = T.take_task(w, "p2", a, via="agent")                         # the successor's take lands the transfer
    w = T.take_task(w, "p1", b, via="agent")
    assert T._custodian(w.tasks[b])["principal"] == "p1"


def test_a_strangers_release_is_refused_and_does_not_count_towards_the_line_of_releases():
    w = space()
    w, t = T.send(w, "ana", ANA, BO, "x")
    w = T.take_task(w, "bo", t, via="agent")
    assert code(D.release, w, "cy", t) == "not_custodian"
    assert w.tasks[t].get("releases", 0) == 0
