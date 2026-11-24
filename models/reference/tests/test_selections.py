# SPDX-License-Identifier: Apache-2.0
"""A send to a selection (§4.7): an explicit list of seats, each once, frozen by digest, applied as exactly
that list, under a cap (§6.7)."""
import pytest

from kernel import holds as H, surface as S, tasks as T
from kernel.entry import brief, stated
from kernel.props import check
from kernel.world import Refused, World
from record.walk import NO_LINES

ASKER = ("agent", "eli")


def fleet(n=5, **sw):
    w = World(**sw)
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w, _ = H.take(w, "eli", "agent", "eli")
    for i in range(1, n + 1):
        w, _ = H.take(w, "p%d" % i, "agent", "k%d" % i)
    return w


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


# ---- a selection is applied as exactly its list, and its digest is recorded (§4.7) ----
def test_a_selection_is_applied_as_exactly_the_list_and_its_digest_is_recorded():
    w = fleet()
    seats = [("agent", "k1"), ("agent", "k3"), ("agent", "k4")]
    w, tids = T.send_each(w, "eli", ASKER, seats, "the notice")
    assert [w.tasks[t]["to"] for t in tids] == seats
    e = [e for e in w.entries if e["act"] == "send"][-1]
    assert stated(e)["selection"] == T.selection_digest(seats) and check(w) == []


# ---- a selection is a set of seats, each named once (§2, §4.7) ----
def test_a_seat_named_twice_is_refused_because_a_selection_is_a_set():
    w = fleet()
    r = refused(T.send_each, w, "eli", ASKER, [("agent", "k1"), ("agent", "k1")], "the notice")
    assert r.code == "selection_repeats"


def test_a_seat_named_twice_in_a_selection_is_refused():
    w = fleet_of_three()
    with pytest.raises(Refused):
        T.send_each(w, "eli", ASKER, [("agent", "k1"), ("agent", "k1")], "twice")


# ---- past its cap a selection is refused whole (§6.7) ----
def test_a_selection_past_its_cap_is_refused_whole():
    w = fleet()
    w = S.rule(w, "owner", "limit", **{'selections': 3})                                     # an owner's line, under the published ceiling
    seats = [("agent", "k%d" % i) for i in range(1, 5)]
    r = refused(T.send_each, w, "eli", ASKER, seats, "the notice")
    assert r.code == "selection_cap" and r.details["cap"] == 3 and r.details["size"] == 4
    assert not w.tasks                                                 # nothing was sent


# ---- a selection of no seats, copies on a selection, and a selection in a capacity or about a fact (§2, §4.7) ----
def a_fleet_through_the_surface():
    """Under no line of §6.7: `agent` declared; eli and p1 to p3 attend their own seats."""
    w = S.space(**NO_LINES)
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    for p, k in (("eli", "eli"), ("p1", "k1"), ("p2", "k2"), ("p3", "k3")):
        w, _ = S.take(w, p, "agent", k)
    return w


def test_a_send_to_a_selection_of_no_seats_is_refused():
    """A send to a selection that names no seat is refused, and opens nothing.

    Scenario: under no line of §6.7, eli and p1 to p3 attend their own seats; eli sends to a selection of no seats (§4.7:
    a send opens one task at each address it names; §8.1: an act that would change nothing is refused).

    Expected behavior:
    - the send is refused `empty_selection`;
    - the refusal leaves no entry.
    """
    w = a_fleet_through_the_surface()
    r = refused(S.send, w, "eli", ASKER, [], "to nobody")
    assert r.code == "empty_selection"
    assert (r.world or w).entries == w.entries


def test_a_selection_that_states_copies_is_refused():
    """A send to a selection that states copies, above one or none, is refused, since copies are for a send to a single
    seat.

    Scenario: under no line of §6.7, eli and p1 to p3 attend their own seats; eli sends to `agent/k1` and `agent/k2`
    stating two copies, and again stating none (§4.7: copies above one are for a send to a single seat).

    Expected behavior:
    - each send is refused `copies_on_a_selection`;
    - neither refusal leaves an entry.
    """
    w = a_fleet_through_the_surface()
    left = []
    for copies in (2, 0):
        r = refused(S.send, w, "eli", ASKER, [("agent", "k1"), ("agent", "k2")], "copies", copies=copies)
        left.append((r.code, (r.world or w).entries == w.entries))
    assert left == [("copies_on_a_selection", True), ("copies_on_a_selection", True)]


def test_a_send_to_a_selection_in_a_capacity_is_admitted_in_that_capacity():
    """A send to a selection that names a capacity is admitted as a send to one seat is: its entry is made in that
    capacity, it is work under that hold, what has fallen due on the hold is applied first, and an ended hold is no
    capacity.

    Scenario: under no line of §6.7, `lock` declared with one place and a lease of 100 that work renews; eli attends
    `agent/eli` and holds `lock/x` as that seat; at 60 eli sends as `agent/eli`, in the capacity of that hold, to
    `agent/k1` and `agent/k2`; the courier passes at 120; at 300, with no pass of the courier since, eli sends in the
    hold again (§2: an act may name a capacity, another seat that the seat it acts as holds, which must be live; §3.2:
    work renews a lease; §4.7; §8.1, step 4: an act applies first what is due on the facts it names).

    Expected behavior:
    - the send is admitted, and its one entry names its message and a task at each address, its author eli as
      `agent/eli` in the capacity of the hold;
    - each task waits at its address;
    - at 120 the hold is still live, its lease renewed by the send;
    - the send at 300 is refused `capacity_ended`, and the hold's lapse at 160 is recorded on its way.
    """
    k1, k2 = ("agent", "k1"), ("agent", "k2")
    w = a_fleet_through_the_surface()
    w = S.rule(w, "owner", "role", "lock", eligible="any", lease=100, keepalive=False)
    w, hold = S.take(w, "eli", "lock", "x", as_seat=ASKER)
    w = S.tick(w, 60)
    before = len(w.entries)
    w, tasks = S.send(w, "eli", ASKER, [k1, k2], "from the lock", capacity=hold)
    assert [(brief(e)[:4], e["author"]) for e in w.entries[before:]] == [
        (("send", w.tasks[tasks[0]]["message"], *tasks), dict(principal="eli", seat=ASKER, capacity=hold))]
    assert [(S.read(w, {"task": t})["to"], S.read(w, {"task": t})["position"]) for t in tasks] == \
        [(k1, "waiting"), (k2, "waiting")]
    w = S.courier(S.tick(w, 60))
    assert S.read(w, {"hold": hold})["live"]
    r = refused(S.send, S.tick(w, 180), "eli", ASKER, [k1, k2], "again", capacity=hold)
    assert (r.code, [(brief(e), e["due"]) for e in r.world.entries[len(w.entries):]]) == \
        ("capacity_ended", [(("end", hold, "lapsed"), 160)])


def test_a_send_to_a_selection_about_a_fact_is_refused():
    """A send to a selection that is about a fact is refused, since a joined message joins one task and a selection
    opens many.

    Scenario: under no line of §6.7, eli and p1 to p3 attend their own seats; eli sends p1 a task, then sends to
    `agent/k1` and `agent/k2` about that task, and again about an id that names nothing (§4.3: a message about an open
    task, by one of its two parties, to the other, joins it; §4.7).

    Expected behavior:
    - each of the two sends is refused `about_on_a_selection`, the second with no lookup of what it is about;
    - the task has no joined message.
    """
    k1, k2 = ("agent", "k1"), ("agent", "k2")
    w = a_fleet_through_the_surface()
    w, t = S.send(w, "eli", ASKER, k1, "a task")
    codes = [refused(S.send, w, "eli", ASKER, [k1, k2], "about it", about=about).code for about in (t, "t99")]
    assert codes == ["about_on_a_selection", "about_on_a_selection"]
    assert S.read(w, {"task": t})["joined"] == 0
