# SPDX-License-Identifier: Apache-2.0
"""Holds (§3): the token of a chain and the mark that orders nothing (§3.3, rule 3), a renewal and its generation
(§3.3, rule 1), the places in force (§3.3, rule 2), a place's delay after a lapse (§3.2), a seat that reads
as vacant (§3.1), an offer that stands after its take (§3.3, rule 1), an interval over numbers (§3.1), a
crossing told to its two holders (§3.3, rule 6), and what renews a lease: a heartbeat, and work under the hold
(§3.1, §3.2)."""
import pytest

from kernel import holds as H, surface as S
from kernel.entry import brief
from kernel.props import check
from kernel.world import Refused, World
from record.driver import NO_LINES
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


# ---- a change to a role moves when its live holds fall due, so the courier ends them by the role as it now stands (§3.3, §8.2) ----
def test_a_lease_shortened_by_an_amendment_ends_a_live_hold_at_the_courier_by_the_new_lease():
    """A lease shortened by an amendment ends a live hold at the courier by the new lease, not the old one.

    Scenario: `edit` is declared with two places and a lease of 20 that a heartbeat keeps; p1 and p2 each take `edit/a`
    as their seats at 0; at 1 the owner amends `edit` to a lease of 5; at 4 p2's heartbeat names its hold; the courier
    passes at 7, and again at once.

    Expected behavior:
    - after the first pass p1's hold has ended, lapsed, at 5, and p2's, whose heartbeat broke its silence, is live;
    - the second pass changes nothing.
    """
    w = fleet()
    w = S.rule(w, "owner", "role", "edit", eligible="any", places=2, lease=20, keepalive=True)
    w, c1 = S.take(w, "p1", "edit", "a", as_seat=K1)
    w, c2 = S.take(w, "p2", "edit", "a", as_seat=K2)
    w = S.tick(w, 1)
    w = S.rule(w, "owner", "role", "edit", lease=5)
    w = S.tick(w, 3)
    w = S.heartbeat(w, "p2", c2)
    w = S.tick(w, 3)
    w = S.courier(w)
    after = w.clone()
    w = S.courier(w)
    assert (w.bindings[c1]["live"], w.bindings[c1]["how"], w.bindings[c1]["ended_at"]) == (False, "lapsed", 5)
    assert w.bindings[c2]["live"]
    assert w.bindings == after.bindings and check(w) == []


def test_a_term_added_by_an_amendment_ends_a_live_hold_at_the_courier():
    """A term added by an amendment to a role with none ends a live hold at the courier once it has run.

    Scenario: `edit` is declared with two places and neither a lease nor a term; p1 takes `edit/a` as its seat at 0; at
    1 the owner amends `edit` to a term of 5; at 3 p2 takes `edit/a` as its seat; the courier passes at 7, and again at
    once.

    Expected behavior:
    - after the first pass p1's hold has ended at its term, at 5, and p2's, whose term runs to 8, is live;
    - the second pass changes nothing.
    """
    w = fleet()
    w = S.rule(w, "owner", "role", "edit", eligible="any", places=2, lease=None)
    w, c1 = S.take(w, "p1", "edit", "a", as_seat=K1)
    w = S.tick(w, 1)
    w = S.rule(w, "owner", "role", "edit", term=5)
    w = S.tick(w, 2)
    w, c2 = S.take(w, "p2", "edit", "a", as_seat=K2)
    w = S.tick(w, 4)
    w = S.courier(w)
    after = w.clone()
    w = S.courier(w)
    assert (w.bindings[c1]["live"], w.bindings[c1]["ended_at"]) == (False, 5)
    assert w.bindings[c2]["live"]
    assert w.bindings == after.bindings and check(w) == []

# ---- the courier brings the ends of holds until none is left, before the deadlines of tasks (§8.2, step 1) ----
QUIN, RAE, UMA, PIA = ("agent", "quin"), ("agent", "rae"), ("agent", "uma"), ("agent", "pia")
FRONT, BOT = ("desk", "front"), ("bot", "q")


def a_presence_binding_older_than_its_seats_registration(deadline=None):
    """pia, quin, rae and uma each attend their own agent's seat. `desk`'s lease is broken by presence, with no
    silence, with two places; `bot`, a role whose seats are its keys, holds for a term of 50, with two places. quin
    takes `bot/q`, and as it `desk/front`; pia sends `desk/front` a task, with the deadline given, and where it has
    one quin, as `bot/q`, takes it under that binding. At 60, his registration run out, quin takes `bot/q` again,
    until 110, after the binding; nobody else attends `bot/q`. Returns the space at 115, with that registration, the
    binding and the task."""
    w = agents("pia", "quin", "rae", "uma")
    w = S.rule(w, "owner", "role", "desk", eligible="any", by_presence=True, places=2)
    w = S.rule(w, "owner", "role", "bot", scope="key", eligible="any", term=50, places=2)
    w, _ = S.take(w, "quin", "bot", "q")
    w, binding = S.take(w, "quin", "desk", "front", as_seat=BOT)
    w, task = S.send(w, "pia", PIA, FRONT, "for the desk", **({"deadline": deadline} if deadline else {}))
    if deadline:
        w, _ = S.take(w, "quin", task, as_seat=BOT, task=True)
    w, registration = S.take(S.tick(w, 60), "quin", "bot", "q")
    return S.tick(w, 55), registration, binding, task


def passed(w):
    """The courier's pass over `w`: the space after it, and each entry it recorded, its words and when it was due."""
    after = S.courier(w)
    return after, [(brief(e)[:3], e.get("due")) for e in after.entries[len(w.entries):]]


def test_the_courier_records_in_one_pass_the_lapse_that_a_registrations_end_makes_due():
    """The courier's step 1 goes on until no end is left: the end of a registration leaves its seat unattended, and a
    binding that seat holds, whose lease presence breaks, lapses in the same pass, though the binding was taken first
    and was looked at while the registration stood.

    Scenario: as `a_presence_binding_older_than_its_seats_registration`, with no task taken. At 115 the courier passes,
    and again at once (§3.2: for a binding, presence is that some principal attends the seat that holds it; §8.2, step
    1: in the order of the takes, until none is left; level-triggered).

    Expected behavior:
    - the first pass records the end of quin's registration, `expired` due at 110, then of the binding, `lapsed` due at
      115, and nothing else;
    - the second pass records nothing.
    """
    w, registration, binding, _ = a_presence_binding_older_than_its_seats_registration()
    w, first = passed(w)
    _, second = passed(w)
    assert first == [(("end", registration, "expired"), 110), (("end", binding, "lapsed"), 115)]
    assert second == []


def test_a_binding_that_a_registrations_end_lapses_at_the_courier_returns_its_task_before_the_task_expires():
    """The ends of holds come before the deadlines of tasks, the ends that one end makes due among them: a binding
    that lapses at the courier once its seat's registration has ended returns the task taken under it to its seat
    before the task's deadline ends it.

    Scenario: as `a_presence_binding_older_than_its_seats_registration`, the task's deadline at 112, and quin, as
    `bot/q`, taking it at 0 under the binding. At 115 the courier passes (§3.3, rule 5: a hold's end returns what was
    in hand to its seat; §8.2: the ends of holds, step 1, until none is left, then the deadlines of tasks, step 4; "a
    registration that lapses as its task's deadline passes returns the task to its seat before the task expires").

    Expected behavior:
    - the pass records the end of quin's registration, `expired` due at 110, then of the binding, `lapsed` due at 115,
      then of the task, `expired` due at 112, and nothing else;
    - the binding's end returned the task to its seat: its custody under the binding ended `returned`.
    """
    w, registration, binding, task = a_presence_binding_older_than_its_seats_registration(deadline=112)
    w, entries = passed(w)
    assert entries == [(("end", registration, "expired"), 110), (("end", binding, "lapsed"), 115),
                       (("end", task, "expired"), 112)]
    assert [(c["binding"], c["outcome"]) for c in w.tasks[task]["custody"]] == [(binding, "returned")]


@pytest.mark.parametrize("bench", ["a lease presence breaks", "a term of 100"])
def test_the_courier_records_the_ends_that_one_registrations_end_makes_due_in_the_order_of_their_takes(bench):
    """The courier brings every hold in the order of the takes that began them, on each pass of its step 1: one
    registration's end lapses each binding its seat holds whose lease presence breaks, the one taken first first, and
    a binding whose term ran out before that end is recorded before it.

    Scenario: pia, quin, rae and uma each attend their own agent's seat. `desk`'s lease is broken by presence, with no
    silence, with two places; `bench`, with two places, has a lease broken by presence, with no silence, or a term of
    100; `bot`, a role whose seats are its keys, holds for a term of 50, with two places. quin takes `bot/q`, and as it
    `desk/front`, then `bench/one`. At 60, his registration run out, quin takes `bot/q` again, until 110, after both
    bindings; nobody else attends `bot/q`. At 115 the courier passes, and again at once (§3.2: for a binding, presence
    is that some principal attends the seat that holds it; §8.2, step 1: in the order of the takes, until none is
    left; level-triggered). What varies is `bench`.

    Expected behavior:
    - under a lease presence breaks, the first pass records the end of quin's registration, `expired` due at 110, then
      of the binding of `desk/front`, `lapsed` due at 115, then of the binding of `bench/one`, `lapsed` due at 115;
    - under a term, it records the end of the binding of `bench/one`, `expired` due at 100, then of the registration,
      then of the binding of `desk/front`, `lapsed` due at 115;
    - the second pass records nothing.
    """
    w = agents("pia", "quin", "rae", "uma")
    w = S.rule(w, "owner", "role", "desk", eligible="any", by_presence=True, places=2)
    lease = dict(by_presence=True) if bench == "a lease presence breaks" else dict(term=100)
    w = S.rule(w, "owner", "role", "bench", eligible="any", places=2, **lease)
    w = S.rule(w, "owner", "role", "bot", scope="key", eligible="any", term=50, places=2)
    w, _ = S.take(w, "quin", "bot", "q")
    w, desk = S.take(w, "quin", "desk", "front", as_seat=BOT)
    w, bench_one = S.take(w, "quin", "bench", "one", as_seat=BOT)
    w, registration = S.take(S.tick(w, 60), "quin", "bot", "q")
    w, first = passed(S.tick(w, 55))
    _, second = passed(w)
    if bench == "a lease presence breaks":
        assert first == [(("end", registration, "expired"), 110), (("end", desk, "lapsed"), 115),
                         (("end", bench_one, "lapsed"), 115)]
    else:
        assert first == [(("end", bench_one, "expired"), 100), (("end", registration, "expired"), 110),
                         (("end", desk, "lapsed"), 115)]
    assert second == []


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


AMENDED = {"never amended": (), "amended to held": (None,), "amended to held and back": (None, "key")}
AS_FRONT = {   # each act uma makes as `desk/front`, by its word and how she makes it
    "a release of her registration": ("release", lambda w, held: S.release(w, "uma", held, as_seat=FRONT)),
    "a message to pia": ("send", lambda w, held: S.send(w, "uma", FRONT, PIA, "hello")),
    "a take of bench/one": ("take", lambda w, held: S.take(w, "uma", "bench", "one", as_seat=FRONT)),
}


@pytest.mark.parametrize("amended", list(AMENDED))
@pytest.mark.parametrize("act", list(AS_FRONT))
def test_an_act_made_as_a_seat_whose_role_no_longer_has_keys_is_written_in_its_capacity_with_no_seat(act, amended):
    """A change to a role revokes nobody, so a principal still attends a seat by its registration once the seat's role
    is amended to one whose seats parties hold; an act it makes as that seat is written in that seat's capacity, with
    no seat, since the seat acted as is an agent's and that seat no longer is.

    Scenario: pia, quin, rae and uma each attend their own agent's seat; `desk`, a role whose seats are its keys, and
    `bench`, a role whose seats parties hold, each with two places. uma takes `desk/front`; the owner amends `desk` to
    a role whose seats parties hold, or amends it so and back, or leaves it. Then uma, as `desk/front`, releases her
    registration of it, sends pia a message, or takes `bench/one` (§1.1: an entry's author, the seat acted as and the
    capacity named; §2: the seat acted as is an agent's; §3.3: a change to a role revokes nobody). What vary are the
    act and the amendment.

    Expected behavior:
    - each is admitted, its entry the one it adds;
    - amended to held, the entry's author is uma with no seat, in the capacity of `desk/front`;
    - never amended, or amended back, the entry's author is uma as `desk/front`, in no capacity.
    """
    w = agents("pia", "quin", "rae", "uma")
    w = S.rule(w, "owner", "role", "desk", scope="key", eligible="any", places=2)
    w = S.rule(w, "owner", "role", "bench", eligible="any", places=2)
    w, registration = S.take(w, "uma", "desk", "front")
    for scope in AMENDED[amended]:
        w = S.rule(w, "owner", "role", "desk", scope=scope)
    word, made = AS_FRONT[act]
    out = made(w, registration)
    after = out[0] if isinstance(out, tuple) else out
    held = amended == "amended to held"
    author = dict(principal="uma", seat=None if held else FRONT, capacity=FRONT if held else None)
    assert [(brief(e)[0], e["author"]) for e in after.entries[len(w.entries):]] == [(word, author)]


TASK_AT = {"desk/front itself": FRONT, "bench/one, which desk/front holds": ("bench", "one")}


@pytest.mark.parametrize("amended", list(AMENDED))
@pytest.mark.parametrize("at", list(TASK_AT))
def test_an_act_on_a_task_made_as_a_seat_whose_role_no_longer_has_keys_is_written_with_no_seat(at, amended):
    """An act on a task made as a seat whose role was amended since to one whose seats parties hold is written with no
    seat, as every other act made as that seat is: the seat acted as is an agent's, and that seat no longer is, so no
    agent's seat holds the seat the act is at, which is its capacity.

    Scenario: pia, quin, rae and uma each attend their own agent's seat; `desk`, a role whose seats are its keys, and
    `bench`, a role whose seats parties hold, each with two places. uma takes `desk/front`, and as it `bench/one`; pia
    sends a task to `desk/front`, or to `bench/one`. The owner amends `desk` to a role whose seats parties hold, or so
    and back, or leaves it. Then uma, as `desk/front`, takes the task (§1.1: at a seat that parties hold, the agent's
    seat that holds it, with that seat as its capacity; §2: the seat acted as is always an agent's; §3.3: a change to
    a role revokes nobody). What vary are the task's seat and the amendment.

    Expected behavior:
    - the take is admitted, its entry the one it adds;
    - amended to held, the entry's author is uma with no seat, in the capacity of the task's seat;
    - never amended, or amended back, it is uma as `desk/front`, in the capacity of `bench/one` where the task is
      there, and in none where it is at `desk/front`.
    """
    w = agents("pia", "quin", "rae", "uma")
    w = S.rule(w, "owner", "role", "desk", scope="key", eligible="any", places=2)
    w = S.rule(w, "owner", "role", "bench", eligible="any", places=2)
    w, _ = S.take(w, "uma", "desk", "front")
    w, _ = S.take(w, "uma", "bench", "one", as_seat=FRONT)
    w, task = S.send(w, "pia", PIA, TASK_AT[at], "for the seat")
    for scope in AMENDED[amended]:
        w = S.rule(w, "owner", "role", "desk", scope=scope)
    after, _ = S.take(w, "uma", task, as_seat=FRONT, task=True)
    held = amended == "amended to held"
    capacity = TASK_AT[at] if held or TASK_AT[at] != FRONT else None
    author = dict(principal="uma", seat=None if held else FRONT, capacity=capacity)
    assert [(brief(e)[0], e["author"]) for e in after.entries[len(w.entries):]] == [("take", author)]


REFUSED_AS_FRONT = {   # each act uma makes as `desk/front` once `desk` is held, the code it is refused, and how
    "a take of bench/one, whose one place pia holds": ("full", lambda w: S.take(w, "uma", "bench", "one",
                                                                                 as_seat=FRONT)),
    "a message to pia, her registration past its term": ("not_holder", lambda w: S.send(w, "uma", FRONT, PIA,
                                                                                         "hello")),
    "a take of bench/one, her registration past its term": ("not_holder", lambda w: S.take(w, "uma", "bench", "one",
                                                                                            as_seat=FRONT)),
}


@pytest.mark.parametrize("act", list(REFUSED_AS_FRONT))
def test_an_act_made_as_a_seat_whose_role_no_longer_has_keys_is_refused_as_any_other(act):
    """A change to a role revokes nobody, so an act made as a seat whose role was amended since to one whose seats
    parties hold is decided as any other act made as that seat: refused, it writes no author, and keeps what fell due
    on its author's own chain.

    Scenario: pia, quin, rae and uma each attend their own agent's seat; `desk`, a role whose seats are its keys, with
    two places and a term of 50; `bench`, a role whose seats parties hold, with one place. pia, as `agent/pia`, takes
    `bench/one`, or does not; uma takes `desk/front` at 0, and at 10 the owner amends `desk` to a role whose seats
    parties hold. Then, at 10 with pia's hold, or at 60 without it, uma, as `desk/front`, takes `bench/one` or sends
    pia a message (§3.3: a change to a role revokes nobody; §8.1: step 4 before the checks, then the seat again and
    the place's `full`; §1.1: a refused act makes no entry, and the ends of its author's own facts stay). What varies
    is the act.

    Expected behavior:
    - at 10, the take is refused `full`, with nothing recorded;
    - at 60, the take and the message are each refused `not_holder`, keeping the end of uma's registration, `expired`
      due at 50, alone.
    """
    w = agents("pia", "quin", "rae", "uma")
    w = S.rule(w, "owner", "role", "desk", scope="key", eligible="any", places=2, term=50)
    w = S.rule(w, "owner", "role", "bench", eligible="any", places=1)
    code, made = REFUSED_AS_FRONT[act]
    full = code == "full"
    if full:
        w, _ = S.take(w, "pia", "bench", "one", as_seat=PIA)
    w, registration = S.take(w, "uma", "desk", "front")
    w = S.rule(S.tick(w, 10), "owner", "role", "desk", scope=None)
    if not full:
        w = S.tick(w, 50)
    with pytest.raises(Refused) as refused:
        made(w)
    kept = refused.value.world if refused.value.world is not None else w
    assert refused.value.code == code
    ends = [] if full else [(("end", registration, "expired"), 50)]
    assert [(brief(e)[:3], e.get("due")) for e in kept.entries[len(w.entries):]] == ends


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


def test_a_hold_ends_at_its_term_where_its_term_ran_out_before_its_lease():
    """A hold ends at the first of its ends: at its term, where its term ran out before its lease.

    Scenario: `agent` declared with a lease of 100 and a term of 300; p1 attends `agent/k1` and renews the
    registration's lease by a heartbeat at 90, 180 and 270; at 400, when its term has run out at 300 and its lease at
    370, p2 takes `agent/k1`, a place p1's registration covers (§5: a fact ends at the first of its ends; §3.2; §8.1,
    step 4).

    Expected behavior:
    - p1's registration has ended `expired`, at 300.
    """
    w = S.space()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any", lease=100, term=300)
    w, registration = S.take(w, "p1", "agent", "k1")
    for _ in range(3):
        w = S.heartbeat(S.tick(w, 90), "p1", registration)
    w, _ = S.take(S.tick(w, 130), "p2", "agent", "k1")
    read = S.read(w, {"hold": registration})
    assert (read["ended"], read["ended_at"]) == ("expired", 300)


def test_a_hold_whose_lease_presence_breaks_still_ends_at_its_term():
    """A hold of a role whose lease presence breaks ends at its term, though its holder is present.

    Scenario: `agent` declared, and `oncall` with a lease broken by presence and a term of 3600, as §3.2's standby
    role; p1 attends `agent/k1` and binds `oncall/week` as that seat; at 4000, p1 still attending `agent/k1`, p2
    attends `agent/k2` and takes `oncall/week` as that seat, a place p1's binding covers (§3.2: a standby role declares
    a lease broken by presence and a term; §5; §8.1, step 4).

    Expected behavior:
    - p1's binding has ended `expired`, at 3600, and p2's take lands.
    """
    w = S.space()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "oncall", eligible="any", by_presence=True, term=3600)
    w, _ = S.take(w, "p1", "agent", "k1")
    w, b = S.take(w, "p1", "oncall", "week", as_seat=("agent", "k1"))
    w, _ = S.take(S.tick(w, 4000), "p2", "agent", "k2")
    w, taken = S.take(w, "p2", "oncall", "week", as_seat=("agent", "k2"))
    read = S.read(w, {"hold": b})
    assert (read["ended"], read["ended_at"], S.read(w, {"hold": taken})["live"]) == ("expired", 3600, True)


def test_an_act_brings_up_to_date_its_own_chain_and_not_a_binding_another_seat_of_its_principal_holds():
    """An act brings up to date its own chain of holds alone, and not a binding that another seat of its principal
    holds.

    Scenario: `agent` declared, and `desk` with a lease of 30; p2 attends `agent/k1` and `agent/k2`, and binds `desk/x`
    as `agent/k1`; at 100, past the binding's lease, p2 takes `agent/k2` again, a new start of its registration there;
    then p3 attends `agent/k3` and takes `desk/x` as that seat, a place the binding covers (§2: the first take's chain
    is p2's registration of `agent/k2`; §8.1, step 4: what falls due elsewhere is the courier's, and an act brings up to
    date the holds covering a place it would take).

    Expected behavior:
    - after p2's take, the binding of `desk/x` is live;
    - after p3's take, it has ended `lapsed`, at 30.
    """
    w = S.space()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "desk", eligible="any", lease=30)
    w, _ = S.take(w, "p2", "agent", "k1")
    w, _ = S.take(w, "p2", "agent", "k2")
    w, b = S.take(w, "p2", "desk", "x", as_seat=("agent", "k1"))
    w, _ = S.take(S.tick(w, 100), "p2", "agent", "k2")
    assert S.read(w, {"hold": b})["live"]
    w, _ = S.take(w, "p3", "agent", "k3")
    w, _ = S.take(w, "p3", "desk", "x", as_seat=("agent", "k3"))
    assert (S.read(w, {"hold": b})["ended"], S.read(w, {"hold": b})["ended_at"]) == ("lapsed", 30)


def test_an_act_brings_up_to_date_the_hold_by_which_its_author_attends_the_seat_it_acts_as():
    """An act brings up to date the hold by which its author attends the seat it acts as, the first link of its chain,
    and is refused once that hold has ended.

    Scenario: under no line of §6.7, `agent` declared with a lease of 30; p1 and p2 attend `agent/k1` and `agent/k2`;
    at 100, past the lease of p1's registration, with no heartbeat, p1 sends to `agent/k2` as `agent/k1` (§2: a
    registration is the first link of the chain; §8.1, step 4, then the seat again).

    Expected behavior:
    - the send is refused `not_holder`;
    - the space it leaves holds p1's registration ended `lapsed`, at 30, the end its way recorded.
    """
    w = S.space(**NO_LINES)
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any", lease=30)
    w, registration = S.take(w, "p1", "agent", "k1")
    w, _ = S.take(w, "p2", "agent", "k2")
    with pytest.raises(Refused) as r:
        S.send(S.tick(w, 100), "p1", ("agent", "k1"), ("agent", "k2"), "late")
    read = S.read(r.value.world, {"hold": registration})
    assert (r.value.code, read["ended"], read["ended_at"]) == ("not_holder", "lapsed", 30)


def test_an_act_on_a_task_brings_up_to_date_the_binding_it_is_made_under():
    """An act on a task at a seat that parties hold brings up to date the binding of the task's seat it is made under,
    a link of its chain, and finds no hold to take the task under once that binding has ended.

    Scenario: under no line of §6.7, `agent` declared, and `lock` with a term of 300; p3 attends `agent/k3` and binds
    `lock/space` as that seat; p2 attends `agent/k2` and sends a task to `lock/space`; at 400, past the binding's term,
    p3 takes the task as `agent/k3` (§2: a binding is a link of the chain; §3.3, rule 5; §8.1, step 4).

    Expected behavior:
    - the take is refused `not_holder`;
    - the space it leaves holds the binding ended `expired`, at 300, the end its way recorded.
    """
    w = S.space(**NO_LINES)
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "lock", eligible="any", term=300)
    w, _ = S.take(w, "p3", "agent", "k3")
    w, b = S.take(w, "p3", "lock", "space", as_seat=("agent", "k3"))
    w, _ = S.take(w, "p2", "agent", "k2")
    w, t = S.send(w, "p2", ("agent", "k2"), ("lock", "space"), "for the lock")
    with pytest.raises(Refused) as r:
        S.take(S.tick(w, 400), "p3", t, as_seat=("agent", "k3"))
    read = S.read(r.value.world, {"hold": b})
    assert (r.value.code, read["ended"], read["ended_at"]) == ("not_holder", "expired", 300)


def test_a_hold_whose_lease_and_term_run_out_at_one_instant_ends_by_its_lease():
    """A hold whose lease and term run out at one instant ends by its lease, at that instant.

    Scenario: `agent` declared with a lease of 100 and a term of 100; p1 attends `agent/k1`, with no heartbeat; at 150,
    p2 takes `agent/k1`, a place p1's registration covers (§5: a fact ends at the first of its ends, and where a
    hold's lease and its term end at one instant, the end recorded is its lease's).

    Expected behavior:
    - p1's registration has ended `lapsed`, at 100.
    """
    w = S.space()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any", lease=100, term=100)
    w, registration = S.take(w, "p1", "agent", "k1")
    w, _ = S.take(S.tick(w, 150), "p2", "agent", "k1")
    read = S.read(w, {"hold": registration})
    assert (read["ended"], read["ended_at"]) == ("lapsed", 100)


def presence_space(term=None):
    """Returns a space where p1 attended `agent/k1` from 0 to 50 and bound `oncall/week` as that seat, `oncall` with a
    lease of 100 broken by presence and the term given; and the binding."""
    w = S.space()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "oncall", eligible="any", lease=100, by_presence=True, term=term)
    w, registration = S.take(w, "p1", "agent", "k1")
    w, b = S.take(w, "p1", "oncall", "week", as_seat=("agent", "k1"))
    return S.release(S.tick(w, 50), "p1", registration, as_seat=("agent", "k1")), b


def test_a_presence_leases_silence_runs_from_its_seat_last_attended():
    """A lease that presence breaks runs its silence from the instant the seat that holds it was last attended, not
    from when anything first looked.

    Scenario: `agent` declared, and `oncall` with a lease of 100 broken by presence; p1 attends `agent/k1`, binds
    `oncall/week` as that seat, and releases its registration at 50; nothing looks until 1000, when p2 attends
    `agent/k2` and takes `oncall/week` as that seat, a place p1's binding covers (§3.2: where presence breaks a
    binding's lease, its silence runs from the instant that seat was last attended; §8.1, step 4).

    Expected behavior:
    - p1's binding has ended `lapsed`, at 150, and p2's take lands.
    """
    w, b = presence_space()
    w, _ = S.take(S.tick(w, 950), "p2", "agent", "k2")
    w, taken = S.take(w, "p2", "oncall", "week", as_seat=("agent", "k2"))
    read = S.read(w, {"hold": b})
    assert (read["ended"], read["ended_at"], S.read(w, {"hold": taken})["live"]) == ("lapsed", 150, True)


def test_a_presence_lease_whose_seat_was_left_ends_at_its_silence_before_its_term():
    """A hold whose lease presence breaks, and whose seat was left, ends by its lease when its silence runs out before
    its term, however late the first look.

    Scenario: `agent` declared, and `oncall`, §3.2's standby role, with a lease of 100 broken by presence and a term of
    3600; p1 attends `agent/k1`, binds `oncall/week` as that seat, and releases its registration at 50; nothing looks
    until 4000, when p2 attends `agent/k2` and takes `oncall/week` as that seat (§3.2; §5: a hold ends at the first of
    its ends).

    Expected behavior:
    - p1's binding has ended `lapsed`, at 150, not `expired` at its term.
    """
    w, b = presence_space(term=3600)
    w, _ = S.take(S.tick(w, 3950), "p2", "agent", "k2")
    w, _ = S.take(w, "p2", "oncall", "week", as_seat=("agent", "k2"))
    read = S.read(w, {"hold": b})
    assert (read["ended"], read["ended_at"]) == ("lapsed", 150)


# ---- a seat is attended by each principal that attends it, by a region of its role too, and by no seat (§3.2) ----
def a_binding_of_a_seat_another_holds(how, again):
    """pia, quin, rae and uma each attend their own agent's seat. `crew`, a role whose seats are its keys, holds for a
    term of 50, with three places; `desk`'s lease is broken by presence, with no silence, with two places. quin takes
    his seat of `crew` and, as it, `desk/front`; pia sends `desk/front` a task, and a selection of `desk/front` and
    `agent/rae` under the line `one`. Another party holds quin's seat beside him, as `how` says:
    - `a region`: `crew` matches by prefix, quin's seat is `crew/x/y`, and rae takes the region `crew/x`, which covers
      it;
    - `a seat`: quin's seat is `crew/x`; the owner amends `crew` to a role whose seats parties hold, uma takes `crew/x`
      as `agent/uma`, and the owner amends `crew` back.
    Unless `again`, the other hold is taken at 30, and the space returned at 60, quin's registration run out at 50.
    Where `again`, quin takes his seat again at 60, until 110, after the binding, the other hold is taken at 70, and
    the space returned at 115. Returns the space, quin's seat, the registration that ran out, the binding and the facts
    by name."""
    region = how == "a region"
    w = agents("pia", "quin", "rae", "uma")
    w = S.rule(w, "owner", "role", "crew", scope="key", eligible="any", term=50, places=3,
               **({"match": "prefix"} if region else {}))
    w = S.rule(w, "owner", "role", "desk", eligible="any", by_presence=True, places=2)
    seat = ("crew", "x/y") if region else ("crew", "x")

    def other(w):
        if region:
            return S.take(w, "rae", "crew", "x")[0]
        w, _ = S.take(S.rule(w, "owner", "role", "crew", scope=None), "uma", "crew", "x", as_seat=UMA)
        return S.rule(w, "owner", "role", "crew", scope="key")

    w, registration = S.take(w, "quin", *seat)
    w, binding = S.take(w, "quin", "desk", "front", as_seat=seat)
    w, task = S.send(w, "pia", PIA, FRONT, "for the desk")
    w, selection = S.send(w, "pia", PIA, [FRONT, RAE], "either of you", line={"n": 1})
    if again:
        w, registration = S.take(S.tick(w, 60), "quin", *seat)
        w = S.tick(other(S.tick(w, 10)), 45)
    else:
        w = S.tick(other(S.tick(w, 30)), 30)
    return w, seat, registration, binding, dict(task=task, selection=selection)


ACTS_AS = {
    "an assign of the task": lambda w, seat, x: S.assign(w, "quin", x["task"], as_seat=seat),
    "a message about the task": lambda w, seat, x: S.send(w, "quin", seat, RAE, "re", about=x["task"]),
    "a message about the selection": lambda w, seat, x: S.send(w, "quin", seat, RAE, "re", about=x["selection"]),
    "an answer of the selection": lambda w, seat, x: S.answer(w, "quin", x["selection"], as_seat=seat),
    "a take of the task": lambda w, seat, x: S.take(w, "quin", x["task"], as_seat=seat, task=True),
    "an answer of the task": lambda w, seat, x: S.answer(w, "quin", x["task"], as_seat=seat),
    "a completion report of the task": lambda w, seat, x: S.report(w, "quin", x["task"], completion=True,
                                                                   as_seat=seat),
}
AGAIN = {"his first registration": False, "a registration taken again after the binding": True}


@pytest.mark.parametrize("again", list(AGAIN))
@pytest.mark.parametrize("act", list(ACTS_AS))
def test_a_principals_region_that_covers_a_seat_keeps_attending_it_once_the_seats_own_registration_ends(act, again):
    """A principal attends a seat by its hold of a region of the seat's role that covers it, and so keeps a binding
    that the seat holds, whose lease presence breaks, from lapsing, though the region is not exactly the seat.

    Scenario: as `a_binding_of_a_seat_another_holds`, `a region`. At 60, or at 115 where quin took his seat again,
    quin acts as his seat, his registration run out (§2: a principal attends a seat through a registration of it or
    of a region of its role that covers it; §3.1; §3.2: for a binding, presence is that some principal attends the
    seat that holds it; §8.1, step 4). What vary are the act, an `assign` of the task, a message to rae about the task
    or the selection, an answer of the selection, a take of the task, an answer of it or a completion report on it,
    and which registration ran out.

    Expected behavior:
    - each is refused `not_holder`;
    - each records the end of quin's registration, `expired`, and nothing else: rae attends the seat, and the binding
      stands.
    """
    w, seat, registration, _, made = a_binding_of_a_seat_another_holds("a region", AGAIN[again])
    due = 110 if AGAIN[again] else 50
    assert judged(w, lambda: ACTS_AS[act](w, seat, made)) == ("not_holder", [(("end", registration, "expired"), due)])


@pytest.mark.parametrize("again", list(AGAIN))
@pytest.mark.parametrize("act", list(ACTS_AS))
def test_a_seat_that_holds_a_seat_attends_nothing_so_a_binding_lapses_once_its_seats_registration_ends(act, again):
    """A seat attends nothing: a hold of exactly a seat, held by another seat, keeps no binding that the first seat
    holds from lapsing once no principal attends it, as no principal acts as a seat through a seat it holds.

    Scenario: as `a_binding_of_a_seat_another_holds`, `a seat`. At 60, or at 115 where quin took his seat again, quin
    acts as his seat, his registration run out (§2; §3.2: for a binding, presence is that some principal attends the
    seat that holds it, and its lease with no silence lapses when it is looked at; §8.1, step 4: until none is left).
    What vary are the act, as in the test before, and which registration ran out.

    Expected behavior:
    - each is refused `not_holder`;
    - each records the end of quin's registration, `expired`, then of the binding, `lapsed` at the act's time, and
      nothing else: uma's seat holds quin's seat, and nobody attends it.
    """
    w, seat, registration, binding, made = a_binding_of_a_seat_another_holds("a seat", AGAIN[again])
    due, now = (110, 115) if AGAIN[again] else (50, 60)
    assert judged(w, lambda: ACTS_AS[act](w, seat, made)) == ("not_holder", [(("end", registration, "expired"), due),
                                                                            (("end", binding, "lapsed"), now)])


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

    Scenario: under the settings of `NO_LINES`, `charting` is an advisory claim, with no upper end to its places. bo's
    seat sends ana's seat a task, so that ana's head holds an item before anything crosses; then bo's seat takes
    `charting/p1`, and cy's seat takes it too (§3.2, §3.3 rule 6, §4.6).

    Expected behavior:
    - `agent/bo`'s head holds one `crossing`, naming cy's hold;
    - `agent/cy`'s head holds one `crossing`, naming bo's hold;
    - `agent/ana`'s head holds the task bo sent it, and no `crossing`.
    """
    w = S.rule(S.space(**NO_LINES), "owner", "role", "agent", scope="key", eligible="any", places=1)
    for p in ("ana", "bo", "cy"):
        w, _ = S.take(w, p, "agent", p)
    w = S.rule(w, "owner", "role", "charting", places=None, eligible="any")
    w, sent = S.send(w, "bo", BO, ANA, "a")
    w, bos = S.take(w, "bo", "charting", "p1", as_seat=BO)
    w, cys = S.take(w, "cy", "charting", "p1", as_seat=CY)
    assert S.read(w, {"head": BO}) == [{"word": "crossing", "fact": cys}]
    assert S.read(w, {"head": CY}) == [{"word": "crossing", "fact": bos}]
    assert S.read(w, {"head": ANA}) == [{"word": "task", "fact": sent}]


def test_a_presence_leases_silence_reads_its_own_seat_and_no_other():
    """A lease that presence breaks runs its silence from its own seat's last attendance, whatever another seat's
    registration does later.

    Scenario: `agent` declared, and `oncall` with a lease of 100 broken by presence; p1 attends `agent/k1`, binds
    `oncall/week` as that seat, and releases its registration at 50; p3 attends `agent/k3` and releases that
    registration at 500; at 1000, p2 attends `agent/k2` and takes `oncall/week` as that seat (§3.2: the silence runs
    from the instant that seat was last attended).

    Expected behavior:
    - p1's binding has ended `lapsed`, at 150, not at 600.
    """
    w, b = presence_space()
    w, other = S.take(w, "p3", "agent", "k3")
    w = S.release(S.tick(w, 450), "p3", other, as_seat=("agent", "k3"))
    w, _ = S.take(S.tick(w, 500), "p2", "agent", "k2")
    w, _ = S.take(w, "p2", "oncall", "week", as_seat=("agent", "k2"))
    read = S.read(w, {"hold": b})
    assert (read["ended"], read["ended_at"]) == ("lapsed", 150)


# ---- a heartbeat on a binding is taken from any principal that attends the seat that holds it (§3.1, §3.2) ----
def test_a_heartbeat_on_a_binding_is_taken_from_any_principal_that_attends_the_seat_that_holds_it():
    """A heartbeat on a binding is taken from any principal that attends the seat that holds it, and from no other; a
    heartbeat on a registration, from its own principal alone.

    Scenario: `agent` declared with two places, and `lock` and `runner`, the second's seats its keys, each with a lease
    of 100 seconds that work or a heartbeat breaks. ana and bo each register `agent/k1`, and cy `agent/cy`; ana binds
    `lock/x` as `agent/k1`, and registers `runner/r1`. At 60 seconds bo, who attends `agent/k1` and did not take the
    binding, sends a heartbeat that names it, and one that names ana's registration of `runner/r1`; the courier
    passes at 120 seconds. Then ana releases her registration of `agent/k1`, which bo still attends. At 150 seconds cy,
    who attends no seat that holds the binding, and ana, who took it and no longer attends its seat, each send a
    heartbeat that names it, and the courier passes at 170 seconds (§3.1, §3.2).

    Expected behavior:
    - at 120 seconds the binding is live, 60 after bo's heartbeat;
    - at 120 seconds ana's registration of `runner/r1` has lapsed, due at 100, which bo's heartbeat did not renew;
    - at 170 seconds the binding has lapsed, due at 160, 100 after bo's heartbeat: neither cy's nor ana's renewed it.
    """
    w = S.space()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any", places=2)
    w = S.rule(w, "owner", "role", "lock", eligible="any", lease=100)
    w = S.rule(w, "owner", "role", "runner", scope="key", eligible="any", lease=100)
    regs = {}
    for p, point in (("ana", "k1"), ("bo", "k1"), ("cy", "cy")):
        w, regs[p] = S.take(w, p, "agent", point)
    w, b = S.take(w, "ana", "lock", "x", as_seat=K1)
    w, runner = S.take(w, "ana", "runner", "r1")
    w = S.courier(S.tick(S.heartbeat(S.heartbeat(S.tick(w, 60), "bo", b), "bo", runner), 60))
    ended = ("live", "ended", "ended_at")
    assert S.read(w, {"hold": b})["live"]
    assert {k: S.read(w, {"hold": runner})[k] for k in ended} == {"live": False, "ended": "lapsed", "ended_at": 100}
    w = S.release(w, "ana", regs["ana"], as_seat=K1)
    w = S.courier(S.tick(S.heartbeat(S.heartbeat(S.tick(w, 30), "cy", b), "ana", b), 20))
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


# ---- a late act and a refused act are no work (§3.2, §5) ----
def under_review():
    """ana and bo attend their agents' seats; `review` has a lease of 100 seconds that work breaks, and bo's seat
    binds `review/space` at 0. ana sends a task there with a deadline at 1,000 seconds, which bo takes as `agent/bo`,
    and at 50 seconds she offers an earlier deadline for it. Returns the space, the binding and the task."""
    w = S.space()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "review", eligible="any", lease=100)
    for p in ("ana", "bo"):
        w, _ = S.take(w, p, "agent", p)
    w, b = S.take(w, "bo", "review", "space", as_seat=BO)
    w, t = S.send(w, "ana", ANA, ("review", "space"), "review this", deadline=1000)
    w, _ = S.take(w, "bo", t, as_seat=BO)
    return S.amend(S.tick(w, 50), "ana", t, 900, as_seat=ANA), b, t


def acted(w, act, t):
    """bo's act on task `t` as `agent/bo`, through the surface: the space it leaves."""
    if act == "answer":
        return S.answer(w, "bo", t, as_seat=BO)
    if act == "completion report":
        return S.report(w, "bo", t, completion=True, as_seat=BO)
    if act == "refuse":
        return S.refuse(w, "bo", t, as_seat=BO)
    if act == "release":
        return S.release(w, "bo", t, as_seat=BO)
    if act == "report":
        return S.report(w, "bo", t, as_seat=BO)
    if act == "transfer":
        return S.transfer(w, "bo", t, "cy", as_seat=BO)
    return S.take(w, "bo", t, as_seat=BO, amend=True)[0]


ON_A_TASK = ["answer", "completion report", "refuse", "release", "take of the amendment", "report", "transfer"]


@pytest.mark.parametrize("at", [100, 150])
@pytest.mark.parametrize("act", ON_A_TASK)
def test_an_act_on_a_task_whose_binding_lapsed_on_its_way_is_refused_with_that_end_recorded_first(act, at):
    """An act on a task records what is due on the facts it names before it is judged, the binding it is made under
    among them: one whose lease ran out has ended, so the act is no custodian's, and the binding's end is recorded
    first, the act's author's own fact.

    Scenario: as `under_review`. At 100 seconds, the instant the lease runs out, or at 150, with no courier since, bo
    makes one act on the task as `agent/bo` (§2: each link must be live when the act is admitted; §8.1, step 4: what is
    due on the facts an act names is recorded first). What varies is the act: an answer, a completion report, a
    refuse, a release, a take of the amendment offered, a report that takes the task on, or a transfer to cy.

    Expected behavior:
    - the act is refused: `no_offer` for the take of the amendment, `cannot_hand` for the transfer, `not_custodian`
      for every other;
    - its refusal records the binding's end, `lapsed` at 100 seconds, and nothing else;
    - the act renewed nothing: when the courier passes at 160 seconds, from the space the refusal left, the binding
      has ended `lapsed` at 100 seconds and the courier records no end of it again.
    """
    w, b, t = under_review()
    w = S.tick(w, at - 50)
    with pytest.raises(Refused) as refused:
        acted(w, act, t)
    kept = refused.value.world.entries[len(w.entries):]
    assert refused.value.code == {"take of the amendment": "no_offer", "transfer": "cannot_hand"}.get(act, "not_custodian")
    assert [(brief(e), e.get("due")) for e in kept] == [(("end", b, "lapsed"), 100)]
    after = S.courier(S.tick(refused.value.world, 160 - at))
    read = S.read(after, {"hold": b})
    assert (read["live"], read["ended"], read["ended_at"]) == (False, "lapsed", 100)
    assert [e for e in after.entries if brief(e)[:2] == ("end", b)] == kept


def test_a_refused_act_on_a_task_renews_nothing():
    """A refused act on a task is no work: it renews no lease.

    Scenario: ana and bo attend their agents' seats, and `review` is declared with a lease of 100 seconds that work
    breaks; bo's seat binds `review/space` at 0. ana sends a task there, which bo takes as `agent/bo` at once, and at
    50 seconds she offers an earlier deadline for it. At 60 seconds bo refuses the task with the reason `bored`, of
    no class of §4.5, and the courier passes at 130 seconds, 70 after the refused act (§3.2, §4.5).

    Expected behavior:
    - the refuse is refused `reason_class`;
    - the binding has ended `lapsed` at 100 seconds.
    """
    w, b, t = under_review()
    w = S.tick(w, 10)
    with pytest.raises(Refused) as refused:
        S.refuse(w, "bo", t, reason="bored", as_seat=BO)
    assert refused.value.code == "reason_class"
    read = S.read(S.courier(S.tick(w, 70)), {"hold": b})
    assert (read["live"], read["ended"], read["ended_at"]) == (False, "lapsed", 100)


def registered(plan=False):
    """Under the settings of `NO_LINES`, `agent` declared with a lease of 30; p1 and p2 attend `agent/k1` and
    `agent/k2`, and where `plan`, p1 plans a send to `agent/k2`. Returns the space 100 seconds later, with no
    heartbeat, p1's registration, and the plan or none."""
    w = S.space(**NO_LINES)
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any", lease=30)
    w, registration = S.take(w, "p1", "agent", "k1")
    w, _ = S.take(w, "p2", "agent", "k2")
    planned = None
    if plan:
        w, planned = S.send(w, "p1", K1, [K2], "planned", plan=True)
    return S.tick(w, 100), registration, planned


def refused_late(act, registration):
    """The code `act` is refused with, and how p1's registration reads in the space the refusal leaves."""
    with pytest.raises(Refused) as r:
        act()
    read = S.read(r.value.world, {"hold": registration})
    return r.value.code, read["ended"], read["ended_at"]


@pytest.mark.parametrize("act", ["selection", "ask"])
def test_a_selection_and_an_ask_are_refused_once_the_registration_they_are_made_under_has_ended(act):
    """A selection and an ask each bring up to date the registration by which their author attends the seat they are
    made as, and are refused once it has ended.

    Scenario: under the settings of `NO_LINES`, `agent` declared with a lease of 30; p1 and p2 attend `agent/k1` and
    `agent/k2`; at 100, past the lease of p1's registration, with no heartbeat, p1 makes one act as `agent/k1` (§2:
    each link of the chain must be live when the act is admitted; §3.3, rule 3; §8.1, step 4). What varies is the act:
    a selection of `agent/k2`, or an ask of it.

    Expected behavior:
    - the act is refused `not_holder`;
    - the space it leaves holds p1's registration ended `lapsed`, at 30, the end its way recorded.
    """
    late, registration, _ = registered()
    acts = {"selection": lambda: S.send(late, "p1", K1, [K2], "each"),
            "ask": lambda: S.ask(late, "p1", K1, K2, "agree?", expected=[K2], line={"n": "all"}, deadline=1000)}
    assert refused_late(acts[act], registration) == ("not_holder", "lapsed", 30)


@pytest.mark.parametrize("act", ["plan", "apply"])
def test_a_plan_and_an_apply_are_refused_once_the_registration_they_are_made_under_has_ended(act):
    """A plan and an apply each bring up to date the registration by which their author attends the seat they are made
    as, and are refused once it has ended.

    Scenario: under the settings of `NO_LINES`, `agent` declared with a lease of 30; p1 and p2 attend `agent/k1` and
    `agent/k2`, and p1 plans a send to `agent/k2`; at 100, past the lease of p1's registration, with no heartbeat, p1
    makes one act as `agent/k1` (§2: each link of the chain must be live when the act is admitted; §3.3, rule 3; §8.1,
    step 4). What varies is the act: a plan of another send to `agent/k2`, or the apply of the plan made before.

    Expected behavior:
    - the act is refused `not_holder`;
    - the space it leaves holds p1's registration ended `lapsed`, at 30, the end its way recorded.
    """
    late, registration, plan = registered(plan=True)
    acts = {"plan": lambda: S.send(late, "p1", K1, [K2], "late", plan=True),
            "apply": lambda: S.apply(late, "p1", K1, plan["plan"])}
    assert refused_late(acts[act], registration) == ("not_holder", "lapsed", 30)


# ---- every act records what is due on the facts it names before it is judged (§8.1, step 4) ----
def acts_late(grant=False):
    """Under the settings of `NO_LINES`, `agent` declared with a lease of 30 and the power to witness; p1, p2 and p3
    attend `agent/k1`, `agent/k2` and `agent/k3`. As `agent/k1`, p1 declares `lock` and binds `lock/x`, sends a task
    to `agent/k2` and asks it, both with a deadline at 1,000 seconds, takes and pulls in turn `u` a task p2 sent it,
    and, where `grant`, grants p2 `send`. Returns the space 100 seconds later, with no heartbeat, p1's registration,
    and the facts made by name."""
    w = S.space(**NO_LINES)
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any", lease=30, carries=("witness",))
    w, registration = S.take(w, "p1", "agent", "k1")
    for p, k in (("p2", "k2"), ("p3", "k3")):
        w, _ = S.take(w, p, "agent", k)
    w = S.rule(w, "p1", "role", "lock", as_seat=K1, eligible="any")
    w, lock = S.take(w, "p1", "lock", "x", as_seat=K1)
    w, task = S.send(w, "p1", K1, K2, "do this", deadline=1000)
    w, ask = S.ask(w, "p1", K1, K2, "agree?", expected=[K2], line={"n": "all"}, deadline=1000)
    w, mine = S.send(w, "p2", K2, K1, "for you", deadline=1000)
    w, _ = S.take(w, "p1", mine, as_seat=K1)
    w = S.pull(w, "p1", K1, "u", fetch=[mine], as_seat=K1)
    w, made = (S.grant(w, "p1", "p2", {"send"}, as_seat=K1)) if grant else (w, None)
    return S.tick(w, 100), registration, dict(task=task, ask=ask, lock=lock, grant=made)


LATE_ACTS = {
    "amend": lambda w, x: S.amend(w, "p1", x["task"], 900, as_seat=K1),
    "cancel": lambda w, x: S.cancel(w, "p1", x["task"], as_seat=K1),
    "add to an ask": lambda w, x: S.ask(w, "p1", K1, add_to=x["ask"], members=[K3]),
    "witness over a task": lambda w, x: S.witness(w, "p1", K1, x["task"]),
    "cost": lambda w, x: S.witness(S.rule(w, "owner", "meter", "minutes", recorders=("p1",)), "p1", K1, x["task"],
                                   meter="minutes", amount=3),
    "attend": lambda w, x: S.attend(w, "p1", K1, "u"),
    "release of a hold": lambda w, x: S.release(w, "p1", x["lock"], as_seat=K1),
    "revoke of a grant": lambda w, x: S.revoke(w, "p1", x["grant"], as_seat=K1),
    "grant": lambda w, x: S.grant(w, "p1", "p3", {"send"}, as_seat=K1),
    "assign": lambda w, x: S.assign(w, "p1", "lock", "y", "p3", as_seat=K1),
    "rule": lambda w, x: S.rule(w, "p1", "role", "lock", as_seat=K1, places=2),
    "post": lambda w, x: S.post(w, "p1", K1, [K2], "late"),
}


@pytest.mark.parametrize("act", list(LATE_ACTS))
def test_every_act_is_refused_once_the_registration_it_is_made_under_has_ended_with_that_end_recorded_first(act):
    """Every act, whatever it is, records what is due on its author's own chain before it is judged, and is refused
    once the registration by which its author attends the seat it is made as has ended.

    Scenario: as `acts_late`. At 100 seconds, past the lease of p1's registration, with no heartbeat, p1 makes one act
    as `agent/k1` (§2: each link of the chain must be live when the act is admitted; §8.1, step 4: every act, whatever
    it is, in this one step). What varies is the act: an amend of its task, a cancel of it, an add to its ask, a record
    over the task, a cost on it on a meter `minutes` the owner then declares with p1 its recorder, the attend of turn
    `u`, a release of `lock/x`, a revoke of a grant p1 made p2 of `send` before, a grant to p3, an assign of `lock/y`,
    a `rule` that declares `lock` again, or a post to `agent/k2`.

    Expected behavior:
    - the act is refused `not_holder`;
    - the space it leaves holds p1's registration ended `lapsed`, at 30, the end its way recorded.
    """
    late, registration, made = acts_late(grant=act == "revoke of a grant")
    assert refused_late(lambda: LATE_ACTS[act](late, made), registration) == ("not_holder", "lapsed", 30)


def agents_and_a_lock():
    """Under the settings of `NO_LINES`, p1, p2 and p3 attend `agent/k1`, `agent/k2` and `agent/k3`, with no lease; as
    `agent/k1`, p1 declares `lock` with a lease of 30 and binds `lock/x`. Returns the space 100 seconds later, with no
    heartbeat, and the binding."""
    w = S.rule(S.space(**NO_LINES), "owner", "role", "agent", scope="key", eligible="any")
    for p, k in (("p1", "k1"), ("p2", "k2"), ("p3", "k3")):
        w, _ = S.take(w, p, "agent", k)
    w = S.rule(w, "p1", "role", "lock", as_seat=K1, eligible="any", lease=30)
    w, lock = S.take(w, "p1", "lock", "x", as_seat=K1)
    return S.tick(w, 100), lock


def a_task_due_at_120(**lines):
    """Under the settings of `NO_LINES` and any `lines`, p1, p2 and p3 attend `agent/k1`, `agent/k2` and `agent/k3`,
    with no lease, and p1 sends `agent/k2` a task with a deadline at 120 seconds. Returns the space and the task."""
    w = S.rule(S.space(**NO_LINES), "owner", "role", "agent", scope="key", eligible="any")
    for p, k in (("p1", "k1"), ("p2", "k2"), ("p3", "k3")):
        w, _ = S.take(w, p, "agent", k)
    for line, value in lines.items():
        w = S.rule(w, "owner", "limit", **{line: value})
    return S.send(w, "p1", K1, K2, "do this", deadline=120)


def a_lock_released():
    w, lock = agents_and_a_lock()
    return w, lambda: S.release(w, "p1", lock, as_seat=K1)


def a_lock_revoked_by_its_declarer():
    w, lock = agents_and_a_lock()
    return w, lambda: S.revoke(w, "p1", lock, ground="misuse", as_seat=K1)


def a_lock_revoked_by_the_owner():
    w, lock = agents_and_a_lock()
    return w, lambda: S.revoke(w, "owner", lock, ground="misuse")


def a_cost_past_the_deadline():
    w, task = a_task_due_at_120()
    w = S.tick(S.rule(w, "owner", "meter", "minutes", recorders=("p3",)), 150)
    return w, lambda: S.witness(w, "p3", K3, task, meter="minutes", amount=3)


def a_redrive_past_the_deadline():
    w, task = a_task_due_at_120(releases=1)
    w, _ = S.take(w, "p2", task, as_seat=K2)
    w = S.tick(S.release(w, "p2", task, as_seat=K2), 130)
    return w, lambda: S.assign(w, "owner", task)


def a_record_in_a_capacity_past_its_lease():
    w = S.rule(S.space(**NO_LINES), "owner", "role", "agent", scope="key", eligible="any")
    for p, k in (("p1", "k1"), ("p2", "k2"), ("p3", "k3")):
        w, _ = S.take(w, p, "agent", k)
    w = S.rule(w, "owner", "role", "auditor", carries=("witness",), lease=30)
    w, audit = S.take(w, "p3", "auditor", "a", as_seat=K3)
    w, task = S.send(w, "p1", K1, K2, "do this")
    w = S.tick(w, 100)
    return w, lambda: S.witness(w, "p3", K3, task, capacity=audit)


NAMED = {
    "a release of a hold": (a_lock_released, ("not_holder", [(("end", "b4", "lapsed"), 30)])),
    "a revoke of a hold by its declarer": (a_lock_revoked_by_its_declarer, ("closed", [(("end", "b4", "lapsed"), 30)])),
    "a revoke of a hold by the owner": (a_lock_revoked_by_the_owner, ("closed", [])),
    "a cost on a task": (a_cost_past_the_deadline,
                         ("admitted", [(("end", "t1", "expired"), 120), (("witness", "t1", "cost"), None)])),
    "a redrive of a task": (a_redrive_past_the_deadline, ("not_set_aside", [])),
    "a record in a capacity": (a_record_in_a_capacity_past_its_lease,
                               ("no_such_fact", [(("end", "b4", "lapsed"), 30)])),
}


def judged(w, act):
    """How `act` is judged on `w`: `admitted` with the entries it adds, or its code with the entries its refusal
    keeps."""
    try:
        out = act()
    except Refused as r:
        kept = r.world.entries[len(w.entries):] if r.world is not None else []
        return r.code, [(brief(e)[:3], e.get("due")) for e in kept]
    after = out[0] if isinstance(out, tuple) else out
    return "admitted", [(brief(e)[:3], e.get("due")) for e in after.entries[len(w.entries):]]


@pytest.mark.parametrize("act", list(NAMED))
def test_an_act_records_what_is_due_on_the_fact_it_names_before_it_is_judged(act):
    """An act records what is due on the fact it names, beside its author's chain, before it is judged: a hold past its
    lease has ended, and a task past its deadline has ended `expired`, so the act is judged on what is, whoever passes
    first (§8.1, step 4: "for every fact the act names"; "What a refused act commits").

    Scenario: no author's chain has run out. What varies is the act and its fact:
    - a release of `lock/x` by p1 as `agent/k1`, which holds it, at 100 seconds, past the lease of 30 of `lock`, which
      p1 declared as `agent/k1` (`agents_and_a_lock`);
    - a revoke of that hold by its declarer, p1 as `agent/k1`, or by the owner, with the ground `misuse`;
    - a cost of 3 on a meter `minutes` whose recorder is p3, by p3 as `agent/k3`, at 150 seconds on a task due at 120
      (`a_task_due_at_120`);
    - a redrive by the owner, at 130 seconds, of a task due at 120 that p2 took and released under a line of releases
      of 1, which set it aside;
    - a record by p3 as `agent/k3`, whose role carries no power to witness, over a task with no deadline, in the
      capacity of p3's seat's binding of `auditor/a`, whose role carries it with a lease of 30, at 100 seconds.

    Expected behavior:
    - the release is refused `not_holder` and keeps the hold's end, `lapsed` due at 30, its author's own fact;
    - the revoke is refused `closed`: by its declarer, whose seat holds the hold, keeping the hold's end; by the owner,
      whose fact it is not, keeping nothing;
    - the cost is admitted after the task's end, `expired` due at 120;
    - the redrive is refused `not_set_aside`, the task's end no fact of its author's own, and keeps nothing;
    - the record is refused as one naming no task (`no_such_fact`): its capacity gone, p3 as `agent/k3` may not act on
      the task, so it does not see it (§8.3); it keeps the binding's end, `lapsed` due at 30, its author's own fact.
    """
    made, expected = NAMED[act]
    w, act_on = made()
    assert judged(w, act_on) == expected


@pytest.mark.parametrize("desk", ["a term of 100", "a lease presence breaks"])
def test_a_send_in_the_capacity_of_a_binding_records_its_chains_ends_in_the_order_of_their_takes(desk):
    """A send in the capacity of a binding records the ends of its chain in the order of the takes that began them,
    and until none is left: a binding taken before its seat's registration ends first where it ran out first, and
    after it where the registration's end lapses it.

    Scenario: pia, quin, rae and uma each attend their own agent's seat; `bot`, a role whose seats are its keys, holds
    for a term of 50, with two places, and `desk`, with two places, for a term of 100, or with a lease presence breaks,
    with no silence. quin takes `bot/q`, and as it `desk/front`; at 60, his registration run out, quin takes `bot/q`
    again, until 110. At 115, as `bot/q`, quin sends rae a message in the capacity of that binding (§2: a chain of
    holds, each link live; §3.2; §8.1, step 4: the ends of holds in the order of the takes, until none is left). What
    varies is `desk`.

    Expected behavior:
    - each is refused `not_holder`;
    - under a term, it records the binding's end, `expired` due at 100, then the registration's, `expired` due at 110;
    - under a lease presence breaks, the registration's end, `expired` due at 110, then the binding's, `lapsed` due at
      115.
    """
    w = agents("pia", "quin", "rae", "uma")
    lease = dict(term=100) if desk == "a term of 100" else dict(by_presence=True)
    w = S.rule(w, "owner", "role", "desk", eligible="any", places=2, **lease)
    w = S.rule(w, "owner", "role", "bot", scope="key", eligible="any", term=50, places=2)
    w, _ = S.take(w, "quin", "bot", "q")
    w, binding = S.take(w, "quin", "desk", "front", as_seat=BOT)
    w, registration = S.take(S.tick(w, 60), "quin", "bot", "q")
    w = S.tick(w, 55)
    ends = ([(("end", binding, "expired"), 100), (("end", registration, "expired"), 110)] if "term" in desk
            else [(("end", registration, "expired"), 110), (("end", binding, "lapsed"), 115)])
    assert judged(w, lambda: S.send(w, "quin", BOT, RAE, "in the desk's name", capacity=binding)) == ("not_holder",
                                                                                                      ends)


@pytest.mark.parametrize("whose", ["quin's", "rae's"])
@pytest.mark.parametrize("desk", ["a term of 100", "a lease presence breaks"])
def test_a_take_records_its_chains_ends_and_its_places_together_in_the_order_of_their_takes(desk, whose):
    """A take records the ends of its chain and of the holds of the place it would take in one step, in the order of
    the takes that began them, and until none is left: a binding of the place taken before the taker's registration
    ends first where it ran out first, and after it where the registration's end lapses it; refused, the take keeps the
    ends of its own holds alone.

    Scenario: pia, quin, rae and uma each attend their own agent's seat; `bot`, a role whose seats are its keys, holds
    for a term of 50, with two places, and `desk`, with two places, for a term of 100, or with a lease presence breaks,
    with no silence. quin takes `bot/q`; the first hold of `desk/front` is taken then, quin's as `bot/q` or rae's as
    `agent/rae`. At 60, his registration run out, quin takes `bot/q` again, until 110. At 115, as `bot/q`, quin takes
    `desk/front` (§3.2; §8.1, step 4: the author's own chain and every hold that covers a place the act would take, the
    ends in the order of the takes that began them, until none is left; "Whose before what": a refused take keeps the
    holds of the place held as exactly what it is made as). What vary are `desk` and whose the first hold is.

    Expected behavior:
    - each is refused `not_holder`, his registration ended on the way;
    - where quin's binding holds the place, under a term the take records the binding's end, `expired` due at 100,
      then the registration's, `expired` due at 110; under a lease presence breaks, the registration's end, then the
      binding's, `lapsed` due at 115;
    - where rae's binding holds it, the take records the registration's end alone: rae's binding is what it acts on.
    """
    w = agents("pia", "quin", "rae", "uma")
    lease = dict(term=100) if desk == "a term of 100" else dict(by_presence=True)
    w = S.rule(w, "owner", "role", "desk", eligible="any", places=2, **lease)
    w = S.rule(w, "owner", "role", "bot", scope="key", eligible="any", term=50, places=2)
    w, _ = S.take(w, "quin", "bot", "q")
    w, binding = (S.take(w, "quin", "desk", "front", as_seat=BOT) if whose == "quin's"
                  else S.take(w, "rae", "desk", "front", as_seat=RAE))
    w, registration = S.take(S.tick(w, 60), "quin", "bot", "q")
    w = S.tick(w, 55)
    if whose == "rae's":
        ends = [(("end", registration, "expired"), 110)]
    elif desk == "a term of 100":
        ends = [(("end", binding, "expired"), 100), (("end", registration, "expired"), 110)]
    else:
        ends = [(("end", registration, "expired"), 110), (("end", binding, "lapsed"), 115)]
    assert judged(w, lambda: S.take(w, "quin", "desk", "front", as_seat=BOT)) == ("not_holder", ends)


def a_turn_that_showed_a_task_due_at_120():
    """As `a_task_due_at_120`: p2 takes the task as `agent/k2`, pulls it in turn `u` and shows it. Returns the space and
    the task."""
    w, task = a_task_due_at_120()
    w, _ = S.take(w, "p2", task, as_seat=K2)
    w = S.pull(w, "p2", K2, "u", fetch=[task], as_seat=K2)
    return S.cursor(w, "p2", tid=task), task


@pytest.mark.parametrize("courier", [False, True])
def test_an_attend_ends_a_task_its_turn_showed_past_its_deadline_first_whether_or_not_the_courier_passed(courier):
    """An attend names the tasks it completes, so what is due on them is recorded first: a task past its deadline has
    ended `expired` before the attend, which does not complete it, and the answer does not depend on whether the
    courier passed first (§7: `attend`; §8.1, step 4; §8.2).

    Scenario: as `a_turn_that_showed_a_task_due_at_120`. Where `courier`, the courier passes at 130 seconds. At 150
    seconds, p2 attends turn `u` as `agent/k2`.

    Expected behavior:
    - the attend is admitted, and its step records the task's end, `expired` due at 120, before the attend's entry,
      where the courier did not record it first;
    - either way the task has ended `expired`, and no `end` completes it.
    """
    w, task = a_turn_that_showed_a_task_due_at_120()
    if courier:
        w = S.courier(S.tick(w, 130 - w.now))
    w = S.tick(w, 150 - w.now)
    after = S.attend(w, "p2", K2, "u")
    added = [(brief(e)[:3], e.get("due")) for e in after.entries[len(w.entries):]]
    assert added == ([] if courier else [(("end", task, "expired"), 120)]) + [(("attend", "u"), None)]
    read = S.read(after, {"task": task})
    assert (read["position"], read["ending"]) == ("closed", "expired")
    assert not [e for e in after.entries if brief(e)[:3] == ("end", task, "completed")]


def test_an_attend_names_no_task_its_seat_took_on():
    """An attend names only the tasks it completes: a task its turn showed that its seat took on is no task it completes,
    so nothing due on it is recorded, and the attend reads it as it stands.

    Scenario: as `a_task_due_at_120`: p2 takes the task as `agent/k2`, pulls it in turn `u` and shows it, and at 10
    seconds sends p1 a message about it, which takes it on. At 150 seconds, with no courier since, p2 attends `u`
    (§4.4; §7: `attend`; §8.1, step 4: "What falls due elsewhere is the courier's").

    Expected behavior:
    - the attend is admitted, and records its own entry alone;
    - the task is still open, its end at its deadline left to the courier.
    """
    w, task = a_turn_that_showed_a_task_due_at_120()
    w, _ = S.send(S.tick(w, 10), "p2", K2, K1, "on it", about=task)
    w = S.tick(w, 150 - w.now)
    after = S.attend(w, "p2", K2, "u")
    assert [brief(e)[:3] for e in after.entries[len(w.entries):]] == [("attend", "u")]
    assert after.tasks[task]["open"]


@pytest.mark.parametrize("copy_first", [True, False])
def test_an_attend_records_what_is_due_on_its_tasks_in_the_couriers_order(copy_first):
    """An attend records what is due on the tasks it names in §8.2's order, whatever their ids: the deadline of a task,
    then the deadline of a set, whose close ends its copies.

    Scenario: under the settings of `NO_LINES`, p1, p2 and p3 attend `agent/k1`, `agent/k2` and `agent/k3`; p1 sends,
    as `agent/k1`, a selection of `agent/k2` and `agent/k3` under the line `all`, due at 120 seconds, and a task to
    `agent/k2` due at 120, the selection first or the task first. p2 takes the task and the copy at `agent/k2`, pulls both in turn `u` and shows both. At 150
    seconds, with no courier since, p2 attends `u` (§4.7; §8.1, step 4; §8.2, items 4 and 5).

    Expected behavior:
    - the attend is admitted, and first records the task's end, `expired` due at 120, then the set's close, `expired`
      due at 120, then each copy's end, `canceled` by the close, then its own entry.
    """
    w = S.rule(S.space(**NO_LINES), "owner", "role", "agent", scope="key", eligible="any")
    for p, k in (("p1", "k1"), ("p2", "k2"), ("p3", "k3")):
        w, _ = S.take(w, p, "agent", k)
    sends = [lambda w: S.send(w, "p1", K1, [K2, K3], "both", line={"n": "all"}, deadline=120),
             lambda w: S.send(w, "p1", K1, K2, "do this", deadline=120)]
    w, first = sends[0 if copy_first else 1](w)
    w, second = sends[1 if copy_first else 0](w)
    made, task = (first, second) if copy_first else (second, first)
    copies = w.sets[made]["copies"]
    copy = next(c for c in copies if w.tasks[c]["to"] == K2)
    for t in (task, copy):
        w, _ = S.take(w, "p2", t, as_seat=K2)
    w = S.pull(w, "p2", K2, "u", fetch=[task, copy], as_seat=K2)
    w = S.cursor(S.cursor(w, "p2", tid=task), "p2", tid=copy)
    w = S.tick(w, 150)
    after = S.attend(w, "p2", K2, "u")
    assert [(brief(e)[:3], e.get("due")) for e in after.entries[len(w.entries):]] == [
        (("end", task, "expired"), 120), (("close", made, "expired"), 120),
        *[(("end", c, "canceled"), 150) for c in copies], (("attend", "u"), None)]


def test_an_attend_closes_every_set_it_names_before_any_detached_copy_ends():
    """An attend records what is due on the copies it names in §8.2's order: every set whose deadline has come closes
    first, and then each copy its close detached ends at the set's deadline.

    Scenario: under the settings of `NO_LINES`, p1, p2 and p3 attend `agent/k1`, `agent/k2` and `agent/k3`; p1 sends,
    as `agent/k1`, two selections of `agent/k2` and `agent/k3`, each under a line of 1 with the rest `detach`, due at
    120 seconds. p2 takes each selection's copy at `agent/k2`, pulls both in turn `u` and shows both. At 150 seconds,
    with no courier since, p2 attends `u` (§4.7; §8.1, step 4; §8.2, items 5 and 6).

    Expected behavior:
    - the attend is admitted, and first records each set's close, `expired` due at 120, in the order they were sent,
      then each copy's end, `expired` due at 120, then its own entry.
    """
    w = S.rule(S.space(**NO_LINES), "owner", "role", "agent", scope="key", eligible="any")
    for p, k in (("p1", "k1"), ("p2", "k2"), ("p3", "k3")):
        w, _ = S.take(w, p, "agent", k)
    made = []
    for content in ("first", "second"):
        w, sent = S.send(w, "p1", K1, [K2, K3], content, line={"n": 1}, rest="detach", deadline=120)
        made.append(sent)
    mine = [next(c for c in w.sets[s]["copies"] if w.tasks[c]["to"] == K2) for s in made]
    for copy in mine:
        w, _ = S.take(w, "p2", copy, as_seat=K2)
    w = S.pull(w, "p2", K2, "u", fetch=mine, as_seat=K2)
    for copy in mine:
        w = S.cursor(w, "p2", tid=copy)
    w = S.tick(w, 150)
    after = S.attend(w, "p2", K2, "u")
    assert [(brief(e)[:3], e.get("due")) for e in after.entries[len(w.entries):]] == [
        *[(("close", s, "expired"), 120) for s in made],
        *[(("end", c, "expired"), 120) for s in made for c in w.sets[s]["copies"]], (("attend", "u"), None)]


def test_an_attend_ends_a_copy_that_an_earlier_completions_close_ended_no_more():
    """An attend completes the tasks its turn showed one by one, and one that an earlier completion's close of its set
    ended is ended already: under a line of 1, the first copy completed closes the set, whose close cancels the other.

    Scenario: under the settings of `NO_LINES`, `agent` matched by prefix; the asker attends `agent/asker`, and the
    engine registers `agent/job`, which covers `agent/job/1` and `agent/job/2`. The asker sends the selection of both
    under a line of 1, with no deadline, and the engine takes each copy as that copy's seat, pulls each in turn `u` and
    shows each. At 150 seconds it attends `u` as `agent/job` (§4.6: a turn is open at every seat its registration
    covers; §4.7; §7: `attend`).

    Expected behavior:
    - the attend is admitted, then the first copy ends `completed` by attention, the set closes `completed`, and the
      second copy ends `canceled`.
    """
    w = S.rule(S.space(**NO_LINES), "owner", "role", "agent", scope="key", eligible="any", match="prefix")
    w, _ = S.take(w, "asker", "agent", "asker")
    w, _ = S.take(w, "engine", "agent", "job")
    seats = [("agent", "job/1"), ("agent", "job/2")]
    w, made = S.send(w, "asker", ("agent", "asker"), seats, "either", line={"n": 1})
    one, two = w.sets[made]["copies"]
    for copy, seat in ((one, seats[0]), (two, seats[1])):
        w, _ = S.take(w, "engine", copy, as_seat=seat)
        w = S.pull(w, "engine", seat, "u", fetch=[copy], as_seat=seat)
    w = S.cursor(S.cursor(w, "engine", tid=one), "engine", tid=two)
    w = S.tick(w, 150)
    after = S.attend(w, "engine", ("agent", "job"), "u")
    assert [brief(e)[:3] for e in after.entries[len(w.entries):]] == [
        ("attend", "u"), ("end", one, "completed"), ("close", made, "completed"), ("end", two, "canceled")]


def test_an_attend_completes_the_tasks_it_names_in_the_order_of_their_ids_past_nine_tasks():
    """An attend completes the tasks its turn showed in the order of their ids, read as text, whatever the order they
    were made in: past nine tasks, the tenth comes before the second.

    Scenario: under the settings of `NO_LINES`, p1, p2 and p3 attend `agent/k1`, `agent/k2` and `agent/k3`; p1 sends
    `agent/k2` ten tasks, with no deadline. p2 takes the second and the tenth at `agent/k2`, pulls both in turn `u`
    and shows both, and attends `u` (§4.6; §7: `attend`).

    Expected behavior:
    - the attend is admitted, then the tenth task ends `completed` by attention, then the second.
    """
    w = S.rule(S.space(**NO_LINES), "owner", "role", "agent", scope="key", eligible="any")
    for p, k in (("p1", "k1"), ("p2", "k2"), ("p3", "k3")):
        w, _ = S.take(w, p, "agent", k)
    made = []
    for n in range(10):
        w, task = S.send(w, "p1", K1, K2, "task %d" % (n + 1))
        made.append(task)
    second, tenth = made[1], made[9]
    for task in (second, tenth):
        w, _ = S.take(w, "p2", task, as_seat=K2)
    w = S.pull(w, "p2", K2, "u", fetch=[second, tenth], as_seat=K2)
    w = S.cursor(S.cursor(w, "p2", tid=second), "p2", tid=tenth)
    after = S.attend(w, "p2", K2, "u")
    assert [brief(e)[:3] for e in after.entries[len(w.entries):]] == [
        ("attend", "u"), ("end", tenth, "completed"), ("end", second, "completed")]


def past_their_deadlines(copies=False):
    """Under the settings of `NO_LINES`, `agent` declared with the power to witness; p1, p2 and p3 attend `agent/k1`,
    `agent/k2` and `agent/k3`. As `agent/k1`, p1 sends a task to `agent/k2` and asks it, and, where `copies`, with
    `desk` declared with two places, sends `desk/d` two copies of one message with no line, each with a deadline at
    120 seconds. Returns the space at 150 seconds, with no courier since,
    and the task, the ask and the message by name."""
    w = S.space(**NO_LINES)
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any", carries=("witness",))
    for p, k in (("p1", "k1"), ("p2", "k2"), ("p3", "k3")):
        w, _ = S.take(w, p, "agent", k)
    w, task = S.send(w, "p1", K1, K2, "do this", deadline=120)
    w, ask = S.ask(w, "p1", K1, K2, "agree?", expected=[K2], line={"n": "all"}, deadline=120)
    message = None
    if copies:
        w = S.rule(w, "owner", "role", "desk", eligible="any", places=2)
        w, sent = S.send(w, "p1", K1, ("desk", "d"), "twice", copies=2, deadline=120)
        message = w.tasks[sent[0]]["message"]
    return S.tick(w, 150), dict(task=task, ask=ask, message=message)


PAST = {
    "a later deadline": lambda w, x: S.amend(w, "p1", x["task"], 500, as_seat=K1),
    "an earlier deadline": lambda w, x: S.amend(w, "p1", x["task"], 130, as_seat=K1),
    "a cancel of the task": lambda w, x: S.cancel(w, "p1", x["task"], as_seat=K1),
    "an add to the ask": lambda w, x: S.ask(w, "p1", K1, add_to=x["ask"], members=[K3]),
    "a cancel of the ask": lambda w, x: S.cancel(w, "p1", x["ask"], as_seat=K1),
    "a cancel of the message of the copies": lambda w, x: S.cancel(w, "p1", x["message"], as_seat=K1),
}


@pytest.mark.parametrize("act", list(PAST))
def test_an_act_on_what_it_sent_past_its_deadline_is_refused_closed_and_records_nothing_of_it(act):
    """An act by the party a task or an ask is owed to records what is due on what it names first: past its deadline
    it has ended, so the act is refused `closed`; and since that end is no fact of its author's own, the refusal
    records nothing.

    Scenario: as `past_their_deadlines`. At 150 seconds, with no courier since, p1 makes one act as `agent/k1` (§8.1,
    step 4: every act, whatever it is; "What a refused act commits": not a task's end past its deadline, not a set's
    close). What varies is the act: an amend of the task to a later deadline, or to an earlier one, a cancel of it, an
    add of `agent/k3` to the ask, a cancel of the ask, or a cancel naming the message of the two copies.

    Expected behavior:
    - the act is refused `closed`;
    - its refusal records nothing.
    """
    w, made = past_their_deadlines(copies=act == "a cancel of the message of the copies")
    with pytest.raises(Refused) as refused:
        PAST[act](w, made)
    assert refused.value.code == "closed"
    assert refused.value.world is None


def test_a_record_over_a_task_past_its_deadline_records_the_tasks_end_first():
    """A record over a task records what is due on the task first: past its deadline it has ended, and that end is
    recorded before the record.

    Scenario: as `past_their_deadlines`. At 150 seconds, with no courier since, p3 witnesses the task as `agent/k3`,
    whose role carries the power to witness (§6.3; §8.1, step 4).

    Expected behavior:
    - the act is admitted, and its step records the task's end `expired`, due at 120 seconds, then p3's record.
    """
    w, made = past_their_deadlines()
    task = made["task"]
    after = S.witness(w, "p3", K3, task)
    assert [(brief(e)[:3], e.get("due")) for e in after.entries[len(w.entries):]] == [
        (("end", task, "expired"), 120), (("witness", task, brief(after.entries[-1])[2]), None)]


PAST_DEADLINE = ["refuse", "release", "report", "take of the amendment", "transfer"]


@pytest.mark.parametrize("act", PAST_DEADLINE)
def test_an_act_on_a_task_past_its_deadline_by_its_custodian_is_refused_and_records_nothing(act):
    """An act on a task records what is due on the task first, its binding live: past its deadline the task has ended,
    so the act is no custodian's; and since that end is no fact of its author's own, the refusal records nothing.

    Scenario: under the settings of `NO_LINES`, ana, bo and cy attend their agents' seats, and `review` is declared
    with no lease; bo's seat binds `review/space`. ana sends a task there with a deadline at 100 seconds, which bo
    takes as `agent/bo`, and at 50 seconds she offers an earlier deadline, 90. At 150 seconds, with no courier since,
    bo makes one act on the task as `agent/bo` (§8.1, step 4; "What a refused act commits"). What varies is the act: a
    refuse, a release, a report that takes the task on, a take of the amendment offered, or a transfer to cy.

    Expected behavior:
    - the act is refused: `no_offer` for the take of the amendment, `cannot_hand` for the transfer, `not_custodian`
      for every other;
    - its refusal records nothing, and bo's binding is live.
    """
    w = S.space(**NO_LINES)
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "review", eligible="any")
    for p in ("ana", "bo", "cy"):
        w, _ = S.take(w, p, "agent", p)
    w, b = S.take(w, "bo", "review", "space", as_seat=BO)
    w, t = S.send(w, "ana", ANA, ("review", "space"), "review this", deadline=100)
    w, _ = S.take(w, "bo", t, as_seat=BO)
    w = S.tick(S.amend(S.tick(w, 50), "ana", t, 90, as_seat=ANA), 100)
    with pytest.raises(Refused) as refused:
        acted(w, act, t)
    assert refused.value.code == {"take of the amendment": "no_offer", "transfer": "cannot_hand"}.get(act, "not_custodian")
    assert refused.value.world is None
    assert S.read(w, {"hold": b})["live"]


def test_what_an_acts_step_kept_for_a_refusal_is_gone_once_the_act_is_returned():
    """What an act's step kept, were the act refused, is that act's alone: once the act is returned admitted, a later
    act refused before anything is brought up to date carries none of it.

    Scenario: as `registered`. At 100 seconds, past the lease of p1's registration, a step made as `agent/k1` records
    its end and keeps that state for a refusal, and its act returns admitted with no entry of its own (§1.1). p2 then
    makes an amend as `agent/k1`, a seat it does not attend (§8.1, step 3, before anything is brought up to date).

    Expected behavior:
    - the amend is refused `not_holder`, and its refusal records nothing.
    """
    late, _, _ = registered()
    step = S._as(late, "p1", K1)
    H.apply_due(step, {("principal", "p1")})
    assert step.__dict__.get("after_due") is not None    # the step kept a state for a refusal
    returned = S._done(step)
    with pytest.raises(Refused) as refused:
        S.amend(returned, "p2", "t1", 500, as_seat=K1)
    assert (refused.value.code, refused.value.world) == ("not_holder", None)


# ---- a role declared again with keys is held in its principal's own name, its places as they were (§3.1, §3.2) ----
def locks_declared_again_with_keys(delay):
    w = S.space()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "lock", eligible="any", places=2, term=100, delay=delay)
    for p in ("cy", "di"):
        w, _ = S.take(w, p, "agent", p)
    w, _ = S.take(w, "cy", "lock", "x", as_seat=("agent", "cy"))
    w, _ = S.take(S.tick(w, 60), "di", "lock", "x", as_seat=("agent", "di"))
    w = S.rule(w, "owner", "role", "lock", scope="key")
    return S.tick(w, 60)


def test_a_role_declared_again_with_keys_is_taken_in_its_principals_own_name():
    """A role declared again with `scope="key"` has its seats as keys from then on: a principal takes one in its own
    name, and every field the declaration leaves out stays as it was.

    Scenario: `lock` declared with no keys, two places, a term of 100 and no delay; cy and di attend `agent/cy` and
    `agent/di`, and bind `lock/x` as them at 0 and at 60. The owner then declares `lock` again with `scope="key"` and
    nothing else, and at 120, when cy's binding has expired, cy takes `lock/x` in its own name (§3.1, §3.2, §3.3).

    Expected behavior:
    - the take is admitted: `lock`'s seats are keys now, and its two places stand, one free.
    """
    w, hold = S.take(locks_declared_again_with_keys(0), "cy", "lock", "x")
    assert S.read(w, {"hold": hold})["live"]


def test_a_role_declared_again_with_keys_keeps_the_delay_that_holds_a_place():
    """A role declared again with `scope="key"` keeps the delay it was declared with, so a place that ended stays
    unavailable through it.

    Scenario: as the test above, with a delay of 50: at 120 cy's binding has expired at 100, and its place is kept
    until 150, and di's binding holds the other place (§3.1, §3.2, §3.3).

    Expected behavior:
    - cy's take in its own name is refused `full`, and not `not_eligible`: its seats are keys, and both places are held.
    """
    with pytest.raises(Refused) as r:
        S.take(locks_declared_again_with_keys(50), "cy", "lock", "x")
    assert r.value.code == "full"
