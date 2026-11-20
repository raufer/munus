# SPDX-License-Identifier: Apache-2.0
"""A send to a selection (§4.7): an explicit list of seats, each once, frozen by digest, applied as exactly
that list, under a cap (§6.7)."""
import pytest

from kernel import holds as H, surface as S, tasks as T
from kernel.entry import stated
from kernel.props import check
from kernel.world import Refused, World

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
