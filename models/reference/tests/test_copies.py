# SPDX-License-Identifier: Apache-2.0
"""Copies, lines and asks (§4.7): what a line counts, a line that could never be crossed, one copy for each
principal at a seat, an answer for each principal, a copy's ending served to the set, a set's default and
its root."""
import pytest

from kernel import holds as H, surface as S, tasks as T
from kernel.entry import brief
from kernel.props import check
from kernel.world import Refused, World
from record.driver import NO_LINES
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
    assert code(lambda _w: S.answer(_w, "p9", s, as_seat=("agent", "team/a"), kind="yes"), w) == "not_holder"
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


# ---- a refusal that lands its take, a cancel or an amend under a line, a joined message, no copies, an addition to
# copies, and the endings of copies with no line (§4.3, §4.5, §4.7) ----
def refused(fn, *a, **kw):
    """The refusal an act meets."""
    with pytest.raises(Refused) as r:
        fn(*a, **kw)
    return r.value


def test_a_refusal_by_act_that_lands_its_take_meets_one_copy_each():
    """A refusal by act of a copy, which lands its take first, is refused where its principal holds another copy of the
    same message at that seat.

    Scenario: under no line of §6.7, a pool, `agent/pool` of two places, attended by r1 and r2; the asker sends two
    copies there; r1 takes the first, and then refuses the second by act (§4.5: at an agent's seat a refusal by act
    lands the take first; §4.7: one principal holds at most one copy of what was said at one seat, however its take
    lands).

    Expected behavior:
    - the refusal is refused `one_copy_each`;
    - the second copy still reads `waiting`, with no custodian.
    """
    pool = ("agent", "pool")
    w = S.space(**NO_LINES)
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any", places=2)
    for p, k in (("asker", "asker"), ("r1", "pool"), ("r2", "pool")):
        w, _ = S.take(w, p, "agent", k)
    w, (c1, c2) = S.send(w, "asker", ASKER, pool, "look at this", copies=2)
    w, _ = S.take(w, "r1", c1, as_seat=pool)
    assert code(S.refuse, w, "r1", c2, as_seat=pool) == "one_copy_each"
    second = S.read(w, {"task": c2})
    assert (second["position"], second["custodian"]) == ("waiting", None)


def test_a_cancel_naming_the_message_of_copies_under_a_line_cancels_their_set():
    """A sender's cancel that names the message of copies under a line cancels their set, as a cancel of the set does,
    and its entry names the message, then the set.

    Scenario: under no line of §6.7, `review/space` of two places, held by p1 and p2; the asker sends two copies there
    under the line `all`, and cancels naming their message (§1.1: an entry names what the act names, then what it
    made or changed; §4.7: a message with several copies is their root, `cancel` names the message and acts on every
    copy, and a cancel of the root ends every copy, whatever `rest` says).

    Expected behavior:
    - the cancel appends the asker's `cancel`, made as its own seat in no capacity, stating `canceled` and naming the
      message and then the set, and then the plane's end of each copy;
    - the set reads `canceled`;
    - each copy reads `canceled`, with the detail `at the close`.
    """
    w = team_of_three(n=2)
    w, s = S.send(w, "asker", ASKER, SEAT, "two looks", copies=2, line={"n": "all"})
    m, (t1, t2) = w.sets[s]["message"], w.sets[s]["copies"]
    before = len(w.entries)
    w = S.cancel(w, "asker", m, as_seat=ASKER)
    assert [(brief(e), e["author"]) for e in w.entries[before:]] == [
        (("cancel", m, s, "canceled"), dict(principal="asker", seat=ASKER, capacity=None)),
        (("end", t1, "canceled"), "plane"), (("end", t2, "canceled"), "plane")]
    assert S.read(w, {"set": s})["ending"] == "canceled"
    assert [(S.read(w, {"task": t})["ending"], S.read(w, {"task": t})["detail"]) for t in (t1, t2)] == \
        [("canceled", "at the close")] * 2


def test_an_amend_of_a_copy_under_a_line_is_refused_as_a_cancel_of_it_is():
    """A sender's amend of one copy under a line is refused, as a cancel of that copy is, whether the copy is open or
    has closed: after the check of whose the copy is, and before that of its close. The copy keeps the set's deadline.

    Scenario: under no line of §6.7, `review/space` of two places, held by p1 and p2; the asker sends two copies there
    under the line `all`, due at 100, and amends the first copy's deadline to 200; p1, who did not send it, amends that
    copy and cancels it; then the courier passes at 100, the set's deadline, and the asker amends the first copy's
    deadline to 300 and cancels the copy (§4.7: the set's deadline is the deadline of every copy, a copy under a line
    is owed to the plane, which holds the set, and a cancel or an amend of one copy by its sender is refused, the copy
    open or closed; §7: a cancel and an amend are the sender's; §8.1: an act on a thing that has closed is refused).

    Expected behavior:
    - the first amend is refused `cancel_the_root`;
    - the copy still reads the deadline 100, at generation 1;
    - p1's amend of the copy and p1's cancel of it are each refused `not_owed`;
    - the asker's amend of the copy, now closed, is refused `cancel_the_root`, and so is the asker's cancel of it;
    - the copy reads `canceled`, due at 100.
    """
    k1 = ("agent", "k1")
    w = team_of_three(n=2)
    w, s = S.send(w, "asker", ASKER, SEAT, "two looks", copies=2, line={"n": "all"}, deadline=100)
    t1, _ = w.sets[s]["copies"]
    assert code(S.amend, w, "asker", t1, 200, as_seat=ASKER) == "cancel_the_root"
    first = S.read(w, {"task": t1})
    assert (first["deadline"], first["generation"]) == (100, 1)
    assert [code(S.amend, w, "p1", t1, 200, as_seat=k1), code(S.cancel, w, "p1", t1, as_seat=k1)] == ["not_owed"] * 2
    w = S.courier(S.tick(w, 100))
    assert [code(S.amend, w, "asker", t1, 300, as_seat=ASKER), code(S.cancel, w, "asker", t1, as_seat=ASKER)] == \
        ["cancel_the_root"] * 2
    closed = S.read(w, {"task": t1})
    assert (closed["ending"], closed["deadline"]) == ("canceled", 100)


def test_a_joined_message_that_states_copies_or_a_line_is_refused():
    """A message that would join a task, and states copies or a line, is refused, and joins nothing.

    Scenario: under no line of §6.7, the asker and bo attend their own seats, beside `review/space` held by p1 and p2;
    the asker sends bo a task, then sends bo a message about it stating three copies, and another stating the line
    `all` (§4.3: a message about an open task, by one of its two parties, to the other, joins it; §4.7: a joined
    message takes no copies and no line).

    Expected behavior:
    - each is refused `joined_takes_no_copies`;
    - the task has no joined message.
    """
    bo = ("agent", "bo")
    w = team_of_three(n=2)
    w, _ = S.take(w, "bo", "agent", "bo")
    w, t = S.send(w, "asker", ASKER, bo, "a task")
    codes = [code(S.send, w, "asker", ASKER, bo, "more", about=t, **stated)
             for stated in ({"copies": 3}, {"line": {"n": "all"}})]
    assert codes == ["joined_takes_no_copies", "joined_takes_no_copies"]
    assert S.read(w, {"task": t})["joined"] == 0


def test_a_send_of_no_copies_is_refused():
    """A send to one seat that states no copies is refused, and opens nothing.

    Scenario: under no line of §6.7, `review/space` of two places, held by p1 and p2; the asker sends there stating 0
    copies (§4.7: `copies` is how many tasks an address is given, 1 by default, and at least 1).

    Expected behavior:
    - the send is refused `no_copies`;
    - the refusal leaves no entry.
    """
    w = team_of_three(n=2)
    r = refused(S.send, w, "asker", ASKER, SEAT, "none", copies=0)
    assert r.code == "no_copies"
    assert (r.world or w).entries == w.entries


def test_an_addition_to_a_set_of_copies_is_refused():
    """An addition naming a set of copies, which has no expected set, is refused.

    Scenario: under no line of §6.7, `review/space` of two places, held by p1 and p2; the asker sends two copies there
    under the line `all`, then adds `agent/k1` to their set by an `ask` naming it (§4.7: an asker adds to an ask's
    expected set, by an `ask` naming it; a set of copies has none).

    Expected behavior:
    - the addition is refused `not_an_ask`;
    - the set still reads no expected set.
    """
    w = team_of_three(n=2)
    w, s = S.send(w, "asker", ASKER, SEAT, "two looks", copies=2, line={"n": "all"})
    assert code(S.ask, w, "asker", ASKER, add_to=s, members=[("agent", "k1")]) == "not_an_ask"
    assert S.read(w, {"set": s})["expected"] is None


def test_an_addition_is_refused_for_an_id_that_names_nothing_and_for_a_seat_of_an_undeclared_role():
    """An addition is refused for a lookup that missed: an id that names no fact, and a seat of a role not declared.

    Scenario: under no line of §6.7, the asker, bo and cy attend their own seats, beside `review/space` held by p1 and
    p2; the asker asks bo, expecting bo and cy under `all`; then it adds `agent/cy` to `s99`, an id that names nothing,
    and adds `agnet/di`, of a role not declared, to its ask (§4.7; §6.6 and §8.1: an exact lookup that missed is refused,
    with the nearest valid names; a lookup of a fact that does not exist is refused).

    Expected behavior:
    - the addition to `s99` is refused `no_such_fact`;
    - the addition of `agnet/di` is refused `undeclared`, with the nearest name `agent`;
    - the ask's expected set still reads bo and cy.
    """
    bo, cy = ("agent", "bo"), ("agent", "cy")
    w = team_of_three(n=2)
    for p in ("bo", "cy"):
        w, _ = S.take(w, p, "agent", p)
    w, s = S.ask(w, "asker", ASKER, bo, "agree?", expected=[bo, cy], line={"n": "all"})
    assert code(S.ask, w, "asker", ASKER, add_to="s99", members=[cy]) == "no_such_fact"
    undeclared = refused(S.ask, w, "asker", ASKER, add_to=s, members=[("agnet", "di")])
    assert (undeclared.code, undeclared.details["candidates"]) == ("undeclared", ["agent"])
    assert S.read(w, {"set": s})["expected"] == [bo, cy]


def test_each_ending_of_copies_with_no_line_is_served_to_their_sender_apart():
    """Each ending of copies sent with no line is served to the sender's head on its own, in the step that records it.

    Scenario: under no line of §6.7, `review/space` of two places, held by p1 and p2; the asker sends two copies there
    with no line; p1 answers the first, and then p2 the second (§4.6: a head advances in the step that records anything
    served to it; §4.7: without a line, each copy ends by itself, and the sender is told each ending, each served
    apart).

    Expected behavior:
    - after the first answer, the sender's head holds one `ending`, the first copy's;
    - after the second, it holds two, the first copy's and then the second's.
    """
    w = team_of_three(n=2)
    w, (t1, t2) = S.send(w, "asker", ASKER, SEAT, "two looks", copies=2)

    def endings(w):
        return [it["fact"] for it in S.read(w, {"head": ASKER}) if it["word"] == "ending"]
    w = S.answer(w, "p1", t1, as_seat=("agent", "k1"))
    assert endings(w) == [t1]
    w = S.answer(w, "p2", t2, as_seat=("agent", "k2"))
    assert endings(w) == [t1, t2]
