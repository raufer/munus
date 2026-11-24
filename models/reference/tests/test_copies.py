# SPDX-License-Identifier: Apache-2.0
"""Copies, lines and asks (§4.7): what a line counts, a line that could never be crossed, one copy for each
principal at a seat, an answer for each principal, a copy's ending served to the set, a set's default and
its root."""
import pytest

from kernel import holds as H, surface as S, tasks as T
from kernel.props import check
from kernel.world import Refused, World
from seats import attended

SEAT, ASKER = ("review", "space"), ("agent", "asker")


def team_of_three(n=3, **sw):
    w = World(**sw)
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "review", places=n)
    for i in range(1, n + 1):
        w, _ = H.take(w, "p%d" % i, "agent", "k%d" % i)
        w, _ = H.take(w, "p%d" % i, "review", "space", as_seat=("agent", "k%d" % i))
    w, _ = H.take(w, "asker", "agent", "asker")
    return w


def team(n=5, **sw):
    w = World(**sw)
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "review", places=n)
    for i in range(1, n + 1):
        w, _ = H.take(w, "p%d" % i, "agent", "k%d" % i)
        w, _ = H.take(w, "p%d" % i, "review", "space", as_seat=("agent", "k%d" % i))
    w, _ = H.take(w, "asker", "agent", "asker")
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


def code(fn, *a, **kw):
    with pytest.raises(Refused) as r:
        fn(*a, **kw)
    return r.value.code


def worked(w, principal, t):
    return T.take_on(T.take_task(w, principal, t, via="agent"), principal, t)


def first(bad, prefix):
    return [b for b in bad if b.startswith(prefix)]


def one_principal_at_two_seats():
    return _one_principal_at_two_seats()


def _one_principal_at_two_seats():
    """p1 attends the agents' seats k1 and k2, p2 attends k3; each of the three seats holds the review seat."""
    w = World()
    w = S.rule(w, "owner", "role", "agent", eligible="any", scope="key")
    w = S.rule(w, "owner", "role", "review", places=3, eligible="any")
    for p, k in (("p1", "k1"), ("p1", "k2"), ("p2", "k3"), ("asker", "asker")):
        w, _ = H.take(w, p, "agent", k)
    for p, k in (("p1", "k1"), ("p1", "k2"), ("p2", "k3")):
        w, _ = H.take(w, p, "review", "space", as_seat=("agent", k))
    return w


def a_pool_of_two():
    """r1 and r2 attend one agent's seat of two places, a pool; the asker attends its own."""
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any", places=2)
    for p, k in (("asker", "asker"), ("r1", "pool"), ("r2", "pool")):
        w, _ = H.take(w, p, "agent", k)
    return w


# ---- a line counts distinct principals at one seat, and each address of a selection on its own (§4.7) ----
@pytest.mark.parametrize("by_seat", [True, False])
def test_one_engine_at_two_addresses_of_a_selection_under_a_line_of_all(by_seat):
    """One engine that answers the copy at each of two addresses of a selection meets a line of all where the line
    counts each address of a selection on its own, and not where it counts a distinct principal always.

    Scenario: `agent` declared, whose seats are its keys, matched by prefix; the asker registers `agent/asker`, and the
    engine registers `agent/job`, which covers every job's seat. The asker sends to the selection of `agent/job/1` and
    `agent/job/2` under the line `all`, and the engine answers each copy as that copy's seat (§2, §4.7). What varies is
    the switch `line_distinct_at_a_seat`: on, the rule of the text; off, version 4's.

    Expected behavior:
    - the set ends `completed` with the switch on, and `refused` with it off, and every property holds.
    """
    w = World(line_distinct_at_a_seat=by_seat)
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any", match="prefix")
    w, _ = H.take(w, "asker", "agent", "asker")
    w, _ = H.take(w, "engine", "agent", "job")                      # one engine attends every job's seat
    seats = [("agent", "job/1"), ("agent", "job/2")]
    w, s = T.send_each(w, "asker", ASKER, seats, "close the quarter", line={"n": "all"}, deadline=100)
    for t in w.sets[s]["copies"]:
        w = S.answer(w, "engine", t, as_seat=w.tasks[t]["to"])     # each part of the round is done, as its own seat
    assert w.sets[s]["ending"] == ("completed" if by_seat else "refused") and check(w) == []


def test_at_one_seat_a_line_still_counts_distinct_principals():
    w = team_of_three()
    w, s = T.send(w, "asker", ASKER, SEAT, "two reviews", copies=3, line={"n": 2}, deadline=100)
    t1, t2, _ = w.sets[s]["copies"]
    w = T.complete(worked(w, "p1", t1), "p1", t1)
    assert code(T.take_task, w, "p1", t2, via="agent") == "one_copy_each"   # one copy of what was said at one seat
    assert w.sets[s]["open"] and check(w) == []


# ---- a line whose number is above the copies, or above the expected set, is refused; `majority` is more than half (§4.7) ----
def test_a_line_above_the_copies_or_the_selection_or_the_expected_set_is_refused():
    w = team_of_three()
    assert code(T.send, w, "asker", ASKER, SEAT, "three of two", copies=2, line={"n": 3}) == "line_past_copies"
    assert code(T.send_each, w, "asker", ASKER, [("agent", "k1"), ("agent", "k2")], "x", line={"n": 3}) == "line_past_copies"
    assert code(T.ask, w, "asker", ASKER, SEAT, "q", expected=[("agent", "k1")], line={"n": 2}) == "line_past_copies"
    w, s = T.send(w, "asker", ASKER, SEAT, "two of two", copies=2, line={"n": 2})
    assert check(w) == []


def test_majority_of_an_ask_of_four_is_three():
    w = team_of_four()
    w, s = T.ask(w, "asker", ("agent", "asker"), SEAT, "ship?", expected=[("agent", "k1"), ("agent", "k2"), ("agent", "k3"), ("agent", "k4")], line={"n": "majority"})
    w = (lambda _w: S.answer(_w, "p2", s, as_seat=("agent", "k2"), kind="yes"))((lambda _w: S.answer(_w, "p1", s, as_seat=("agent", "k1"), kind="yes"))(w))
    assert w.sets[s]["open"]
    w = (lambda _w: S.answer(_w, "p3", s, as_seat=("agent", "k3"), kind="yes"))(w)
    assert not w.sets[s]["open"]


# ---- one copy for each principal at one seat; an answer counts once for each principal (§4.7) ----
def test_a_principal_whose_copy_ended_while_it_held_it_takes_no_other_and_one_that_released_may():
    w = team_of_three()
    w, s = T.send(w, "asker", ASKER, SEAT, "two reviews", copies=3, line={"n": 2}, deadline=100)
    t1, t2, t3 = w.sets[s]["copies"]
    w = T.refuse_task(T.take_task(w, "p1", t1, via="agent"), "p1", t1)
    assert w.tasks[t1]["ending"] == "refused"
    assert code(T.take_task, w, "p1", t2, via="agent") == "one_copy_each"
    w = T.release_task(T.take_task(w, "p2", t2, via="agent"), "p2", t2)
    w = T.take_task(w, "p2", t3, via="agent")                         # released: it may take another
    assert check(w) == []


def test_a_principals_later_answer_replaces_its_earlier_one_until_the_close():
    w = team_of_three()
    w, s = T.ask(w, "asker", ASKER, SEAT, "ship it?", expected=[("agent", "k1"), ("agent", "k2")], line={"n": 2}, deadline=100)
    w = (lambda _w: S.answer(_w, "p1", s, as_seat=("agent", "k1"), kind="no"))(w)
    w = (lambda _w: S.answer(_w, "p1", s, as_seat=("agent", "k1"), kind="yes"))(w)
    assert w.sets[s]["answers"] == {"p1": "yes"} and w.sets[s]["open"]
    w = (lambda _w: S.answer(_w, "p2", s, as_seat=("agent", "k2"), kind="yes"))(w)
    assert not w.sets[s]["open"] and check(w) == []


def test_one_principal_at_two_members_of_an_ask_answers_once_and_its_latest_counts():
    w = World()
    w = S.rule(w, "owner", "role", "agent", carries=("witness",), scope="key", eligible="any", match="prefix")
    w, _ = H.take(w, "asker", "agent", "asker")
    w, _ = H.take(w, "eng", "agent", "team")
    w, _ = H.take(w, "p9", "agent", "p9")
    members = [("agent", "team/a"), ("agent", "team/b"), ("agent", "p9")]
    w, s = T.ask(w, "asker", ("agent", "asker"), ("agent", "team"), "ship?", expected=members, line={"n": 2})
    w = (lambda _w: S.answer(_w, "eng", s, as_seat=("agent", "team/a"), kind="no"))(w)
    w = (lambda _w: S.answer(_w, "eng", s, as_seat=("agent", "team/b"), kind="yes"))(w)
    assert w.sets[s]["answers"] == {"eng": "yes"} and w.sets[s]["open"]
    assert code(lambda _w: S.answer(_w, "p9", s, as_seat=("agent", "team/a"), kind="yes"), w) == "not_asked"
    w = (lambda _w: S.answer(_w, "p9", s, as_seat=("agent", "p9"), kind="yes"))(w)
    assert not w.sets[s]["open"]


# ---- a copy under a line is owed to the set, which the plane holds; its ending is served there (§4.7; L1) ----
def test_a_detached_copys_ending_after_the_close_is_served_to_the_set_and_the_sender_is_told_the_sets_alone():
    w = team()
    w, s = T.send(w, "asker", ASKER, SEAT, "try it", copies=3, line={"n": 1}, rest="detach", deadline=50)
    t1, t2, t3 = w.sets[s]["copies"]
    w = T.complete(worked(w, "p1", t1), "p1", t1)                  # the line is crossed; the others detach
    w = T.complete(worked(w, "p2", t2), "p2", t2)                  # one ends by its custodian after the close
    w = H.courier(H.tick(w, 60))                                    # and one at the set's deadline
    assert not w.tasks[t2]["open"] and w.tasks[t3]["ending"] == "expired"
    assert {("ending", t) for t in (t1, t2, t3)} <= set(w.heads[("set", s)])
    assert [it for it in w.heads[ASKER] if it[0] == "ending"] == [("ending", s)]
    assert check(w) == []


def test_copies_that_the_close_cancels_are_served_to_the_set():
    w = team()
    w, s = T.send(w, "asker", ASKER, SEAT, "try it", copies=2, line={"n": 1}, deadline=50)
    t1, t2 = w.sets[s]["copies"]
    w = T.complete(worked(w, "p1", t1), "p1", t1)
    assert w.tasks[t2]["ending"] == "canceled" and ("ending", t2) in w.heads[("set", s)] and check(w) == []


def test_the_checker_catches_an_ending_served_to_nobody(monkeypatch):
    real = T._serve_ending
    monkeypatch.setattr(T, "_serve_ending", lambda w, t: None if t["parent"] else real(w, t))   # the mistake: a copy's goes nowhere
    w = team()
    w, s = T.send(w, "asker", ASKER, SEAT, "try it", copies=2, line={"n": 1}, deadline=50)
    t1, t2 = w.sets[s]["copies"]
    w = T.complete(worked(w, "p1", t1), "p1", t1)
    assert first(check(w), "L1 served")


# ---- a set's default, for an act that waits on it; only the root of a set is canceled (§4.7) ----
@pytest.mark.parametrize("default,state", [("proceed", "passed"), ("stop", "ended")])
def test_an_act_gated_on_an_ask_follows_its_default_when_the_ask_expires(default, state):
    w = team_of_four()
    w, s = T.ask(w, "asker", ("agent", "asker"), SEAT, "may I?", expected=[("agent", "k1")], line={"n": 1}, deadline=100,
                 default=default)
    w, g = T.send(w, "asker", ("agent", "asker"), ("agent", "k2"), "if yes", gate=("set", s))
    w = H.courier(H.tick(w, 101))
    assert w.sets[s]["ending"] == "expired" and w.gated[g]["state"] == state


def test_an_act_gated_on_an_ask_passes_when_it_completes():
    w = team_of_four()
    w, s = T.ask(w, "asker", ("agent", "asker"), SEAT, "may I?", expected=[("agent", "k1")], line={"n": 1}, deadline=100)
    w, g = T.send(w, "asker", ("agent", "asker"), ("agent", "k2"), "if yes", gate=("set", s))
    w = (lambda _w: S.answer(_w, "p1", s, as_seat=("agent", "k1"), kind="yes"))(w)
    assert w.gated[g]["state"] == "passed"


def test_escalate_puts_the_same_ask_to_the_next_party_with_the_same_length_of_deadline():
    w = team_of_four()
    w, s = T.ask(w, "asker", ("agent", "asker"), SEAT, "may I?", expected=[("agent", "k1")], line={"n": 1}, deadline=100,
                 default="escalate", escalation=[("agent", "k2"), ("agent", "k3")])
    w, g = T.send(w, "asker", ("agent", "asker"), ("agent", "k4"), "if yes", gate=("set", s))
    w = H.courier(H.tick(w, 101))
    nxt = w.gated[g]["gate"][1]
    assert nxt != s and w.sets[nxt]["expected"] == [("agent", "k2")] and w.gated[g]["state"] == "waiting"
    w = (lambda _w: S.answer(_w, "p2", nxt, as_seat=("agent", "k2"), kind="yes"))(w)
    assert w.gated[g]["state"] == "passed"


def test_a_copy_under_a_line_cannot_be_canceled_alone():
    w = team_of_four()
    w, s = T.send(w, "asker", ("agent", "asker"), SEAT, "three", copies=3, line={"n": 2})
    assert code(T.cancel, w, "asker", w.sets[s]["copies"][0]) == "cancel_the_root"


# ---- one principal, one copy; a line counts principals, and a copy taken back or completed by attention (§4.7) ----
def test_one_principal_at_two_agents_seats_takes_one_copy_and_a_line_of_all_needs_another_principal():
    w = one_principal_at_two_seats()
    w, s = T.send(w, "asker", ASKER, SEAT, "two reviews", copies=2, line={"n": "all"}, deadline=100)
    a, b = w.sets[s]["copies"]
    w = T.complete(worked(w, "p1", a), "p1", a)
    assert code(T.take_task, w, "p1", b, via="agent") == "one_copy_each"
    w = T.complete(worked(w, "p2", b), "p2", b)
    assert w.sets[s]["ending"] == "completed" and check(w) == []


def test_an_ask_whose_members_have_fewer_principals_than_its_line_needs_is_not_met_and_expires():
    w = one_principal_at_two_seats()
    m1, m2, m3 = ("agent", "k1"), ("agent", "k2"), ("agent", "k3")
    w, s = T.ask(w, "asker", ASKER, m1, "agree?", expected=[m1, m2, m3], line={"n": "all"}, deadline=100)
    w = (lambda _w: S.answer(_w, "p1", s, as_seat=m1))(w)
    w = (lambda _w: S.answer(_w, "p1", s, as_seat=m2))(w)                              # the same principal: it replaces, and counts once
    w = (lambda _w: S.answer(_w, "p2", s, as_seat=m3))(w)
    assert len(w.sets[s]["answers"]) == 2 and w.sets[s]["open"]
    w = H.courier(H.tick(w, 100))
    assert w.sets[s]["ending"] == "expired" and check(w) == []


def test_a_principal_whose_copy_was_taken_back_by_a_lapse_may_take_another():
    w = one_principal_at_two_seats()
    w, s = T.send(w, "asker", ASKER, SEAT, "two reviews", copies=2, line={"n": 1}, deadline=100)
    a, b = w.sets[s]["copies"]
    w = T.take_task(w, "p2", a, via="agent")
    bid = T._custodian(w.tasks[a])["binding"]
    w = H.revoke(w, "owner", bid, "a ground")                         # the binding lapses: the copy returns to its seat
    w, _ = H.take(w, "p2", "review", "space", as_seat=("agent", "k3"))
    w = T.take_task(w, "p2", b, via="agent")
    assert T._custodian(w.tasks[b])["principal"] == "p2" and check(w) == []


def test_a_copy_completed_by_attention_counts_towards_the_line():
    w = a_pool_of_two()
    w, s = T.send(w, "asker", ASKER, ("agent", "pool"), "look at this", copies=2, line={"n": 1}, deadline=1000)
    c1, _ = w.sets[s]["copies"]
    w = attended(T.show(T.take_task(w, "r1", c1, via="door"), "r1", c1), "r1", c1)
    assert w.tasks[c1]["by"] == "attention" and w.sets[s]["ending"] == "completed" and check(w) == []


def test_copies_at_one_seat_count_once_against_the_limit_for_a_pair():
    w = team_of_three()
    w = S.rule(w, "owner", "limit", **{'limit for a pair': (1, 86400)})
    w, _ = T.send(w, "asker", ASKER, SEAT, "three reviews", copies=3)
    assert code(T.send, w, "asker", ASKER, SEAT, "and one more") == "pair"


def test_a_detached_copy_that_completes_after_the_close_is_not_counted_and_the_sets_ending_stands():
    w = team()
    w, s = T.send(w, "asker", ASKER, SEAT, "try it", copies=2, line={"n": 1}, rest="detach", deadline=50)
    t1, t2 = w.sets[s]["copies"]
    w = T.complete(worked(w, "p1", t1), "p1", t1)                  # the line is met: the set closes, counted [p1]
    at_close = S.read(w, {"set": s})
    assert (at_close["ending"], at_close["counted"]) == ("completed", ["p1"])
    w = T.complete(worked(w, "p2", t2), "p2", t2)                  # the detached copy completes after the close
    after = S.read(w, {"set": s})
    assert w.tasks[t2]["ending"] == "completed" and ("ending", t2) in w.heads[("set", s)]   # served to the set
    assert (after["ending"], after["detail"], after["counted"]) == ("completed", "line met", ["p1"])   # the closed set's word (§4.5)
    assert [it for it in w.heads[ASKER] if it[0] == "ending"] == [("ending", s)] and check(w) == []
