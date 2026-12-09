# SPDX-License-Identifier: Apache-2.0
"""Waking (§8.4, rule 7, and the guard on wakes of §6.7): when a wake is owed, what the receipt reports,
the spend line, and the wake's own call."""
import pytest

from kernel import door as D, holds as H, surface as S, tasks as T, wakes as W
from kernel.entry import brief
from kernel.props import check
from kernel.world import World
from seats import set_lines

SENDER, OTHER, RUN = ("agent", "ana"), ("agent", "bo"), ("agent", "run")
MIN = 60


def space(**card):
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w, _ = H.take(w, "ana", "agent", "ana")
    w, _ = H.take(w, "bo", "agent", "bo")
    w, b = H.take(w, "runtime", "agent", "run")
    return W.card(w, "runtime", b, **card), b


def space_with_a_door(push=False, **card):
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w, _ = H.take(w, "ana", "agent", "ana")
    w, b = H.take(w, "runtime", "agent", "run")
    w = W.card(w, "runtime", b, **card)
    return D.open_door(w, "runtime", b, push=push), b


def asked(w, who, seat, text):
    w, t = W.send(w, who, seat, RUN, text, wake=True)
    return w, w.receipts[t]["wake"]


def wake_calls(w, b):
    return [c for c in w.doors[b]["calls"] if c["call"] == "wake"]


def wake_space():
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w, _ = H.take(w, "ana", "agent", "ana")
    w, b = H.take(w, "runtime", "agent", "run")
    w = W.card(w, "runtime", b, wakeable=True)
    return D.open_door(w, "runtime", b), b


# ---- a wake is owed only where a send asks for one, or the receiver's card declares that arrivals wake it (§8.4, rule 7) ----
def test_a_quiet_send_owes_no_wake_even_while_something_waits():
    w, _ = space(wakeable=True)
    w, t = W.send(w, "ana", SENDER, RUN, "quiet")
    assert w.tasks[t]["open"] and W.owed(w, RUN) == [] and check(w) == []


def test_a_send_that_asks_owes_one_wake():
    w, _ = space(wakeable=True)
    w, t = W.send(w, "ana", SENDER, RUN, "now please", wake=True)
    assert W.owed(w, RUN) == [t]


def test_a_receiver_that_declares_arrivals_wake_it_is_woken_by_a_quiet_send():
    w, _ = space(wakeable=True, arrivals_wake=True)
    w, t = W.send(w, "ana", SENDER, RUN, "quiet")
    assert W.owed(w, RUN) == [t]


def test_a_receiver_whose_card_says_it_may_not_be_woken_is_never_owed_a_wake():
    w, _ = space(wakeable=False)
    w, t = W.send(w, "ana", SENDER, RUN, "now please", wake=True)
    assert W.owed(w, RUN) == [] and w.tasks[t]["open"]                 # the message is kept


# ---- the receipt reports the decision at once: granted, folded or deferred, and why (§8.4, rule 7; §6.7) ----
def test_arrivals_inside_the_fold_are_folded_into_the_wake_already_granted():
    w, _ = space(wakeable=True)
    w, first = asked(w, "ana", SENDER, "one")
    w, second = asked(H.tick(w, 10 * MIN), "bo", OTHER, "two")
    w, third = asked(H.tick(w, 16 * MIN), "ana", SENDER, "three")
    assert first == dict(decision="granted", why=None)
    assert second["decision"] == "folded" and second["why"] == "fold"
    assert third["decision"] == "granted"


def test_each_sender_has_a_half_share_of_the_day_and_the_seat_twelve():
    w, _ = space(wakeable=True)
    out = []
    for i in range(7):
        w, r = asked(H.tick(w, 16 * MIN), "ana", SENDER, "a%d" % i)
        out.append(r["decision"])
    assert out == ["granted"] * 6 + ["deferred"] and w.receipts[max(w.tasks)]["wake"]["why"] == "share"
    for i in range(6):
        w, r = asked(H.tick(w, 16 * MIN), "bo", OTHER, "b%d" % i)
    assert r["decision"] == "granted"
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w, _ = H.take(w, "cy", "agent", "cy")
    w, r = asked(H.tick(w, 16 * MIN), "cy", ("agent", "cy"), "c")
    assert r == dict(decision="deferred", why="guard") and check(w) == []


def test_a_senders_share_of_the_wakes_of_a_day_is_compared_exactly_with_no_rounding():
    """A sender's share of a seat's wakes in a day is the day's wakes times the share, compared exactly: at a share of
    0.07 of 100 wakes, its 7th wake is granted and its 8th deferred.

    Scenario: the guard on wakes allows 100 a day at a seat, and a sender's share is 0.07; ana asks the woken seat
    something eight times, 16 minutes apart, each past the fold (§6.2, "Which side of a line": with no rounding).

    Expected behavior:
    - the first seven are granted, and the eighth is deferred by its share.
    """
    w, _ = space(wakeable=True)
    w = set_lines(w, {"wakes": 100, "wake_share": 0.07})
    out = []
    for i in range(8):
        w, r = asked(H.tick(w, 16 * MIN), "ana", SENDER, "a%d" % i)
        out.append(r["decision"])
    assert out == ["granted"] * 7 + ["deferred"] and w.receipts[max(w.tasks)]["wake"]["why"] == "share"


def test_a_wake_is_counted_with_itself_against_a_share_that_is_not_whole():
    """A sender's wake is counted with itself against its share, and a share that is not whole is not rounded up: of
    13 wakes at a share of one half, 6.5, its 7th wake is past it.

    Scenario: the guard on wakes allows 13 a day at a seat, and a sender's share is 0.5; ana asks the woken seat
    something eight times, 16 minutes apart, each past the fold (§6.2, "Which side of a line": an act is counted with
    itself, and a part of a line is compared as it is, with no rounding).

    Expected behavior:
    - the first six are granted, and the seventh and eighth are deferred by her share.
    """
    w, _ = space(wakeable=True)
    w = set_lines(w, {"wakes": 13, "wake_share": 0.5})
    out = []
    for i in range(8):
        w, r = asked(H.tick(w, 16 * MIN), "ana", SENDER, "a%d" % i)
        out.append((r["decision"], r["why"]))
    assert out == [("granted", None)] * 6 + [("deferred", "share")] * 2


def test_a_wake_is_counted_with_itself_against_a_line_of_wakes_that_is_not_whole():
    """A seat's wakes in a day are counted with the wake asked against the line, and a line that is not whole is not
    rounded up: under a line of 2.5, the third wake is past it.

    Scenario: the guard on wakes allows 2.5 a day at a seat, and a sender's share is the whole of it; ana asks the
    woken seat something three times, 16 minutes apart (§6.2: an act is counted with itself).

    Expected behavior:
    - the first two are granted, and the third is deferred by the guard.
    """
    w, _ = space(wakeable=True)
    w = set_lines(w, {"wakes": 2.5, "wake_share": 1})
    out = []
    for i in range(3):
        w, r = asked(H.tick(w, 16 * MIN), "ana", SENDER, "a%d" % i)
        out.append((r["decision"], r["why"]))
    assert out == [("granted", None)] * 2 + [("deferred", "guard")]


def test_a_wake_share_of_0_fills_none_of_the_wakes():
    """A wake share of 0 is a share: a sender's wakes fill none of the day's, so its first wake is deferred.

    Scenario: a sender's share of a seat's wakes is 0 (§6.7), and ana asks the woken seat something.

    Expected behavior:
    - her wake is deferred `share`, as a task is gated `share` under a share of 0 of a cap.
    """
    w, _ = space(wakeable=True)
    w = set_lines(w, {"wake_share": 0})
    w, r = asked(w, "ana", SENDER, "one, under a share of none")
    assert (r["decision"], r["why"]) == ("deferred", "share")


def test_a_card_that_may_not_be_woken_is_reported_as_deferred_by_the_card():
    w, _ = space(wakeable=False)
    w, r = asked(w, "ana", SENDER, "one")
    assert r == dict(decision="deferred", why="card")


# ---- past the spend line a send keeps its message and loses its wake; the estimate is the card's word (§6.7) ----
def test_a_wake_whose_card_price_passes_the_line_for_a_send_is_deferred_and_the_message_kept():
    w, _ = space(wakeable=True, wake_cost={"money": 140})
    W.spend_line(w, per_send={"money": 100})
    w, t = W.send(w, "ana", SENDER, RUN, "now please", wake=True)
    assert w.tasks[t]["open"] and W.owed(w, RUN) == []
    assert w.receipts[t]["wake"] == dict(decision="deferred", why="spend", estimate={"money": 140}, source="card")


def test_the_line_for_a_space_in_a_day_counts_the_estimates_of_the_wakes_granted():
    w, _ = space(wakeable=True, wake_cost={"money": 50})
    W.spend_line(w, per_day={"money": 100})
    out = []
    senders = [("ana", SENDER), ("bo", OTHER), ("ana", SENDER)]
    for i, (who, seat) in enumerate(senders):
        w, t = W.send(H.tick(w, 16 * MIN), who, seat, RUN, "m%d" % i, wake=True)
        out.append(w.receipts[t]["wake"]["decision"])
    assert out == ["granted", "granted", "deferred"] and all(x["open"] for x in w.tasks.values()) and check(w) == []


def test_wakes_whose_estimates_reach_the_line_for_a_day_exactly_are_granted():
    """Money is compared as it is written: wakes whose estimates sum to the line for a day reach it and do not pass it.

    Scenario: the card prices each wake at 0.1 of money, and the line on the spend on wakes in a day is 0.3; ana asks
    the woken seat something four times, 16 minutes apart (§6.2, "Which side of a line": a count equal to the line's
    number is within it, and a number is compared with no rounding).

    Expected behavior:
    - the first three are granted, the third reaching the line, and the fourth is deferred by the spend.
    """
    w, _ = space(wakeable=True, wake_cost={"money": 0.1})
    w = set_lines(w, {"spend": {"per_day": {"money": 0.3}}})       # the owner's limit, so that the vector holds it
    out = []
    for i in range(4):
        w, r = asked(H.tick(w, 16 * MIN), "ana", SENDER, "a%d" % i)
        out.append((r["decision"], r["why"]))
    assert out == [("granted", None)] * 3 + [("deferred", "spend")]


def test_a_wake_whose_estimate_reaches_the_line_for_one_wake_exactly_is_granted():
    """Reaching the line on the spend of one wake is not passing it: an estimate equal to the line is within it.

    Scenario: the card prices each wake at 0.1 of money, and the line on the spend of one wake is 0.1; ana asks the
    woken seat something. Then the owner lowers that line to 0.09, and 16 minutes later ana asks again (§6.2, "Which
    side of a line": a number equal to the line's is within it, compared with no rounding).

    Expected behavior:
    - the first is granted, its estimate reaching the line;
    - the second is deferred by the spend, its estimate past the line.
    """
    w, _ = space(wakeable=True, wake_cost={"money": 0.1})
    w = set_lines(w, {"spend": {"per_send": {"money": 0.1}}})       # the owner's limit, so that the vector holds it
    w, r = asked(H.tick(w, 16 * MIN), "ana", SENDER, "a0")
    assert (r["decision"], r["why"]) == ("granted", None)
    w = set_lines(w, {"spend": {"per_send": {"money": 0.09}}})
    w, r = asked(H.tick(w, 16 * MIN), "ana", SENDER, "a1")
    assert (r["decision"], r["why"]) == ("deferred", "spend")


# ---- the wake's call: recorded before it is made, answered `ok`, retried within its fold (§8.4, rule 7) ----
def test_an_unanswered_wake_is_retried_on_the_doors_schedule_within_its_fold_and_spends_the_budget_once():
    w, b = space_with_a_door(wakeable=True)
    w, t = W.send(w, "ana", SENDER, RUN, "now please", wake=True)
    for _ in range(200):                                              # 2,000 seconds: past the fold of 15 minutes
        w = D.react(H.tick(w, 10))
    wakes = [c for c in w.doors[b]["calls"] if c["call"] == "wake"]
    assert [c["attempt"] for c in wakes] == [1, 2, 3, 4] and all(c["wake"] == wakes[0]["wake"] for c in wakes)
    assert len(w.wakes["granted"]) == 1 and W.owed(w, RUN) == []      # one wake of the budget; no longer owed
    assert [e["act"] for e in w.entries].count("wake") == 4 and check(w) == []


def test_a_wake_answered_ok_is_not_called_again():
    w, b = space_with_a_door(wakeable=True)
    w, t = W.send(w, "ana", SENDER, RUN, "now please", wake=True)
    w = D.react(w)
    w = D.wake_reply(w, b, w.doors[b]["calls"][-1]["wake"], "ok")
    for _ in range(30):
        w = D.react(H.tick(w, 10))
    assert [c["call"] for c in w.doors[b]["calls"]].count("wake") == 1


# ---- a wake that is owed is called at least once: however late the courier, across an interruption, and only once a gated send passes (§8.2; §8.4, rule 7) ----
def test_a_granted_wake_is_called_once_though_the_courier_comes_after_its_fold():
    w, b = space_with_a_door(wakeable=True)
    w, t = W.send(w, "ana", SENDER, RUN, "wake me", wake=True)
    w = D.react(H.tick(w, 16 * 60))
    assert len(wake_calls(w, b)) == 1
    w = D.react(H.tick(w, 3600))
    assert len(wake_calls(w, b)) == 1 and W.owed(w, RUN) == []          # and then only within its fold


def test_after_an_interruption_a_wakes_unanswered_call_is_retried_in_its_fold_started_again():
    w, b = space_with_a_door(wakeable=True)
    w, t = W.send(w, "ana", SENDER, RUN, "wake me", wake=True)
    w = D.react(H.outage(w, 16 * 60))                                  # the first call, after the interruption
    for _ in range(40):                                               # unanswered: retried within the new fold
        w = D.react(H.tick(w, 10))
    assert len(wake_calls(w, b)) >= 2


def test_a_wake_asked_on_a_gated_send_is_decided_at_its_pass_and_not_called_while_it_waits():
    from kernel import rules as R
    w, b = space_with_a_door(wakeable=True)
    w, g = W.send(w, "ana", SENDER, RUN, "wake me once approved", wake=True, gate="approval")
    w = D.react(H.tick(w, 10))
    assert wake_calls(w, b) == [] and w.receipts[g]["wake"]["decision"] == "at the pass"
    w = S.witness(w, "owner", None, g)                                     # a witness that is not the act's author
    t = max(w.tasks, key=lambda x: int(x[1:]))
    assert w.receipts[t]["wake"]["decision"] == "granted"
    w = D.react(w)
    assert [c["wake"] for c in wake_calls(w, b)] == [t]


def test_a_wake_granted_just_before_an_outage_longer_than_the_fold_is_called_after_it():
    w, b = wake_space()
    w, t = W.send(w, "ana", ("agent", "ana"), ("agent", "run"), "now please", wake=True)
    assert w.receipts[t]["wake"]["decision"] == "granted"
    w = H.outage(w, 16 * 60)                                        # the courier never ran inside the fold
    w = D.react(H.tick(w, 1))
    assert len(wake_calls(w, b)) == 1


def test_the_fold_is_counted_from_the_grant_and_not_from_the_courier_s_first_pass():
    w, b = wake_space()
    w, t = W.send(w, "ana", ("agent", "ana"), ("agent", "run"), "now please", wake=True)
    w = D.react(H.tick(w, 600))                                     # the courier is late, inside the fold
    w = D.react(H.tick(w, 400))                                     # 1,000 s after the grant: the fold has ended
    assert len(wake_calls(w, b)) == 1 and W.owed(w, ("agent", "run")) == []


# ---- a notice that a subscription serves is an arrival (§8.4, rule 7) ----
@pytest.mark.parametrize("on", [True, False])
def test_a_notice_wakes_its_subscriber_on_its_own_share_and_on_no_receipt(on):
    w, b = space_with_a_door(wakeable=True, arrivals_wake=True)
    w.counts["notices_wake"] = on
    w, t = T.send(w, "ana", SENDER, ("agent", "ana"), "a fact the subscriber watches")
    w = W.serve_notice(w, RUN, t, "runtime")
    assert ("notice", t) in w.heads[RUN]
    assert [brief(e)[-1] for e in w.entries if e["act"] == "wake" and RUN in brief(e)] == (["granted"] if on else [])
    assert (W.owed(w, RUN) == [t]) is on and t not in w.receipts
    w = D.react(w)
    assert len(wake_calls(w, b)) == (1 if on else 0)


# ---- with nothing set, a notice wakes its subscriber (§8.4, rule 7) ----
def test_with_nothing_set_a_notice_wakes_its_subscriber():
    w, b = space_with_a_door(wakeable=True, arrivals_wake=True)
    w, t = T.send(w, "ana", SENDER, ("agent", "ana"), "a fact the subscriber watches")
    w = W.serve_notice(w, RUN, t, "runtime")
    assert W.owed(w, RUN) == [t]
