# SPDX-License-Identifier: Apache-2.0
"""Acting as a seat (§2), the replicas of one runtime (§3.3), and a registration with no lease (§3.2)."""
import pytest

from kernel import holds as H, rules as R, tasks as T
from kernel.props import check
from kernel.world import Refused, World

ANA, BO, CY = ("agent", "ana"), ("agent", "bo"), ("agent", "cy")
SEAT = ("review", "space")


def two_services(cap, share):
    w = World()
    H.declare(w, "agent", "owner", scope="key", eligible="any")
    H.declare(w, "workflow", "owner", scope="key", eligible="any", match="prefix", places=2)
    w, _ = H.take(w, "svc1", "workflow", "run")
    w, _ = H.take(w, "svc2", "workflow", "run")
    w, _ = H.take(w, "bo", "agent", "bo")
    w.counts["unattended_cap"], w.counts["share"] = cap, share
    T.count_by(w, "owner", "run")
    return w


def code(fn, *a, **kw):
    with pytest.raises(Refused) as r:
        fn(*a, **kw)
    return r.value.code


def space_of_four(**lines):
    w = World()
    H.declare(w, "agent", "owner", scope="key", eligible="any")
    for p in ("ana", "bo", "cy", "dee"):
        w, _ = H.take(w, p, "agent", p)
    w.counts.update(lines)
    return w


def team_of_four(n=4):
    w = World()
    H.declare(w, "agent", "owner", scope="key")
    H.declare(w, "review", "owner", places=n)
    for i in range(1, n + 1):
        w, _ = H.take(w, "p%d" % i, "agent", "k%d" % i)
        w, _ = H.take(w, "p%d" % i, "review", "space", as_seat=("agent", "k%d" % i))
    w, _ = H.take(w, "asker", "agent", "asker")
    return w


# ---- a principal acts as a seat that it attends: the seat, or a region of its role that covers it (§2) ----
def test_every_act_asks_one_thing_of_the_seat_it_is_made_as():
    w = two_services(cap=8, share=0.25)                               # svc1 attends the region `run`
    H.declare(w, "claim", "owner", eligible="any")
    H.declare(w, "desk", "owner", eligible="any")
    w, _ = H.take(w, "svc1", "claim", "x", as_seat=("workflow", "run/a"))        # a take, as a seat its region covers
    w, _ = T.post(w, "svc1", ("workflow", "run/a"), ["bo"], "a post as the same seat")
    assert code(T.post, w, "nobody", ("agent", "zed"), ["bo"], "as a seat that nobody holds") == "not_holder"
    assert code(H.take, w, "bo", "claim", "y", as_seat=("workflow", "run/a")) == "not_holder"
    w, _ = H.take(w, "bo", "desk", "front", as_seat=("agent", "bo"))            # a seat that bo's own seat holds
    assert code(T.send, w, "bo", ("desk", "front"), ("agent", "bo"), "as a capacity, not a seat it attends") == "not_holder"
    assert check(w) == []


def test_a_selection_and_an_ask_may_be_made_as_a_seat_that_a_held_region_covers():
    w = two_services(cap=8, share=0.25)                               # svc1 holds the region `run`, and acts as `run/a`
    w, _ = T.send_each(w, "svc1", ("workflow", "run/a"), [("agent", "bo")], "a notice")
    w, _ = T.ask(w, "svc1", ("workflow", "run/a"), ("agent", "bo"), "a question", expected=["bo"], line=1)
    assert code(T.send_each, w, "bo", ("workflow", "run/a"), [("agent", "bo")], "not its seat") == "not_holder"
    assert check(w) == []


# ---- the replicas of one runtime share one registration by presenting its incarnation (§3.3) ----
def test_a_replica_that_presents_the_live_incarnation_joins_it_and_fences_nobody():
    w = World()
    H.declare(w, "workflow", "owner", scope="key", eligible="any", match="prefix")
    w, b = H.take(w, "svc", "workflow", "run")                         # replica one starts
    gen, tok = w.bindings[b]["gen"], H.token(w, w.bindings[b])
    w, again = H.take(w, "svc", "workflow", "run", presenting=gen)    # replica two joins
    assert again == b and w.bindings[b]["gen"] == gen and H.token(w, w.bindings[b]) == tok
    w, _ = H.take(w, "svc", "workflow", "run", presenting=gen)        # replica one renews: still the same runtime
    assert w.bindings[b]["gen"] == gen and check(w) == []
    w, _ = H.take(w, "svc", "workflow", "run")                         # no incarnation: a new start, which fences both
    assert w.bindings[b]["gen"] == gen + 1


# ---- a registration with no lease, for an endpoint that sends no heartbeat (§3.2) ----
def test_a_registration_whose_lease_is_none_stays_without_heartbeats_and_ends_by_an_act():
    w = World()
    H.declare(w, "integrator", "owner", scope="key", eligible="any", lease=None, by_presence=False)
    w, b = H.take(w, "hook", "integrator", "crm")
    w = H.courier(H.tick(w, 10 * 86400))                              # ten days, and not one heartbeat
    assert w.bindings[b]["live"] and check(w) == []
    w = H.release(w, "hook", b)
    assert w.bindings[b]["how"] == "released"


# ---- under a hold that a seat holds acts whichever principal attends that seat now (§3.1) ----
def test_a_new_principal_at_a_seat_that_holds_a_role_takes_its_tasks_and_the_one_that_left_does_not():
    w = World()
    H.declare(w, "agent", "owner", scope="key", eligible="any")
    H.declare(w, "review", "owner", places=2)
    w, _ = H.take(w, "ana", "agent", "ana")
    w, reg = H.take(w, "p1", "agent", "k1")
    w, _ = H.take(w, "p1", "review", "space", as_seat=("agent", "k1"))
    w = H.release(w, "p1", reg)                                       # p1 leaves the seat; the binding stays the seat's
    w, _ = H.take(w, "p9", "agent", "k1")                             # the next principal to attend it
    w, t = T.send(w, "ana", ANA, ("review", "space"), "review this")
    assert code(T.take_task, w, "p1", t, via="agent") == "not_holder"
    w = T.take_task(w, "p9", t, via="agent")
    assert T._custodian(w.tasks[t])["principal"] == "p9" and check(w) == []


# ---- at a seat that parties hold, only a holder that has taken a task refuses it; nobody refuses a gated one (§4.5) ----
def test_a_holder_that_never_took_a_task_at_a_seat_that_parties_hold_cannot_refuse_it():
    w = team_of_four()
    w, t = T.send(w, "asker", ("agent", "asker"), SEAT, "review this")
    w = T.refuse_task(w, "p1", t)
    assert w.tasks[t]["open"]
    w = T.refuse_task(T.take_task(w, "p1", t, via="agent"), "p1", t)
    assert w.tasks[t]["ending"] == "refused"


def test_a_gated_task_is_refused_by_nobody():
    w = space_of_four(unattended_cap=1)
    w, _ = T.send(w, "ana", ANA, BO, "one")
    w, t = T.send(w, "cy", CY, BO, "gated")
    w = T.refuse_task(w, "bo", t)
    assert w.tasks[t]["open"] and w.tasks[t]["gated"]


# ---- a revoke of a principal voids its records since an entry, for what is still open (§10) ----
def test_a_revoked_principals_records_stop_counting_on_open_tasks_and_a_closed_task_stays_closed():
    w = space_of_four()
    w, t1 = T.send(w, "ana", ANA, BO, "one")
    w, t2 = T.send(w, "ana", ANA, BO, "two")
    w = R.witness(w, "cy", CY, t1)
    w = R.witness(w, "cy", CY, t2)
    w = T.answer(T.take_task(w, "bo", t1), "bo", t1)                  # t1 closed while cy's record counted
    w = R.revoke_principal(w, "owner", "cy")
    rec = {f["task"]: f.get("void", False) for f in w.evidence if f["kind"] == "record"}
    assert rec == {t1: False, t2: True} and w.tasks[t1]["ending"] == "completed"
    assert not any(b["live"] for b in w.bindings.values() if b["holder"] == "cy")
