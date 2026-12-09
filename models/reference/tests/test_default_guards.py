# SPDX-License-Identifier: Apache-2.0
"""The default guards of §6.7 that count what is said and what is open: the rate and the burst, the budget for a
pair, the two caps on open tasks with each principal's share, a selection held to them, a gated act's pass
reading them again (§5), and the repeats guard. Each test sets the lines it needs, as an owner's limit would."""
import pytest

from kernel import holds as H, surface as S, tasks as T
from kernel.props import check
from kernel.world import Refused, World
from seats import seat_of, set_lines

K1, K2 = ("agent", "k1"), ("agent", "k2")
ANA, BO, CY = ("agent", "ana"), ("agent", "bo"), ("agent", "cy")
SEAT = ("review", "space")


def space(**lines):
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "workflow", scope="key", eligible="any", match="prefix", places=2)
    for p in ("ana", "bo", "cy"):
        w, _ = H.take(w, p, "agent", p)
    w, _ = H.take(w, "svc", "workflow", "run")                  # one principal that attends every run's seat
    w = set_lines(w, lines)
    return w


def code(fn, *a, **kw):
    with pytest.raises(Refused) as r:
        fn(*a, **kw)
    return r.value.code


def done(w, principal, t):
    return T.complete(T.take_on(T.take_task(w, principal, t, via="agent"), principal, t), principal, t)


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


def space_with_counts(**counts):
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    for p in ("ana", "bo", "cy"):
        w, _ = H.take(w, p, "agent", p)
    w = set_lines(w, counts)
    return w


def fleet(**sw):
    w = World(**sw)
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    for p, k in (("p1", "k1"), ("p2", "k2"), ("p3", "k3")):
        w, _ = H.take(w, p, "agent", k)
    return w


# ---- the rate and the burst count each message once for each party it reaches (§6.7) ----
def test_the_burst_refuses_the_eleventh_message_in_a_minute_and_the_rate_the_thirty_first_in_an_hour():
    w = space(rate=(30, 3600), burst=(10, 60))
    for i in range(10):
        w, _ = T.send(w, "ana", ANA, (BO, CY)[i % 2], "note %d" % i)
    assert code(T.send, w, "ana", ANA, BO, "an eleventh") == "burst"
    w, _ = T.send(w, "bo", BO, ANA, "another principal's own")      # each unit has its own
    for minute in range(1, 3):
        w = H.tick(w, 61)
        for i in range(10):
            w, _ = T.send(w, "ana", ANA, (BO, CY)[i % 2], "note %d.%d" % (minute, i))
    w = H.tick(w, 61)
    assert code(T.send, w, "ana", ANA, BO, "a thirty-first") == "rate"
    assert check(w) == []


def test_a_joined_message_a_post_and_an_ask_count_and_an_answer_does_not():
    w = space(burst=(3, 60))
    w, t = T.send(w, "ana", ANA, BO, "a question")
    w, _ = T.post(w, "ana", ANA, ["bo"], "a post")
    w, _ = T.ask(w, "ana", ANA, BO, "an ask", expected=[BO], line={"n": 1})
    assert code(T.send, w, "ana", ANA, BO, "more about it", about=t) == "burst"   # joined, so counted
    w = T.take_task(w, "bo", t, via="agent")
    w, _ = T.send(w, "bo", BO, ANA, "a reply", about=t)              # bo's own burst
    w = (lambda _w: S.answer(_w, "bo", t, as_seat=seat_of(_w, "bo", t)))(w)                                          # an answer counts against nothing
    w, _ = T.send(w, "bo", BO, CY, "a second of bo's")
    w, _ = T.send(w, "bo", BO, CY, "a third of bo's")               # the answer took none of the three
    assert code(T.send, w, "bo", BO, CY, "a fourth of bo's") == "burst"


@pytest.mark.parametrize("each,refused_at", [("each_address", "the second message"), ("once", "the third")])
def test_a_send_to_a_selection_counts_once_for_each_address_or_once(each, refused_at):
    w = space(burst=(2, 60), rate_selection=each)
    w, _ = T.send_each(w, "ana", ANA, [BO, CY], "to both")
    sends = [("the second message", BO), ("the third", CY)]
    for text, to in sends:
        if text == refused_at:
            assert code(T.send, w, "ana", ANA, to, text) == "burst"
            break
        w, _ = T.send(w, "ana", ANA, to, text)


def test_where_the_charter_names_an_attribute_each_value_has_a_rate_of_its_own():
    w = space(burst=(1, 60))
    w = S.rule(w, "owner", "count_by", "run")
    w, _ = T.send(w, "svc", ("workflow", "run/a"), BO, "from a", asserted={"run": "a"})
    w, _ = T.send(w, "svc", ("workflow", "run/b"), BO, "from b", asserted={"run": "b"})
    assert code(T.send, w, "svc", ("workflow", "run/c"), BO, "from a again", asserted={"run": "a"}) == "burst"


def test_copies_count_once_each_against_the_burst():
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "review", places=None)
    w, _ = H.take(w, "ana", "agent", "ana")
    w = S.rule(w, "owner", "limit", **{'burst': (10, 60)})
    assert code(T.send, w, "ana", ANA, ("review", "space"), "fifty", copies=50) == "burst"


def test_an_ask_counts_once_for_each_member_against_the_burst():
    w = space_with_counts(burst=(10, 60))
    assert code(T.ask, w, "ana", ANA, BO, "q", expected=[("agent", "p%d" % i) for i in range(11)], line={"n": 1}) == "burst"


def test_members_added_to_an_ask_count_against_the_burst_when_added():
    w = space_with_counts(burst=(5, 60))
    w, s = T.ask(w, "ana", ANA, BO, "q", expected=[("agent", "p1"), ("agent", "p2")], line={"n": 1})
    w = T.add_to_ask(w, "ana", s, [("agent", "p3"), ("agent", "p4"), ("agent", "p5")])
    assert code(T.add_to_ask, w, "ana", s, [("agent", "p6")]) == "burst"


def test_a_plan_is_counted_when_it_is_made_and_its_apply_reads_the_measure_again_without_counting_again():
    w = space_with_counts(burst=(10, 60))
    seats = [("agent", "x%d" % i) for i in range(11)]
    assert code(T.plan_send, w, "ana", ANA, seats, "to eleven") == "burst"
    w, plan = T.plan_send(w, "ana", ANA, seats[:10], "to ten")
    assert code(T.send, w, "ana", ANA, BO, "an eleventh message") == "burst"
    w, ts = T.apply_plan(w, "ana", ANA, plan["plan"])
    assert len(ts) == 10


def test_a_gated_send_counts_against_the_burst():
    w = space_of_four(burst=(1, 60))
    w, g = T.send(w, "ana", ANA, BO, "waits for approval", gate="approval")
    assert code(T.send, w, "ana", ANA, CY, "a second") == "burst"


# ---- the budget for a pair counts the seat acted as and the party sent to (§6.7) ----
def test_a_pair_of_seats_has_twenty_exchanges_a_day_in_both_directions_joined_messages_included():
    w = space(pair=(20, 86400), pair_unit="seats")
    w, t = T.send(w, "ana", ANA, BO, "start")
    w = T.take_task(w, "bo", t, via="agent")
    for i in range(19):
        w, _ = T.send(w, *(("bo", BO, ANA) if i % 2 == 0 else ("ana", ANA, BO)), "turn %d" % i, about=t)
    assert code(T.send, w, "ana", ANA, BO, "the twenty-first", about=t) == "pair"
    w = (lambda _w: S.answer(_w, "bo", t, as_seat=seat_of(_w, "bo", t)))(w)                                          # an answer never counts
    w, _ = T.send(w, "ana", ANA, CY, "another pair")
    w = H.tick(w, 86401)
    w, _ = T.send(w, "ana", ANA, BO, "a new day")
    assert check(w) == []


def test_a_loop_that_one_side_spreads_over_many_seats_gets_a_budget_for_each_and_the_rate_bounds_it():
    w = space(pair=(2, 86400), pair_unit="seats", burst=(5, 60))
    for run in ("a", "b"):
        for i in range(2):
            w, _ = T.send(w, "svc", ("workflow", "run/" + run), BO, "%s %d" % (run, i))
    assert code(T.send, w, "svc", ("workflow", "run/a"), BO, "a third from a") == "pair"
    w, _ = T.send(w, "svc", ("workflow", "run/c"), BO, "a new seat, a new pair")
    assert code(T.send, w, "svc", ("workflow", "run/d"), BO, "and another") == "burst"   # what bounds the spread


def test_a_selection_counts_once_against_each_addresss_pair():
    w = space(pair=(1, 86400), pair_unit="seats")
    w, _ = T.send_each(w, "ana", ANA, [BO, CY], "to both")
    assert code(T.send, w, "ana", ANA, BO, "again to bo") == "pair"
    assert code(T.send_each, w, "ana", ANA, [("agent", "dee"), CY], "refused whole") == "pair"


def test_counted_by_principals_as_version_4_had_it_a_fleet_shares_one_budget_and_a_pool_counts_as_its_seat():
    w = space(pair=(2, 86400), pair_unit="principals")
    w, _ = T.send(w, "svc", ("workflow", "run/a"), BO, "from a")
    w, _ = T.send(w, "svc", ("workflow", "run/b"), BO, "from b")
    assert code(T.send, w, "svc", ("workflow", "run/c"), BO, "from c") == "pair"     # one budget for the fleet
    w, _ = T.send(w, "ana", ANA, ("workflow", "run/x"), "to a seat svc attends")      # the far side known: svc
    w, _ = T.send(w, "ana", ANA, ("workflow", "run/y"), "again")
    assert code(T.send, w, "ana", ANA, ("workflow", "run/z"), "a third") == "pair"
    w = S.rule(w, "owner", "role", "pool", scope="key", eligible="any", places=2)
    w, _ = H.take(w, "r1", "pool", "x")
    w, _ = H.take(w, "r2", "pool", "x")
    for i in range(2):                                                # two runtimes: the far side is the seat
        w, _ = T.send(w, "ana", ANA, ("pool", "x"), "to the pool %d" % i)
    assert code(T.send, w, "ana", ANA, ("pool", "x"), "a third") == "pair"
    seats = [("workflow", "run/s%d" % i) for i in range(3)]          # a selection over seats one principal attends
    assert code(T.send_each, w, "cy", CY, seats, "to each run") == "pair"   # counts three against one pair


# ---- the cap of unattended tasks gates, the cap of gated ones refuses, and each principal has a share of each (§6.7) ----
def test_past_the_cap_of_unattended_tasks_a_task_is_gated_and_past_the_cap_of_gated_ones_the_send_is_refused():
    w = space(unattended_cap=2, gated_cap=1)
    w, t1 = T.send(w, "ana", ANA, BO, "one")
    w, t2 = T.send(w, "cy", CY, BO, "two")
    w, t3 = T.send(w, "ana", ANA, BO, "three")
    assert w.tasks[t3]["open"] and w.tasks[t3]["gated"] == "cap" and ("task", t3) not in w.heads[BO]
    assert code(T.send, w, "cy", CY, BO, "four") == "cap"
    assert code(T.take_task, w, "bo", t3) == "gated"                  # it has not started
    w = T.take_on(T.take_task(w, "bo", t1, via="agent"), "bo", t1)   # taken on: no longer unattended
    w = H.courier(w)
    assert not w.tasks[t3]["gated"] and ("task", t3) in w.heads[BO] and check(w) == []


def test_k_copies_are_k_tasks_against_the_cap():
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "review", places=3)
    w, _ = H.take(w, "ana", "agent", "ana")
    w = S.rule(w, "owner", "limit", **{'unattended': 2})
    w, s = T.send(w, "ana", ANA, ("review", "space"), "three reviews", copies=3, line={"n": 2})
    assert [w.tasks[t]["gated"] for t in w.sets[s]["copies"]] == [None, None, "cap"]


def test_a_principal_past_its_share_is_gated_while_another_principal_starts_and_past_its_gated_share_refused():
    w = space(unattended_cap=4, gated_cap=4, share=0.5)
    w, _ = T.send(w, "ana", ANA, BO, "one")
    w, _ = T.send(w, "ana", ANA, BO, "two")
    w, t3 = T.send(w, "ana", ANA, BO, "three")
    w, t4 = T.send(w, "ana", ANA, BO, "four")
    assert w.tasks[t3]["gated"] == w.tasks[t4]["gated"] == "share"
    assert code(T.send, w, "ana", ANA, BO, "five") == "share"         # half of the four gated places
    w, t5 = T.send(w, "cy", CY, BO, "another principal")
    assert not w.tasks[t5]["gated"] and check(w) == []
    w = T.cancel(w, "ana", min(t for t in w.tasks if w.tasks[t]["sender_principal"] == "ana"))
    w = H.courier(w)
    assert not w.tasks[t3]["gated"] and w.tasks[t4]["gated"] == "share"   # in the order of opening


def test_a_share_of_a_cap_is_compared_exactly_with_no_rounding():
    """A principal's share of a cap is the cap times the share, compared exactly: at a share of 0.29 of 100 places, its
    29th task is within its share, and its 30th past it, in each half and when a gated task starts.

    Scenario: the cap of unattended tasks at an address and the cap of gated ones are each 100, and a principal's
    share of each is 0.29 (§6.7; §6.2, "Which side of a line": a part of a line is its number times the part, with no
    rounding). ana sends bo 59 tasks; then she cancels her first, and the courier passes.

    Expected behavior:
    - her first 29 tasks are not gated, and her 30th is gated `share`;
    - her 58th is gated, and her 59th is refused `share`;
    - once she cancels her first, the courier starts her 30th, and her 31st still waits.
    """
    w = space(unattended_cap=100, gated_cap=100, share=0.29)
    sent = []
    for n in range(58):
        w, t = T.send(w, "ana", ANA, BO, "task %d" % n)
        sent.append(t)
    assert [w.tasks[t]["gated"] for t in sent[28:30]] == [None, "share"]
    assert w.tasks[sent[57]]["gated"] == "share"
    assert code(T.send, w, "ana", ANA, BO, "one past the gated share") == "share"
    w = H.courier(T.cancel(w, "ana", sent[0]))
    assert [w.tasks[t]["gated"] for t in sent[29:31]] == [None, "share"]


def test_a_share_of_0_fills_none_of_the_cap():
    """A share of 0 is a share: a principal's sends fill none of the cap, so its first task is gated.

    Scenario: the cap of unattended tasks at an address is 10 and a principal's share of it is 0 (§6.7: a principal's
    share of a cap is the part of it that its sends may fill). ana sends bo a task; then, with a cap of gated tasks of
    10 as well, she sends him another.

    Expected behavior:
    - her first task is gated `share`, as a wake is deferred `share` under a wake share of 0;
    - her second is refused `share`: past her share of the gated cap too.
    """
    w = space(unattended_cap=10, share=0)
    w, t = T.send(w, "ana", ANA, BO, "one, under a share of none")
    assert w.tasks[t]["gated"] == "share"
    w = set_lines(w, {"gated_cap": 10})
    assert code(T.send, w, "ana", ANA, BO, "two, under a share of none of each cap") == "share"


def test_a_task_held_at_a_share_of_0_stays_held_when_the_courier_passes():
    """A task held at a share of 0 never starts: however much room its address has, its principal's share has none.

    Scenario: the cap of unattended tasks at an address is 10 and a principal's share of it is 0 (§6.7). ana sends bo a
    task, and the courier passes (§8.2: a gated task starts at a pass when its address and its share have room).

    Expected behavior:
    - her task is gated `share`, and is still gated `share` once the courier has passed.
    """
    w = space(unattended_cap=10, share=0)
    w, t = T.send(w, "ana", ANA, BO, "one, under a share of none")
    w = H.courier(w)
    assert w.tasks[t]["gated"] == "share" and check(w) == []


def test_a_send_about_a_closed_task_opens_a_task_and_is_counted():
    w = space(unattended_cap=1)
    w, t = T.send(w, "ana", ANA, BO, "one")
    w = done(w, "bo", t)
    w, t2 = T.send(w, "ana", ANA, BO, "about the closed one", about=t)
    w, t3 = T.send(w, "ana", ANA, BO, "about it again", about=t)
    assert not w.tasks[t2]["gated"] and w.tasks[t3]["gated"] == "cap"


def test_a_selection_is_held_to_each_addresss_cap_and_share_and_refused_whole_past_a_gated_cap():
    w = space(unattended_cap=1, gated_cap=1)
    w, _ = T.send(w, "cy", CY, BO, "bo is full")
    w, ts = T.send_each(w, "ana", ANA, [BO, ("agent", "dee")], "to both")
    assert [w.tasks[t]["gated"] for t in ts] == ["cap", None]
    assert code(T.send_each, w, "ana", ANA, [("agent", "eve"), BO], "bo's gated place is taken") == "cap"
    assert "eve" not in repr([t["to"] for t in w.tasks.values()])    # refused whole: nothing was opened


def test_a_gated_acts_pass_reads_the_cap_again_gates_its_task_or_ends_the_act():
    w = space(unattended_cap=1, gated_cap=1)
    w, g1 = T.send(w, "ana", ANA, BO, "needs approval", gate="approval")
    w, g2 = T.send(w, "ana", ANA, BO, "needs it too", gate="approval")
    w, _ = T.send(w, "cy", CY, BO, "fills the cap meanwhile")
    w = S.witness(w, "owner", None, g1)
    t1 = max(w.tasks)
    assert w.tasks[t1]["gated"] == "cap"                              # read again: the task waits
    w = S.witness(w, "owner", None, g2)
    assert w.gated[g2]["state"] == "ended" and ("ending", g2) in w.heads[ANA] and check(w) == []


def test_a_task_held_at_a_full_share_holds_back_no_later_task_of_another_principal():
    w = space_of_four(unattended_cap=4, share=0.5)
    w, _ = T.send(w, "ana", ANA, BO, "one")
    w, _ = T.send(w, "ana", ANA, BO, "two")
    w, a3 = T.send(w, "ana", ANA, BO, "three: held at ana's share")
    w, _ = T.send(w, "cy", CY, BO, "cy one")
    w, _ = T.send(w, "cy", CY, BO, "cy two")
    w, c3 = T.send(w, "dee", ("agent", "dee"), BO, "dee: held at the cap")
    assert w.tasks[a3]["gated"] == "share" and w.tasks[c3]["gated"] == "cap"
    cy1 = next(t for t, x in w.tasks.items() if x["sender_principal"] == "cy")
    w = H.courier(T.cancel(w, "cy", cy1))                              # room at the cap; ana's share still full
    assert w.tasks[a3]["gated"] == "share" and not w.tasks[c3]["gated"]


# ---- the repeats guard: the same words from the same seat to the same address while unattended (§6.7) ----
def test_a_repeat_within_24_hours_is_refused_and_after_them_admitted():
    w = space()
    w, t = T.send(w, "ana", ANA, BO, "the same words", deadline=10 * 86400)
    assert code(T.send, w, "ana", ANA, BO, "the same words") == "repeat"
    w = H.tick(w, 86401)
    w, t2 = T.send(w, "ana", ANA, BO, "the same words")
    assert w.tasks[t]["open"] and t2 != t and check(w) == []


def test_the_same_words_to_the_same_address_while_the_first_waits_at_its_gate_are_a_repeat():
    w = fleet()
    w, g = T.send(w, "p1", K1, K2, "the same words", gate="approval")
    assert code(T.send, w, "p1", K1, K2, "the same words", gate="approval") == "repeat"
    assert code(T.send, w, "p1", K1, K2, "the same words") == "repeat"


def test_the_same_words_after_the_first_was_attended_or_from_another_seat_are_no_repeat():
    w = space_of_four()
    w, t = T.send(w, "ana", ANA, BO, "the same words")
    w, _ = T.send(w, "cy", CY, BO, "the same words")                   # another seat
    w = T.take_on(T.take_task(w, "bo", t, via="agent"), "bo", t)       # the first is attended
    w, _ = T.send(w, "ana", ANA, BO, "the same words")
    assert check(w) == []


def test_a_repeat_at_the_instant_of_the_first_is_refused_after_the_window_has_moved_as_at_its_start():
    """The window counts from the instant a message was sent, wherever the clock stands: the same words at the same
    instant are a repeat at time 0 and again once the clock has moved past the first window. A space's setting, not
    an owner's limit, gives the window, so that the scenario reads no `limit`."""
    w = World()
    w.counts["repeats"] = 1
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    for p in ("ana", "bo"):
        w, _ = H.take(w, p, "agent", p)
    w, _ = T.send(w, "ana", ANA, BO, "the same")
    assert code(T.send, w, "ana", ANA, BO, "the same") == "repeat"
    w = H.tick(w, 1)                                                   # the first is a window behind
    w, _ = T.send(w, "ana", ANA, BO, "the same")
    assert code(T.send, w, "ana", ANA, BO, "the same") == "repeat"
    assert check(w) == []


def test_a_selection_is_held_to_the_repeats_guard_and_copies_do_not_make_another_message():
    w = space_of_four()
    w, _ = T.send(w, "ana", ANA, BO, "the same words")
    assert code(T.send_each, w, "ana", ANA, [CY, BO], "the same words") == "repeat"
    w2 = team_of_four()
    w2, s = T.send(w2, "asker", ("agent", "asker"), SEAT, "review it", copies=2)
    assert code(T.send, w2, "asker", ("agent", "asker"), SEAT, "review it", copies=3) == "repeat"


# ---- the grammar's defaults hold with nothing declared (§6.7) ----
def test_the_defaults_hold_with_nothing_declared():
    from kernel import guards as G
    w = space()
    G.default_guards(w)
    assert (w.counts["rate"], w.counts["burst"], w.counts["pair"]) == ((30, 3600), (10, 60), (20, 86400))
    assert (w.counts["unattended_cap"], w.counts["gated_cap"], w.counts["share"], w.counts["pair_unit"]) == (20, 100, 0.5, "seats")


# ---- an owner's limit names a line of §6.7, and no other: a task's deadline is its kind's (§4.2) ----
@pytest.mark.parametrize("name", ["task deadline", "task deadlin"])
def test_an_owners_limit_on_a_tasks_deadline_is_no_line_of_the_guards(name):
    """An owner's limit sets the lines of §6.7 by the names it gives them; a task's deadline is not one of them, since
    it is its sender's, or its kind's, or fourteen days (§4.2), so a limit that names it names no line.

    Scenario: the owner sets a limit of 100 under `name`: `task deadline`, or the same with its last letter dropped.

    Expected behavior:
    - the limit is refused `undeclared`, naming what it was given;
    - no line is offered as the nearest: `task deadline` is no line to be near.
    """
    with pytest.raises(Refused) as r:
        S.rule(space(), "owner", "limit", **{name: 100})
    assert r.value.code == "undeclared" and r.value.details["name"] == name and r.value.details["candidates"] == []
