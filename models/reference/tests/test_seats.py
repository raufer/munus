# SPDX-License-Identifier: Apache-2.0
"""Acting as a seat (§2), the replicas of one runtime (§3.3), a registration with no lease (§3.2), the hold an act
is made under where several cover its seat (§3.1), and a capacity named by a hold's id (§2)."""
import pytest

from kernel import holds as H, rules as R, surface as S, tasks as T
from kernel.props import check
from kernel.world import Refused, World
from seats import hold_seat, seat_of, set_lines

ANA, BO, CY = ("agent", "ana"), ("agent", "bo"), ("agent", "cy")
SEAT = ("review", "space")


def two_services(cap, share):
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "workflow", scope="key", eligible="any", match="prefix", places=2)
    w, _ = H.take(w, "svc1", "workflow", "run")
    w, _ = H.take(w, "svc2", "workflow", "run")
    w, _ = H.take(w, "bo", "agent", "bo")
    w.counts["unattended_cap"], w.counts["share"] = cap, share
    w = S.rule(w, "owner", "count_by", "run")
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


def team_of_four(n=4):
    w = World()
    w = S.rule(w, "owner", "role", "agent", carries=("witness",), scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "review", places=n)
    for i in range(1, n + 1):
        w, _ = H.take(w, "p%d" % i, "agent", "k%d" % i)
        w, _ = H.take(w, "p%d" % i, "review", "space", as_seat=("agent", "k%d" % i))
    w, _ = H.take(w, "asker", "agent", "asker")
    return w


# ---- a principal acts as a seat that it attends: the seat, or a region of its role that covers it (§2) ----
def test_every_act_asks_one_thing_of_the_seat_it_is_made_as():
    w = two_services(cap=8, share=0.25)                               # svc1 attends the region `run`
    w = S.rule(w, "owner", "role", "claim", eligible="any")
    w = S.rule(w, "owner", "role", "desk", eligible="any")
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
    w, _ = T.ask(w, "svc1", ("workflow", "run/a"), ("agent", "bo"), "a question", expected=[("agent", "bo")], line=1)
    assert code(T.send_each, w, "bo", ("workflow", "run/a"), [("agent", "bo")], "not its seat") == "not_holder"
    assert check(w) == []


# ---- the replicas of one runtime share one registration by presenting its incarnation (§3.3) ----
def test_a_replica_that_presents_the_live_incarnation_joins_it_and_fences_nobody():
    w = World()
    w = S.rule(w, "owner", "role", "workflow", scope="key", eligible="any", match="prefix")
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
    w = S.rule(w, "owner", "role", "integrator", scope="key", eligible="any", lease=None, by_presence=False)
    w, b = H.take(w, "hook", "integrator", "crm")
    w = H.courier(H.tick(w, 10 * 86400))                              # ten days, and not one heartbeat
    assert w.bindings[b]["live"] and check(w) == []
    w = (lambda _w: S.release(_w, "hook", b, as_seat=hold_seat(_w, b)))(w)
    assert w.bindings[b]["how"] == "released"


# ---- under a hold that a seat holds acts whichever principal attends that seat now (§3.1) ----
def test_a_new_principal_at_a_seat_that_holds_a_role_takes_its_tasks_and_the_one_that_left_does_not():
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "review", places=2)
    w, _ = H.take(w, "ana", "agent", "ana")
    w, reg = H.take(w, "p1", "agent", "k1")
    w, _ = H.take(w, "p1", "review", "space", as_seat=("agent", "k1"))
    w = (lambda _w: S.release(_w, "p1", reg, as_seat=hold_seat(_w, reg)))(w)                                       # p1 leaves the seat; the binding stays the seat's
    w, _ = H.take(w, "p9", "agent", "k1")                             # the next principal to attend it
    w, t = T.send(w, "ana", ANA, ("review", "space"), "review this")
    assert code(T.take_task, w, "p1", t, via="agent") == "not_holder"
    w = T.take_task(w, "p9", t, via="agent")
    assert T._custodian(w.tasks[t])["principal"] == "p9" and check(w) == []


# ---- at a seat that parties hold, only a holder that has taken a task refuses it; nobody refuses a gated one (§4.5) ----
def test_a_holder_that_never_took_a_task_at_a_seat_that_parties_hold_cannot_refuse_it():
    w = team_of_four()
    w, t = T.send(w, "asker", ("agent", "asker"), SEAT, "review this")
    assert code(T.refuse_task, w, "p1", t) == "not_custodian"     # refused, never silent
    assert w.tasks[t]["open"]
    w = T.refuse_task(T.take_task(w, "p1", t, via="agent"), "p1", t)
    assert w.tasks[t]["ending"] == "refused"


def test_a_gated_task_is_refused_by_nobody():
    w = space_of_four(unattended_cap=1)
    w, _ = T.send(w, "ana", ANA, BO, "one")
    w, t = T.send(w, "cy", CY, BO, "gated")
    assert code(T.refuse_task, w, "bo", t) == "gated"              # refused, never silent
    assert w.tasks[t]["open"] and w.tasks[t]["gated"]


# ---- a revoke of a principal voids its records since an entry, for what is still open (§10) ----
def test_a_revoked_principals_records_stop_counting_on_open_tasks_and_a_closed_task_stays_closed():
    w = space_of_four()
    w, t1 = T.send(w, "ana", ANA, BO, "one")
    w, t2 = T.send(w, "ana", ANA, BO, "two")
    w = R.witness(w, "cy", CY, t1)
    w = R.witness(w, "cy", CY, t2)
    w = (lambda _w: S.answer(_w, "bo", t1, as_seat=seat_of(_w, "bo", t1)))(T.take_task(w, "bo", t1))                  # t1 closed while cy's record counted
    w = S.revoke(w, "owner", "cy")
    rec = {f["task"]: f.get("void", False) for f in w.evidence if f["kind"] == "record"}
    assert rec == {t1: False, t2: True} and w.tasks[t1]["ending"] == "completed"
    assert not any(b["live"] for b in w.bindings.values() if b["holder"] == "cy")


def agents_and_files():
    """ana and bo attend their agents' seats; `files` matches by prefix, has three places, and its leases are broken
    by work after 100 s of silence."""
    w = S.space()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    for p in ("ana", "bo"):
        w, _ = S.take(w, p, "agent", p)
    return S.rule(w, "owner", "role", "files", match="prefix", places=3, eligible="any", lease=100)


# ---- which hold an act is made under; a capacity named by a hold's id ----
def test_an_act_is_made_under_the_exact_hold_of_its_seat_else_under_the_one_taken_first():
    """An act at a seat that several holds cover is made under the hold of exactly that seat, else the one taken first.

    Scenario: at 0 bo's seat takes, in this order, `files/src/a`, `files/src`, `files/src/a/b` and `files/src/b`, each
    with a lease that work breaks after 100 s. At 60 bo takes a task sent to `files/src/b`, which `files/src` covers
    too; at 70 one sent to `files/src/a/b/x`, which `files/src/a`, `files/src` and `files/src/a/b` cover, none exactly.
    Each take is work under the hold it is made under, and renews its lease. The courier passes at 165 (§2, §3.1,
    §3.2).

    Expected behavior:
    - `files/src/a`, the first taken of the three that cover `files/src/a/b/x`, neither the widest nor the narrowest,
      is live: renewed at 70;
    - `files/src/b` has lapsed at 160: renewed at 60 by the take at its own seat, though `files/src` was taken first;
    - `files/src` and `files/src/a/b`, never renewed, have lapsed at 100.
    """
    w = agents_and_files()
    holds = {}
    for point in ("src/a", "src", "src/a/b", "src/b"):
        w, holds[point] = S.take(w, "bo", "files", point, as_seat=BO)
    w, exact = S.send(S.tick(w, 60), "ana", ANA, ("files", "src/b"), "one")
    w, _ = S.take(w, "bo", exact, as_seat=BO)
    w, below = S.send(S.tick(w, 10), "ana", ANA, ("files", "src/a/b/x"), "two")
    w, _ = S.take(w, "bo", below, as_seat=BO)
    w = S.courier(S.tick(w, 95))
    ends = {point: (S.read(w, {"hold": b})["ended"], S.read(w, {"hold": b})["ended_at"]) for point, b in holds.items()}
    assert ends == {"src/a": (None, None), "src/b": ("lapsed", 160), "src": ("lapsed", 100),
                    "src/a/b": ("lapsed", 100)}


def test_a_capacity_may_be_named_by_its_holds_id():
    """A capacity may be named by the id of the hold that carries it.

    Scenario: bo's seat holds `review/space`. bo sends cy a task as `agent/bo`, naming that hold's id as his capacity
    (§2, §8.1 step 5).

    Expected behavior:
    - the task opens, waiting at `agent/cy`;
    - the send's entry names bo, `agent/bo` and the hold's id as its author.
    """
    w = S.space()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "review", places=2, eligible="any")
    for p in ("bo", "cy"):
        w, _ = S.take(w, p, "agent", p)
    w, held = S.take(w, "bo", "review", "space", as_seat=BO)
    w, t = S.send(w, "bo", BO, CY, "for the team", capacity=held)
    assert (S.read(w, {"task": t})["position"], S.read(w, {"task": t})["to"]) == ("waiting", CY)
    assert [e for e in w.entries if e["act"] == "send"][-1]["author"] == {"principal": "bo", "seat": BO,
                                                                       "capacity": held}
