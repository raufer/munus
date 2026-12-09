# SPDX-License-Identifier: Apache-2.0
"""Acting as a seat (§2), the replicas of one runtime (§3.3), a registration with no lease (§3.2), the hold an act
is made under where several cover its seat (§3.1), a capacity named by a hold's id (§2), and an `attend` and an act on
a task, each made as the agent's seat it names, with custody counted by seat (§2, §4.4, §4.6)."""
import pytest

from kernel import holds as H, rules as R, surface as S, tasks as T
from kernel.entry import brief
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


FRONT_A, PIA = ("desk", "front/a"), ("agent", "pia")
AS_FRONT_A = {   # each act uma makes as `desk/front/a`, by its word and how she makes it
    "a message to pia": ("send", lambda w: S.send(w, "uma", FRONT_A, PIA, "hello")),
    "a take of bench/one": ("take", lambda w: S.take(w, "uma", "bench", "one", as_seat=FRONT_A)),
    "a rule": ("rule", lambda w: S.rule(w, "uma", "role", "crew", as_seat=FRONT_A, eligible="any")),
}
FIRST = {"the region first": ("front", "front/a"), "the seat first": ("front/a", "front")}


def registered_twice(first, **bench):
    """pia and uma attend their own agent's seats; `desk`, a role whose seats are its keys, matched by prefix, with two
    places and a term of 50; `bench`, a role whose seats parties hold, with two places. uma registers one of the
    region `desk/front` and the seat `desk/front/a` at 0, and the other at 30."""
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    for p in ("pia", "uma"):
        w, _ = S.take(w, p, "agent", p)
    w = S.rule(w, "owner", "role", "desk", scope="key", eligible="any", match="prefix", places=2, term=50)
    w = S.rule(w, "owner", "role", "bench", eligible="any", places=2, **bench)
    w, one = S.take(w, "uma", "desk", FIRST[first][0])
    w, two = S.take(S.tick(w, 30), "uma", "desk", FIRST[first][1])
    return w, one, two


@pytest.mark.parametrize("ends", ["neither", "the first", "both"])
@pytest.mark.parametrize("first", list(FIRST))
@pytest.mark.parametrize("act", list(AS_FRONT_A))
def test_an_act_brings_every_registration_that_covers_its_seat_and_is_made_under_one_that_survives(act, first, ends):
    """An act brings up to date every registration by which its principal attends the seat it acts as, in the order of
    their takes, and is made as that seat while any of them survives: under the one of exactly that seat, else the one
    taken first.

    Scenario: as `registered_twice`, uma registers the region `desk/front` and the seat `desk/front/a`, one at 0 and
    the other at 30, each for a term of 50. Then uma, as `desk/front/a`, sends pia a message, takes `bench/one` or
    makes a rule: at 40, neither registration run out; at 60, the first run out at 50; or at 90, the second run out
    at 80 too (§2: a principal attends a seat by a live registration of it or of a region that covers it; §3.1: an act
    at a seat that several holds of its author cover; §8.1, step 4: the author's own chain, in the order of the takes,
    then the seat again). What vary are the act, which registration is first, and when she acts.

    Expected behavior:
    - at 40, the act is admitted, its entry the one it adds, made by uma as `desk/front/a`;
    - at 60, the first registration ends, `expired` due at 50, and the act is admitted after it, made as before;
    - at 90, it is refused `not_holder`, keeping the ends of both registrations, due at 50 and at 80, in that order.
    """
    w, one, two = registered_twice(first)
    w = S.tick(w, {"neither": 10, "the first": 30, "both": 60}[ends])
    word, made = AS_FRONT_A[act]
    author = dict(principal="uma", seat=FRONT_A, capacity=None)
    if ends == "both":
        with pytest.raises(Refused) as refused:
            made(w)
        assert refused.value.code == "not_holder"
        kept = refused.value.world.entries[len(w.entries):]
        assert [(e["act"], e["effects"][0]["id"], e["due"]) for e in kept] == [("end", one, 50), ("end", two, 80)]
        return
    out = made(w)
    after = (out[0] if isinstance(out, tuple) else out).entries[len(w.entries):]
    ended = [("end", one, 50)] if ends == "the first" else []
    assert [(e["act"], e["effects"][0]["id"], e["due"]) for e in after[:-1]] == ended
    assert (after[-1]["act"], after[-1]["outcome"], after[-1]["author"]) == (word, "admitted", author)


@pytest.mark.parametrize("first", list(FIRST))
def test_a_take_brings_every_registration_of_its_taker_and_the_holds_of_its_place_together(first):
    """A take brings every registration by which its taker attends the seat it is made as together with the holds of
    the place it would take, in the order of their takes, and is admitted while a registration survives.

    Scenario: as `registered_twice`, where `bench`'s term is 20; at 30 uma, as `desk/front/a`, takes `bench/one`. At
    60, her first registration and that binding both run out at 50, and she takes `bench/one` again as
    `desk/front/a` (§3.3, rule 1: a take of a hold its taker had; §8.1, step 4: its chain and the holds of the place,
    in the order of their takes). What varies is which registration is first.

    Expected behavior:
    - the first registration ends, `expired` due at 50, then the binding, `expired` due at 50;
    - the take is admitted after them, a new binding, made by uma as `desk/front/a`.
    """
    w, one, two = registered_twice(first, term=20)
    w, binding = S.take(w, "uma", "bench", "one", as_seat=FRONT_A)
    w = S.tick(w, 30)
    after, taken = S.take(w, "uma", "bench", "one", as_seat=FRONT_A)
    made = after.entries[len(w.entries):]
    assert [(e["act"], e["effects"][0]["id"], e["due"]) for e in made[:-1]] == [("end", one, 50),
                                                                              ("end", binding, 50)]
    assert taken not in (one, two, binding)
    assert (made[-1]["act"], made[-1]["author"]) == ("take", dict(principal="uma", seat=FRONT_A, capacity=None))


def test_an_act_on_a_task_at_a_seat_two_registrations_cover_is_work_under_the_one_of_exactly_that_seat():
    """An act at a seat that two registrations of its principal cover is made under the one of exactly that seat,
    though the other was taken first; a take of a task there is work under it alone.

    Scenario: pia and uma attend their own agent's seats; `desk`, a role whose seats are its keys, matched by prefix,
    with two places, whose leases are broken by work after 100 s of silence. uma registers the region `desk/front` at
    0 and the seat `desk/front/a` at 30. At 60 pia sends a task to `desk/front/a`, and uma, as it, takes the task. At
    135 uma, as `desk/front/a`, sends pia a message (§3.1: an act at a seat that several holds of its author cover is
    made under the hold of exactly that seat; §3.2: work breaks the lease of the hold it is under; §8.1, step 4).

    Expected behavior:
    - the message brings both registrations up to date: the region's, never worked under, ends `lapsed` due at 100;
    - the seat's, worked under at 60, stands, and the message is admitted after that end, made as `desk/front/a`.
    """
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    for p in ("pia", "uma"):
        w, _ = S.take(w, p, "agent", p)
    w = S.rule(w, "owner", "role", "desk", scope="key", eligible="any", match="prefix", places=2, lease=100)
    w, region = S.take(w, "uma", "desk", "front")
    w, exact = S.take(S.tick(w, 30), "uma", "desk", "front/a")
    w, task = S.send(S.tick(w, 30), "pia", PIA, FRONT_A, "for the seat")
    w, _ = S.take(w, "uma", task, as_seat=FRONT_A, task=True)
    w = S.tick(w, 75)
    after, _ = S.send(w, "uma", FRONT_A, PIA, "hello")
    made = after.entries[len(w.entries):]
    assert [(brief(e)[:3], e.get("due")) for e in made[:-1]] == [(("end", region, "lapsed"), 100)]
    assert (made[-1]["act"], made[-1]["author"]) == ("send", dict(principal="uma", seat=FRONT_A, capacity=None))
    assert exact not in [f["id"] for e in made for f in e["effects"]]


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


# ---- an act is made as the agent's seat it names, and none is searched for: an `attend`, an act on a task (§2) ----
def test_an_attend_is_made_as_an_agents_seat_its_author_attends_and_as_any_other_seat_is_refused():
    """An `attend` is made as an agent's seat that its author attends: made as a seat that parties hold, or as an
    agent's seat its author does not attend, it is refused `not_holder`.

    Scenario: ana, bo and cy attend their agents' seats, and bo's holds `review/space`, of two places. ana sends a task
    to `review/space`, which bo takes as `agent/bo` and pulls in the turn `u` at `review/space`. bo then attends the
    turn as `review/space`, then as `agent/cy`, a seat bo does not attend, and then as `agent/bo` (§2, §4.6).

    Expected behavior:
    - the attend made as `review/space` is refused `not_holder`;
    - the attend made as `agent/cy` is refused `not_holder`;
    - the turn is still open after both;
    - the attend made as `agent/bo` ends the turn;
    - the one attend recorded is bo's, made as `agent/bo` with no capacity.
    """
    w = S.space()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "review", places=2, eligible="any")
    regs = {}
    for p in ("ana", "bo", "cy"):
        w, regs[p] = S.take(w, p, "agent", p)
    w, _ = S.take(w, "bo", "review", "space", as_seat=BO)
    w, t = S.send(w, "ana", ANA, SEAT, "for the team")
    w, _ = S.take(w, "bo", t, as_seat=BO)
    w = S.pull(w, "bo", SEAT, "u", fetch=[t], as_seat=BO)
    turn = {"turn": "u", "registration": regs["bo"], "incarnation": 1}
    assert code(S.attend, w, "bo", SEAT, "u") == "not_holder"
    assert code(S.attend, w, "bo", CY, "u") == "not_holder"
    assert S.read(w, turn)["open"]
    w = S.attend(w, "bo", BO, "u")
    assert not S.read(w, turn)["open"]
    attends = [e["author"] for e in w.entries if e["act"] == "attend"]
    assert attends == [{"principal": "bo", "seat": BO, "capacity": None}]


BO2, DESK = ("agent", "bo-2"), ("desk", "front")


def two_seats_of_bo():
    """ana attends `agent/ana`, and bo both `agent/bo` and `agent/bo-2`; both of bo's seats hold `review/space`, of two
    places, and `agent/bo-2` alone holds `desk/front`."""
    w = S.space()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "review", places=2, eligible="any")
    w = S.rule(w, "owner", "role", "desk", eligible="any")
    for p, point in (("ana", "ana"), ("bo", "bo"), ("bo", "bo-2")):
        w, _ = S.take(w, p, "agent", point)
    for seat in (BO, BO2):
        w, _ = S.take(w, "bo", "review", "space", as_seat=seat)
    w, _ = S.take(w, "bo", "desk", "front", as_seat=BO2)
    return w


def test_an_act_on_a_task_is_made_as_the_seat_it_names_and_never_as_another_its_principal_attends():
    """An act on a task is made as the agent's seat it names: made as another agent's seat of its principal, which holds
    neither the task nor its seat, it is refused, though the principal's other seat holds it.

    Scenario: ana attends `agent/ana`, and bo both `agent/bo` and `agent/bo-2`, of which `agent/bo-2` alone holds
    `desk/front`. ana sends a task to `agent/bo-2` and one to `desk/front`, which nobody holds. bo takes each, and
    answers each, as `agent/bo`; then answers each as `agent/bo-2` (§2, §4.4).

    Expected behavior:
    - each take made as `agent/bo` is refused `not_holder`;
    - each answer made as `agent/bo` is refused `not_custodian`;
    - each answer made as `agent/bo-2` is admitted, and its task ends `completed`.
    """
    w = two_seats_of_bo()
    w, at_bo2 = S.send(w, "ana", ANA, BO2, "for the second seat")
    w, at_desk = S.send(w, "ana", ANA, DESK, "for the desk")
    for t in (at_bo2, at_desk):
        assert code(S.take, w, "bo", t, as_seat=BO) == "not_holder"
        assert code(S.answer, w, "bo", t, as_seat=BO) == "not_custodian"
        assert S.read(S.answer(w, "bo", t, as_seat=BO2), {"task": t})["ending"] == "completed"


def _act(act, w, t, seat):
    """One act of bo's on task `t`, made as `seat`, through the surface; returns the space it leaves."""
    if act == "take":
        return S.take(w, "bo", t, as_seat=seat)[0]
    if act == "take of the amendment":
        return S.take(w, "bo", t, as_seat=seat, amend=True)[0]
    if act in ("report", "completion report"):
        return S.report(w, "bo", t, completion=act == "completion report", as_seat=seat)
    return {"answer": S.answer, "refuse": S.refuse, "release": S.release}[act](w, "bo", t, as_seat=seat)


# each act on a task, and what it is refused made as another seat than the one that took the task
REFUSED = {"take": "taken", "report": "not_custodian", "completion report": "not_custodian", "answer": "not_custodian",
           "refuse": "not_custodian", "release": "not_custodian", "take of the amendment": "no_offer"}


@pytest.mark.parametrize("act", list(REFUSED))
def test_a_task_taken_as_one_agents_seat_is_acted_on_as_that_seat_alone(act):
    """A task its principal took as one agent's seat is acted on as that seat alone: made as another of its principal's
    seats that holds the task's seat too, each act is refused, as the seat that took it each is admitted.

    Scenario: ana attends `agent/ana`, and bo both `agent/bo` and `agent/bo-2`, each of which holds `review/space`, of
    two places. ana sends a task to `review/space` with a deadline at 1,000 seconds, and offers an earlier one, at 500
    seconds, by `amend`; bo takes it as `agent/bo-2`. bo then makes one act on it as `agent/bo`, and the same act as
    `agent/bo-2` (§2, §4.4, §7). What varies is the act: a take, a report on work, a completion report, an answer, a
    refuse, a release, a take of the amendment.

    Expected behavior:
    - made as `agent/bo`, the act is refused: a take `taken`, a take of the amendment `no_offer`, any other
      `not_custodian`;
    - made as `agent/bo-2`, it is admitted, and the latest entry a party made names bo, as `agent/bo-2`, with
      `review/space` as its capacity.
    """
    w = two_seats_of_bo()
    w, t = S.send(w, "ana", ANA, SEAT, "for the team", deadline=1000)
    w = S.amend(w, "ana", t, 500, as_seat=ANA)
    w, _ = S.take(w, "bo", t, as_seat=BO2)
    assert code(_act, act, w, t, BO) == REFUSED[act]
    made = [e["author"] for e in _act(act, w, t, BO2).entries if e["author"] != "plane"]
    assert made[-1] == {"principal": "bo", "seat": BO2, "capacity": SEAT}
