# SPDX-License-Identifier: Apache-2.0
"""Holds (§3): the token of a chain and the mark that orders nothing (§3.3, rule 3), a renewal and its generation
(§3.3, rule 1), the places in force (§3.3, rule 2), a place's delay after a lapse (§3.2), a seat that reads
as vacant (§3.1), an offer that stands after its take (§3.3, rule 1), an interval over numbers (§3.1), a
crossing told to its two holders (§3.3, rule 6), and what renews a lease: a heartbeat, and work under the hold
(§3.1, §3.2)."""
import pytest

from kernel import holds as H, surface as S
from kernel.props import check
from kernel.world import Refused, World
from seats import hold_seat, set_lines

K1, K2, K3 = ("agent", "k1"), ("agent", "k2"), ("agent", "k3")
ANA, BO, CY = ("agent", "ana"), ("agent", "bo"), ("agent", "cy")


def fleet(**sw):
    w = World(**sw)
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    for p, k in (("p1", "k1"), ("p2", "k2"), ("p3", "k3")):
        w, _ = H.take(w, p, "agent", k)
    return w


def code(fn, *a, **kw):
    with pytest.raises(Refused) as r:
        fn(*a, **kw)
    return r.value.code


def first(bad, prefix):
    return [b for b in bad if b.startswith(prefix)]


def co_holders():
    w = fleet()
    w = S.rule(w, "owner", "role", "edit", scope="path", match="prefix", places=2)
    w, c1 = H.take(w, "p1", "edit", "/a", as_seat=K1)
    w, c2 = H.take(w, "p2", "edit", "/a", as_seat=K2)
    return w, c1, c2


def space_of_four(**lines):
    w = World()
    w = S.rule(w, "owner", "role", "agent", carries=("witness",), scope="key", eligible="any")
    for p in ("ana", "bo", "cy", "dee"):
        w, _ = H.take(w, p, "agent", p)
    w = set_lines(w, lines)
    return w


def with_a_claim(lease):
    """p1 attends k1, and k1 holds a claim whose lease is broken by work."""
    w = fleet()
    w = S.rule(w, "owner", "role", "edit", eligible="any", lease=lease, keepalive=False)
    w, bid = H.take(w, "p1", "edit", "/a", as_seat=K1)
    return w, bid


# ---- the holders of a role with more than one place hold together, and their tokens carry no order (§3.3, rule 3) ----
def test_co_holders_of_a_role_with_two_places_show_the_generation_marked_as_ordering_nothing():
    w, c1, c2 = co_holders()
    assert H.token(w, w.bindings[c1], "p1") == H.token(w, w.bindings[c2], "p2") == (w.G, None)
    w, ok2 = H.effect(w, "p2", c2, "repo")
    w, ok1 = H.effect(w, "p1", c1, "repo")              # neither fences the other
    assert ok2 and ok1 and check(w) == []


@pytest.mark.parametrize("mark,accepted", [("accepted", True), ("refused", False)])
def test_a_mark_that_orders_nothing_where_a_token_of_one_place_of_its_generation_was_seen(mark, accepted):
    w = fleet()
    w.counts["unordered_mark"] = mark                  # §3.3 rule 3: accepted is the text's; refused is not
    w = S.rule(w, "owner", "role", "lock", match="prefix", places=1)
    w = S.rule(w, "owner", "role", "edit", match="prefix", places=2)
    w, c1 = H.take(w, "p1", "lock", "/a", as_seat=K1)
    w, ok = H.effect(w, "p1", c1, "repo")
    w, c2 = H.take(w, "p2", "edit", "/a", as_seat=K2)
    w, ok2 = H.effect(w, "p2", c2, "repo")
    assert ok and ok2 is accepted


def test_the_mark_is_accepted_by_default_and_a_resource_never_refuses_a_live_holder_for_good():
    w = fleet()
    w = S.rule(w, "owner", "role", "lock", match="prefix", places=1)
    w = S.rule(w, "owner", "role", "edit", match="prefix", places=2)
    w, c1 = H.take(w, "p1", "lock", "/a", as_seat=K1)
    w, _ = H.effect(w, "p1", c1, "repo")
    w, c2 = H.take(w, "p2", "edit", "/a", as_seat=K2)
    w, ok2 = H.effect(w, "p2", c2, "repo")
    assert ok2


def test_a_resource_refuses_a_mark_of_a_generation_older_than_one_it_has_seen():
    w = fleet()
    w = S.rule(w, "owner", "role", "edit", match="prefix", places=2)
    w, c1 = H.take(w, "p1", "edit", "/a", as_seat=K1)
    w = H.backup(w)
    w = H.restore(w)                                     # generation 2; the hold of generation 1 has ended
    for p, k in (("p2", "k2"),):
        w, _ = H.take(w, p, "agent", k)
    w, c2 = H.take(w, "p2", "edit", "/a", as_seat=K2)
    w, ok2 = H.effect(w, "p2", c2, "repo")
    w, ok1 = H.effect(w, "p1", c1, "repo")              # a holder from before the restore: fenced, as in version 4
    assert ok2 and not ok1


def test_a_pool_whose_seat_holds_a_claim_of_one_place_shows_one_token_and_a_restart_moves_none():
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "pool", scope="key", eligible="any", places=2)
    w = S.rule(w, "owner", "role", "lock", eligible="any", places=1)
    w, ra = H.take(w, "pa", "agent", "a")
    w, c1 = H.take(w, "pa", "lock", "repo/x", as_seat=("agent", "a"))
    w, ok = H.effect(w, "pa", c1, "repo/x")
    w = (lambda _w: S.release(_w, "pa", c1, as_seat=hold_seat(_w, c1)))(w)
    w, _ = H.take(w, "r1", "pool", "x")
    w, _ = H.take(w, "r2", "pool", "x")
    w, c2 = H.take(w, "r1", "lock", "repo/x", as_seat=("pool", "x"))
    t1, t2 = H.token(w, w.bindings[c2], "r1"), H.token(w, w.bindings[c2], "r2")
    assert t1 == t2 and t1 > H.token(w, w.bindings[c1], "pa")    # later than the former holder's
    w, _ = H.take(w, "r2", "pool", "x")                          # a runtime of the pool starts again
    assert H.token(w, w.bindings[c2], "r2") == t1                # its registration has two places: no token moves
    w, ok1 = H.effect(w, "r1", c2, "repo/x")
    w, ok2 = H.effect(w, "r2", c2, "repo/x")
    assert ok and ok1 and ok2 and check(w) == []


def test_a_change_to_the_seats_role_moves_no_token_of_a_live_holder():
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "lock", eligible="any", places=1)
    w, ra = H.take(w, "pa", "agent", "a")
    w, c1 = H.take(w, "pa", "lock", "repo/x", as_seat=("agent", "a"))
    w, ra = H.take(w, "pa", "agent", "a")                        # a new start: the latest take of the chain
    before = H.token(w, w.bindings[c1], "pa")
    w, ok = H.effect(w, "pa", c1, "repo/x")
    w = H.amend_role(w, "owner", "agent", places=2)
    w, ok2 = H.effect(w, "pa", c1, "repo/x")
    assert ok and ok2 and H.token(w, w.bindings[c1], "pa") == before


def test_a_token_of_a_role_with_one_place_is_still_larger_than_every_one_before_it():
    w = fleet()
    w = S.rule(w, "owner", "role", "edit", scope="path", match="prefix", places=1, lease=5)
    w, c1 = H.take(w, "p1", "edit", "/a", as_seat=K1)
    w = H.tick(w, 10)
    w, c2 = H.take(w, "p2", "edit", "/a", as_seat=K2)
    assert H.token(w, w.bindings[c2], "p2") > H.token(w, w.bindings[c1], "p1")
    w, ok2 = H.effect(w, "p2", c2, "repo")
    w, ok1 = H.effect(w, "p1", c1, "repo")
    assert ok2 and not ok1 and check(w) == []


def test_the_checker_catches_a_token_of_one_place_that_carries_no_order(monkeypatch):
    real = H.token
    monkeypatch.setattr(H, "token", lambda w, b, principal=None: (w.G, 0) if b["role"] == "edit" else real(w, b, principal))
    w = fleet()
    w = S.rule(w, "owner", "role", "edit", scope="path", match="prefix", places=1, lease=5)
    w, c1 = H.take(w, "p1", "edit", "/a", as_seat=K1)
    w = H.tick(w, 10)
    w, c2 = H.take(w, "p2", "edit", "/a", as_seat=K2)
    w, _ = H.effect(w, "p2", c2, "repo")
    w, _ = H.effect(w, "p1", c1, "repo")                # the deliberate mistake lets the former holder in
    assert first(check(w), "P10 fencing")


# ---- a take of a hold its seat already has renews it, and moves no generation and no token (§3.3, rules 1 and 3) ----
def test_a_seats_take_of_a_hold_it_already_has_renews_its_lease_and_moves_no_generation_and_no_token():
    w = fleet()
    w = S.rule(w, "owner", "role", "edit", scope="path", match="prefix", places=1, lease=50)
    w, c = H.take(w, "p1", "edit", "/a", as_seat=K1)
    before = (w.bindings[c]["gen"], H.token(w, w.bindings[c], "p1"))
    w = H.tick(w, 40)
    w, c2 = H.take(w, "p1", "edit", "/a", as_seat=K1)
    assert c2 == c and (w.bindings[c]["gen"], H.token(w, w.bindings[c], "p1")) == before
    w = H.courier(H.tick(w, 40))
    assert w.bindings[c]["live"] and check(w) == []                    # the lease was renewed


def test_a_principals_take_of_its_seat_with_no_incarnation_is_still_a_new_start():
    w = fleet()
    reg = next(b for b, x in w.bindings.items() if x["holder"] == "p1")
    gen = w.bindings[reg]["gen"]
    w, _ = H.take(w, "p1", "agent", "k1")
    assert w.bindings[reg]["gen"] == gen + 1


# ---- a change to a role revokes nobody; where `places` shrinks, takes are refused until the count is within it (§3.3) ----
def test_a_role_whose_places_shrink_keeps_its_holders_and_refuses_takes_until_the_count_is_within_it():
    w = fleet()
    w = S.rule(w, "owner", "role", "edit", scope="path", match="prefix", places=2)
    w, c1 = H.take(w, "p1", "edit", "/a", as_seat=K1)
    w, c2 = H.take(w, "p2", "edit", "/a", as_seat=K2)
    w = H.amend_role(w, "owner", "edit", places=1)
    assert w.bindings[c1]["live"] and w.bindings[c2]["live"] and check(w) == []   # it revokes nobody
    assert code(H.take, w, "p3", "edit", "/a", as_seat=K3) == "full"
    w, c1 = H.take(w, "p1", "edit", "/a", as_seat=K1)                             # a renewal adds no unit
    w = (lambda _w: S.release(_w, "p1", c1, as_seat=hold_seat(_w, c1)))(w)
    assert code(H.take, w, "p3", "edit", "/a", as_seat=K3) == "full"            # one held, one place: still full
    w = (lambda _w: S.release(_w, "p2", c2, as_seat=hold_seat(_w, c2)))(w)
    w, c3 = H.take(w, "p3", "edit", "/a", as_seat=K3)
    assert check(w) == []


def test_the_checker_catches_a_take_past_the_places_in_force(monkeypatch):
    w = fleet()
    w = S.rule(w, "owner", "role", "edit", scope="path", match="prefix", places=2)
    w, _ = H.take(w, "p1", "edit", "/a", as_seat=K1)
    w = H.amend_role(w, "owner", "edit", places=1)
    monkeypatch.setattr(H, "depth", lambda w, name, region, units, skip=None: (0, []))   # the mistake: no count
    w, _ = H.take(w, "p2", "edit", "/a", as_seat=K2)
    assert first(check(w), "P1 capacity")


# ---- a place that lapsed stays unavailable for its delay, whatever ended it but its holder's own act (§3.2) ----
@pytest.mark.parametrize("how", ["revoke", "term"])
def test_a_place_that_lapsed_by_a_revoke_or_its_term_keeps_its_delay(how):
    w = fleet()
    w = S.rule(w, "owner", "role", "edit", scope="path", match="prefix", places=1, delay=100, term=10 if how == "term" else None)
    w, c = H.take(w, "p1", "edit", "/a", as_seat=K1)
    w = H.revoke(w, "owner", c, "removed") if how == "revoke" else H.courier(H.tick(w, 10))
    assert not w.bindings[c]["live"]
    assert code(H.take, w, "p2", "edit", "/a", as_seat=K2) == "full"
    w = H.tick(w, 101)
    w, _ = H.take(w, "p2", "edit", "/a", as_seat=K2)
    assert check(w) == []


def test_a_place_that_was_released_is_free_at_once():
    w = fleet()
    w = S.rule(w, "owner", "role", "edit", scope="path", match="prefix", places=1, delay=100)
    w, c = H.take(w, "p1", "edit", "/a", as_seat=K1)
    w = (lambda _w: S.release(_w, "p1", c, as_seat=hold_seat(_w, c)))(w)
    w, _ = H.take(w, "p2", "edit", "/a", as_seat=K2)


def test_a_place_that_a_restore_ended_keeps_its_delay():
    w = space_of_four()
    w = S.rule(w, "owner", "role", "edit", places=1, delay=100)
    w, c = H.take(w, "ana", "edit", "x", as_seat=ANA)
    w = H.backup(w)
    w = H.restore(w)
    for p in ("ana", "bo"):
        w, _ = H.take(w, p, "agent", p)
    assert code(H.take, w, "bo", "edit", "x", as_seat=BO) == "full"
    w = H.tick(w, 101)
    w, _ = H.take(w, "bo", "edit", "x", as_seat=BO)


# ---- below the lower end of `places` a seat reads as vacant (§3.1) ----
def test_a_seat_below_the_lower_end_of_its_places_reads_as_vacant():
    w = World()
    w = S.rule(w, "owner", "role", "agent", carries=("witness",), scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "crew", eligible="any", places=(2, 3))
    w = S.rule(w, "owner", "role", "lock", eligible="any", places=None)
    for p in ("a", "b"):
        w, _ = H.take(w, p, "agent", p)
    assert H.vacant(w, ("agent", "zed")) and not H.vacant(w, ("lock", "any"))
    w, _ = H.take(w, "a", "crew", "night", as_seat=("agent", "a"))
    assert H.vacant(w, ("crew", "night"))
    w, _ = H.take(w, "b", "crew", "night", as_seat=("agent", "b"))
    assert not H.vacant(w, ("crew", "night")) and check(w) == []


# ---- a lease lapses when its silence reaches its length (§3.3) ----
def test_a_lease_lapses_when_its_silence_reaches_its_length_and_not_before():
    w, bid = with_a_claim(lease=5)
    w = H.courier(H.tick(w, 4))
    assert w.bindings[bid]["live"]
    w = H.courier(H.tick(w, 1))
    assert not w.bindings[bid]["live"] and w.bindings[bid]["ended_at"] == 5 and check(w) == []


def agents(*principals, places=1):
    """A space whose agents' role any principal may take, with each principal attending its own agent's seat."""
    w = S.space()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any", places=places)
    for p in principals:
        w, _ = S.take(w, p, "agent", p)
    return w


def unsigned(read):
    """A hold's read without its token, whose revision is the take's place in the ledger."""
    return {k: v for k, v in read.items() if k != "token"}


# ---- an offer stands after its take; an interval; a crossing ----
def test_an_offer_of_a_seat_stands_after_its_take():
    """An offer of a seat stands after the take it let land, so its taker may take the seat again.

    Scenario: the owner declares the agents' role, whose seats only its declarer and whom it offers may take, and
    offers `agent/bo` to bo by `assign`. bo takes the seat, releases it and takes it again; cy, offered nothing, takes
    `agent/cy` (§3.2, §3.3 rule 1, §7).

    Expected behavior:
    - bo's second take is admitted: its registration of `agent/bo` is live, at generation 2, of one unit;
    - cy's take is refused `not_eligible`.
    """
    w = S.space()
    w = S.rule(w, "owner", "role", "agent", scope="key")
    w = S.assign(w, "owner", "agent", "bo", "bo")
    w, first = S.take(w, "bo", "agent", "bo")
    w = S.release(w, "bo", first, as_seat=BO)
    w, again = S.take(w, "bo", "agent", "bo")
    assert unsigned(S.read(w, {"hold": again})) == dict(seat=BO, holder="bo", live=True, ended=None, ended_at=None,
                                                        generation=2, units=1)
    assert code(S.take, w, "cy", "agent", "cy") == "not_eligible"


def test_an_interval_of_seats_is_over_numbers_up_to_its_last():
    """An interval of seats runs over numbers, from its first up to, and not including, its last.

    Scenario: `room` matches by interval, with one place. bo's seat takes the interval from 2 to 10 of `room/r`; then
    cy's seat takes the interval from 10 to 20, and ana's the one from 9 to 10. As text, `9` would sort after `10`
    (§3.1).

    Expected behavior:
    - cy's take is admitted: its hold of the interval from 10 to 20 is live, held by `agent/cy`, at generation 1;
    - ana's take is refused `full`, naming `agent/bo` as the holder.
    """
    w = S.rule(agents("ana", "bo", "cy"), "owner", "role", "room", match="interval")
    w, _ = S.take(w, "bo", "room", ("r", 2, 10), as_seat=BO)
    w, beside = S.take(w, "cy", "room", ("r", 10, 20), as_seat=CY)
    assert unsigned(S.read(w, {"hold": beside})) == dict(seat=("room", ("r", 10, 20)), holder=CY, live=True,
                                                         ended=None, ended_at=None, generation=1, units=1)
    with pytest.raises(Refused) as r:
        S.take(w, "ana", "room", ("r", 9, 10), as_seat=ANA)
    assert (r.value.code, r.value.details["holders"]) == ("full", ["agent/bo"])


def test_a_crossing_is_told_to_the_two_holders_alone():
    """A take that crosses another hold is told to the two holders and to no other seat.

    Scenario: `charting` is an advisory claim, with no upper end to its places. bo's seat takes `charting/p1`, then
    cy's seat takes it too (§3.2, §3.3 rule 6, §4.6).

    Expected behavior:
    - `agent/bo`'s head holds one `crossing`, naming cy's hold;
    - `agent/cy`'s head holds one `crossing`, naming bo's hold;
    - `agent/ana`'s head holds nothing.
    """
    w = S.rule(agents("ana", "bo", "cy"), "owner", "role", "charting", places=None, eligible="any")
    w, bos = S.take(w, "bo", "charting", "p1", as_seat=BO)
    w, cys = S.take(w, "cy", "charting", "p1", as_seat=CY)
    assert S.read(w, {"head": BO}) == [{"word": "crossing", "fact": cys}]
    assert S.read(w, {"head": CY}) == [{"word": "crossing", "fact": bos}]
    assert S.read(w, {"head": ANA}) == []


# ---- a heartbeat on a binding is taken from any principal that attends the seat that holds it (§3.1, §3.2) ----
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
    w, b = S.take(w, "ana", "lock", "x", as_seat=K1)
    w, runner = S.take(w, "ana", "runner", "r1")
    w = S.courier(S.tick(S.heartbeat(S.heartbeat(S.tick(w, 60), "bo", b), "bo", runner), 60))
    ended = ("live", "ended", "ended_at")
    assert S.read(w, {"hold": b})["live"]
    assert {k: S.read(w, {"hold": runner})[k] for k in ended} == {"live": False, "ended": "lapsed", "ended_at": 100}
    w = S.courier(S.tick(S.heartbeat(S.tick(w, 30), "cy", b), 20))
    assert {k: S.read(w, {"hold": b})[k] for k in ended} == {"live": False, "ended": "lapsed", "ended_at": 160}


# ---- work under a hold is any admitted act that names it as its custody (§3.2) ----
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
    review = ("review", "space")
    w = S.space()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "review", eligible="any", lease=100)
    for p in ("ana", "bo"):
        w, _ = S.take(w, p, "agent", p)
    w, b = S.take(w, "bo", "review", "space", as_seat=BO)
    w, t = S.send(w, "ana", ANA, review, "review this", deadline=1000)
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
