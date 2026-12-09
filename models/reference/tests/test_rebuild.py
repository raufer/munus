# SPDX-License-Identifier: Apache-2.0
"""What the second model found when it was rebuilt from version 2 of the specification, and what version 3 says.

Each rule has a switch. With it on, the property holds. With it off, the model does what the old text said,
and the checker or the scenario shows the fault."""
import pytest

from kernel import surface as S
from seats import seat_of
from kernel import door as D, holds as H, judged as J, meters as M, rules as R, tasks as T
from kernel.props import check
from kernel.world import Refused, World
from kernel.entry import brief, stated

K1, K2, K3 = ("agent", "k1"), ("agent", "k2"), ("agent", "k3")
SEAT, ASKER = ("review", "space"), ("agent", "asker")


def fleet(**sw):
    w = World(**sw)
    w = S.rule(w, "owner", "role", "agent", carries=("witness",), scope="key", eligible="any")
    for p, k in (("p1", "k1"), ("p2", "k2"), ("p3", "k3")):
        w, _ = H.take(w, p, "agent", k)
    return w


def team(n=5, **sw):
    w = World(**sw)
    w = S.rule(w, "owner", "role", "agent", carries=("witness",), scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "review", places=n)
    for i in range(1, n + 1):
        w, _ = H.take(w, "p%d" % i, "agent", "k%d" % i)
        w, _ = H.take(w, "p%d" % i, "review", "space", as_seat=("agent", "k%d" % i))
    w, _ = H.take(w, "asker", "agent", "asker")
    return w


def refused(fn, *a, **kw):
    with pytest.raises(Refused) as r:
        fn(*a, **kw)
    return r.value


def worked(w, principal, t):
    return T.take_on(T.take_task(w, principal, t, via="agent"), principal, t)


# ---- E1, E2: budgets (specification §1.5; P19) ----
def overrun(**sw):
    w = fleet(**sw)
    w = S.rule(w, "owner", "recorders", "tokens", recorders={"p2"})
    w, parent = M.send_under(w, "p1", K1, K2, "a task", budget={"tokens": 4})
    w = D.pull(T.take_task(w, "p2", parent), "p2", K2, "work", fetch=[parent])   # §10: the parent is its turn's task
    w, child = M.send_under(w, "p2", K2, K3, "a part of it", budget={"tokens": 3}, parent=parent, turn="work")
    return w, parent


def test_e1_three_given_of_four_is_within_the_budget():
    w, parent = overrun()
    assert M.left(w, parent, "tokens") == 1 and M.check(w) == [] and check(w) == []


def test_e2_a_cost_past_the_budget_is_recorded_as_an_overrun_and_nothing_more_is_given():
    w, parent = overrun()
    w = S.witness(w, "p2", seat_of(w, "p2", parent), parent, meter="tokens", amount=5)            # it has been spent, so it is recorded
    assert (parent, "tokens") in M._m(w)["overruns"]
    assert w.entries[-1]["author"] == "plane" and w.entries[-1]["act"] == "overrun"   # in the same step, by the plane
    assert M.check(w) == [] and check(w) == []
    assert refused(M.send_under, w, "p2", K2, K3, "one more", budget={"tokens": 0}, parent=parent, turn="work").code == "overrun"


def test_e2_with_the_rule_off_a_budget_is_passed_and_nothing_says_so():
    w, parent = overrun(overrun_recorded=False)
    w = S.witness(w, "p2", seat_of(w, "p2", parent), parent, meter="tokens", amount=5)
    assert any("P19 budgets" in b for b in M.check(w))


def test_a39_only_the_seat_a_task_is_owed_to_draws_on_its_budget():
    w, parent = overrun()
    assert refused(D.pull, w, "p3", K3, "work", fetch=[parent]).code == "not_held"   # p3 holds none of it
    assert refused(M.send_under, w, "p3", K3, K1, "not mine to spend", budget={"tokens": 1}, parent=parent).code == "parent_without_turn"


# ---- E3: a detached copy keeps the set's deadline (§4.7; L1) ----
def detached(**sw):
    w = team(**sw)
    w, s = T.send(w, "asker", ASKER, SEAT, "try it", copies=2, line={"n": 1}, rest="detach", deadline=50)
    ts = w.sets[s]["copies"]
    w = T.complete(worked(w, "p1", ts[0]), "p1", ts[0])
    assert not w.sets[s]["open"] and w.tasks[ts[1]]["open"]    # the set closed, and the other copy runs on
    return H.courier(H.tick(w, 60)), ts[1]


def test_e3_a_detached_copy_ends_at_the_sets_deadline():
    w, copy = detached()
    assert w.tasks[copy]["ending"] == "expired" and check(w) == []


def test_e3_with_the_rule_off_a_detached_copy_never_ends():
    w, copy = detached(detach_deadline=False)
    assert w.tasks[copy]["open"]                               # ten ticks past the deadline, and no clock will ever end it


# ---- E4: a set whose every copy ended with its line unmet (§4.7; P8) ----
def unmet(**sw):
    w = team(**sw)
    w, s = T.send(w, "asker", ASKER, SEAT, "two of you", copies=3, line={"n": 2}, deadline=50)
    ts = w.sets[s]["copies"]
    w = T.complete(worked(w, "p1", ts[0]), "p1", ts[0])
    w = T.refuse_task(T.take_task(w, "p2", ts[1], via="agent"), "p2", ts[1])
    w = T.refuse_task(T.take_task(w, "p3", ts[2], via="agent"), "p3", ts[2])
    return w, s


def test_e4_every_copy_ended_with_the_line_unmet_is_refused_at_once():
    w, s = unmet()
    assert (w.sets[s]["ending"], w.sets[s]["reason"], w.sets[s]["by"]) == ("refused", "failed", "stop")
    assert w.now < 50 and check(w) == []                       # the sender is told now, and not at the deadline


def test_e4_with_the_rule_off_expired_is_recorded_before_the_deadline():
    w, s = unmet(unmet_ends_refused=False)
    assert w.sets[s]["ending"] == "expired" and any("P8 order" in b for b in check(w))


def test_e4_under_none_a_set_runs_to_its_deadline():
    w = team()
    w, s = T.send(w, "asker", ASKER, SEAT, "everything you have", copies=2, line={"n": "none"}, deadline=30, default="proceed")
    ts = w.sets[s]["copies"]
    w = T.complete(worked(w, "p1", ts[0]), "p1", ts[0])
    w = T.complete(worked(w, "p2", ts[1]), "p2", ts[1])
    assert w.sets[s]["open"]                                   # every copy has ended, and the set still runs
    w = H.courier(H.tick(w, 30))
    assert (w.sets[s]["ending"], w.sets[s]["by"]) == ("expired", "proceed") and check(w) == []


# ---- E5: the pauses of a task never exceed its own length (§4.3; L1) ----
def paused(**sw):
    w = fleet(**sw)
    w, t = T.send(w, "p1", K1, K2, "do it", deadline=10)       # opened at 0, so its own length is 10
    w = T.take_task(w, "p2", t)
    w, _ = T.send(w, "p2", K2, K1, "which one?", about=t, reply_by=10000)
    return w, t


def test_e5_a_question_stops_the_clock_for_at_most_the_tasks_own_length():
    w, t = paused()
    assert w.tasks[t]["paused"]["until"] == 10
    w = H.courier(H.tick(w, 10))                               # the time to reply passes, and the clock runs again
    assert w.tasks[t]["paused"] is None and w.tasks[t]["deadline"] == 20
    w, _ = T.send(w, "p2", K2, K1, "and again?", about=t, reply_by=10000)
    assert w.tasks[t]["paused"] is None                        # past its own length a question is a message
    w = H.courier(H.tick(w, 10))
    assert w.tasks[t]["ending"] == "expired" and check(w) == []


def test_e5_with_the_rule_off_a_custodian_keeps_a_task_open_for_as_long_as_it_likes():
    w, t = paused(pause_bounded=False)
    w = H.courier(H.tick(w, 9999))
    assert w.tasks[t]["open"]


# ---- E6: what counted has counted (§6.3; P13 and P4) ----
def test_e6_a_record_that_closed_a_task_still_counts_when_its_witness_speaks_of_it_later():
    w = fleet()
    w, t = T.send(w, "p1", K1, K2, "fix the build")
    w = T.complete(worked(w, "p2", t), "p2", t)
    w = R.witness(w, "p3", K3, t)                              # p3 never held it; it may witness it, so it sees it (§8.3)
    w, t2 = T.send(w, "p3", K3, K2, "a note on that fix", about=t)   # the task is closed: this opens a task of its own
    records = [f for f in w.evidence if f["kind"] == "record" and f["task"] == t]
    assert t2 != t and not records[0].get("void") and w.tasks[t]["closes"] == 1 and check(w) == []


# ---- A11: a message joins only when it is to the task's other party (§4.3) ----
def test_a11_a_message_about_a_task_to_a_third_party_opens_a_task_of_its_own():
    w = fleet()
    w, t = T.send(w, "p1", K1, K2, "do it")
    w = T.take_task(w, "p2", t)
    w, m = T.send(w, "p2", K2, K1, "on it", about=t)           # to the other party: it joins
    assert m in w.tasks[t]["joined"]
    w, t3 = T.send(w, "p2", K2, K3, "can you help with this?", about=t)   # to a third party: a task of its own
    assert t3 in w.tasks and w.tasks[t3]["to"] == K3 and check(w) == []


# ---- E9: nothing is conferred on a belief (§6.4, rule 1; P17) ----
PLANTED = [("planted-no", False), ("planted-yes", True)]


def test_e9_a_judged_clause_never_gates_a_take():
    w = fleet()
    w = J.declare_kind(w, "owner", "fits", "The message fits what it says it is.", PLANTED)
    for aim in ("take", "assign", "grant", "hand", "rule", "open"):
        assert refused(J.declare_clause, w, "owner", "X", "fits", "gate", {"m-1": 0.9}, aim=aim).code == "judged_confers"
    for aim in ("send", "ask", "answer", "post", "promise", "amend", "report"):
        J.declare_clause(w, "owner", "X", "fits", "gate", {"m-1": 0.9}, aim=aim)


def test_e9_with_the_rule_off_a_hold_could_wait_on_a_belief():
    w = fleet(judged_never_confers=False)
    w = J.declare_kind(w, "owner", "fits", "The message fits what it says it is.", PLANTED)
    w = J.declare_clause(w, "owner", "X", "fits", "gate", {"m-1": 0.9}, aim="take")
    assert J._j(w)["clauses"]["X"]["aim"] == "take"            # declared: a hold would then begin on a judge's record
