# SPDX-License-Identifier: Apache-2.0
"""Acts that wait (§5): a plan and its `apply`, and a gated act's expiry."""
import pytest

from kernel import holds as H, rules as R, surface as S, tasks as T
from kernel.entry import brief
from kernel.props import check
from kernel.world import Refused, World
from seats import hold_seat, set_lines

ASKER = ("agent", "eli")
K1, K2 = ("agent", "k1"), ("agent", "k2")
ANA, BO = ("agent", "ana"), ("agent", "bo")


def fleet(n=5, **sw):
    w = World(**sw)
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w, _ = H.take(w, "eli", "agent", "eli")
    for i in range(1, n + 1):
        w, _ = H.take(w, "p%d" % i, "agent", "k%d" % i)
    return w


def fleet_and_the_askers_hold(n=4):
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w, cb = H.take(w, "eli", "agent", "eli")
    for i in range(1, n + 1):
        w, _ = H.take(w, "p%d" % i, "agent", "k%d" % i)
    return w, cb


def fleet_of_three(n=3):
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w, _ = H.take(w, "eli", "agent", "eli")
    for i in range(1, n + 1):
        w, _ = H.take(w, "p%d" % i, "agent", "k%d" % i)
    return w


def refused(fn, *a, **kw):
    with pytest.raises(Refused) as r:
        fn(*a, **kw)
    return r.value


def fleet_at_k1_to_k3(**sw):
    w = World(**sw)
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    for p, k in (("p1", "k1"), ("p2", "k2"), ("p3", "k3")):
        w, _ = H.take(w, p, "agent", k)
    return w


def code(fn, *a, **kw):
    with pytest.raises(Refused) as r:
        fn(*a, **kw)
    return r.value.code


def space_of_four(**lines):
    w = World()
    w = S.rule(w, "owner", "role", "agent", carries=("witness",), scope="key", eligible="any")
    for p in ("ana", "bo", "cy", "dee"):
        w, _ = H.take(w, p, "agent", p)
    w = set_lines(w, lines)
    return w


# ---- a plan changes nothing, and each address and each check is decided when the plan passes (§5) ----
def test_a_plan_changes_nothing_and_its_answer_holds_the_digest_the_count_and_the_epoch():
    w = fleet()
    seats = [("agent", "k%d" % i) for i in range(1, 5)]
    w, answer = T.plan_send(w, "eli", ASKER, seats, "the notice")
    assert set(answer) == {"plan", "count", "epoch", "selection"} and answer["count"] == 4 and answer["epoch"] == 1
    assert not w.tasks                                                # recorded, and not in effect
    assert refused(T.apply_plan, w, "eli", ASKER, "sha:other").code == "plan_digest"
    assert refused(T.apply_plan, w, "p1", ("agent", "k1"), answer["plan"]).code == "plan_digest"   # its author's own
    w, tids = T.apply_plan(w, "eli", ASKER, answer["plan"])
    assert len(tids) == 4 and check(w) == []


def test_a_line_tightened_after_the_plan_is_applied_when_the_plan_passes():
    w, _ = fleet_and_the_askers_hold()
    seats = [("agent", "k%d" % i) for i in range(1, 5)]
    w, answer = T.plan_send(w, "eli", ASKER, seats, "the notice")
    w = S.rule(w, "owner", "limit", **{'selections': 3})                                    # the owner tightens the line after the plan
    gid = w.plans[(ASKER, answer["plan"])]["gid"]
    w, opened = T.apply_plan(w, "eli", ASKER, answer["plan"])   # §5: the check fails at the pass, and the act ends
    assert opened is None and w.gated[gid]["state"] == "ended" and not w.tasks
    assert any(brief(e) == ("end", gid, "selection_cap") for e in w.entries)


def test_an_author_that_lost_its_seat_after_the_plan_cannot_apply_it():
    w, cb = fleet_and_the_askers_hold()
    seats = [("agent", "k1"), ("agent", "k2")]
    w, answer = T.plan_send(w, "eli", ASKER, seats, "the notice")
    w = (lambda _w: S.release(_w, "eli", cb, as_seat=hold_seat(_w, cb)))(w)
    with pytest.raises(Refused):
        T.apply_plan(w, "eli", ASKER, answer["plan"])


# ---- a gated act with no stated time and no deadline expires after 24 hours (§5) ----
def test_a_gated_act_with_no_stated_time_and_no_deadline_expires_after_24_hours():
    w = fleet_of_three()
    w, gid = T.send(w, "eli", ASKER, ("agent", "k1"), "nobody approves", gate="approval")
    w = H.courier(H.tick(w, 86400))
    T.tasks_due(w)
    assert w.gated[gid]["state"] == "expired"


# ---- a gated act expires at the time its author stated, else at its deadline, else after 24 hours; it is remembered from its admission; every ending that is not a pass tells its author (§5; §9, clause 3) ----
def test_a_gated_act_expires_at_the_time_its_author_stated_before_its_deadline():
    w = fleet_at_k1_to_k3()
    w, g = T.send(w, "p1", K1, K2, "only if approved soon", gate="approval", deadline=10_000, expires=600)
    w = H.courier(H.tick(w, 601))
    assert w.gated[g]["state"] == "expired" and ("ending", g) in w.heads[K1]


def test_a_retry_of_a_gated_send_under_its_id_is_the_same_gated_act():
    from kernel import rules as R
    w = fleet_at_k1_to_k3()
    w, g = T.send(w, "p1", K1, K2, "needs approval", gate="approval", id="i1")
    w, again = T.send(w, "p1", K1, K2, "needs approval", gate="approval", id="i1")
    assert again == g and len(w.gated) == 1 and check(w) == []
    assert code(T.send, w, "p1", K1, K2, "other words", gate="approval", id="i1") == "id_conflict"
    w = S.witness(w, "owner", None, g)
    w, after = T.send(w, "p1", K1, K2, "needs approval", gate="approval", id="i1")
    assert after in w.tasks and len(w.gated) == 1                     # what has become of it since: it passed


def test_a_revoke_that_ends_a_gated_act_tells_its_author():
    from kernel import rules as R
    w = fleet_at_k1_to_k3()
    w, g = T.send(w, "p1", K1, K2, "waits", gate="approval")
    w = S.revoke(w, "owner", "p1")
    assert w.gated[g]["state"] == "ended" and ("ending", g) in w.heads[K1]


# ---- a task's deadline: its sender's, or fourteen days, counted from its send's admission, gated or not (§4.2) ----
def test_a_task_that_opens_at_a_pass_has_the_deadline_its_sends_admission_gave_it():
    from kernel import rules as R
    w = fleet_at_k1_to_k3()
    w, g = T.send(w, "p1", K1, K2, "no deadline stated", gate="approval")
    w = R.approve(H.tick(w, 3600), "owner", g)
    t = max(w.tasks, key=lambda x: int(x[1:]))
    assert w.tasks[t]["deadline"] == 14 * 86400                        # from admission at 0, not from the pass at 3600


def test_a_task_with_no_deadline_stated_expires_at_the_default():
    w = space_of_four()
    w, t = T.send(w, "ana", ANA, BO, "no deadline stated")
    w = H.courier(H.tick(w, 14 * 86400 - 1))
    assert w.tasks[t]["open"]
    w = H.courier(H.tick(w, 1))
    assert w.tasks[t]["ending"] == "expired" and ("ending", t) in w.heads[ANA] and check(w) == []


# ---- `amend`: at once when it asks less, as an offer when it asks more (§7) ----
def test_a_later_deadline_holds_at_once_and_an_earlier_one_is_an_offer():
    w = space_of_four()
    w, t = T.send(w, "ana", ANA, BO, "by noon", deadline=1000)
    w = T.amend(w, "ana", t, 2000)
    assert w.tasks[t]["deadline"] == 2000
    w = T.amend(w, "ana", t, 500)
    assert w.tasks[t]["deadline"] == 2000 and w.tasks[t]["offer"] == 500
    w = T.take_amend(T.take_task(w, "bo", t), "bo", t)
    assert w.tasks[t]["deadline"] == 500
