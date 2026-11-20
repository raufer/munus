# SPDX-License-Identifier: Apache-2.0
"""The three hypotheses of the specification's §12, as evidence and not as opinion."""
import pytest

from kernel import surface as S
from seats import attended as attend_turn, hold_seat, seat_of
from kernel import holds as H, rules as R, tasks as T
from kernel.explore import walk
from kernel.props import check
from kernel.world import Refused, World
from kernel.entry import brief, stated

K1, K2, K3 = ("agent", "k1"), ("agent", "k2"), ("agent", "k3")


def refused(fn, code):
    with pytest.raises(Refused) as r:
        fn()
    assert r.value.code == code, r.value.code


# ======================= H1: one declared hold =======================
def declared():
    w = World()
    H.declare(w, "assistant", "alice", scope="key", eligible="registrant", lease=5)                    # an agent: a session at a key
    H.declare(w, "engine", "ops", scope="key", match="prefix", eligible="registrant")                  # an agent whose engine attends every key
    w = S.rule(w, "owner", "role", "edit", match="prefix", places=1, lease=5, term=20)             # an exclusive claim, with a term
    w = S.rule(w, "owner", "role", "note", match="prefix", places=None)                            # an advisory claim
    w = S.rule(w, "owner", "role", "gpu", capacity=20)                                             # a counted resource
    w = S.rule(w, "owner", "role", "room", match="interval")                                       # a slot within a room
    w = S.rule(w, "owner", "role", "reviewer", places=2, lease=5, keepalive=False)                 # a role with two places
    w = S.rule(w, "owner", "role", "oncall", lease=None)                                           # a standby role
    return w


def seated(w, n=3):
    """p1 to pn, each attending an agent's seat, k1 to kn: the seat, never the principal, holds any other role (§3.1)."""
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    for i in range(1, n + 1):
        w, _ = H.take(w, "p%d" % i, "agent", "k%d" % i)
    return w


def test_h1_a_session_registers_and_a_heartbeat_keeps_it():
    w = declared()
    w, a = H.take(w, "alice", "assistant", "alice")
    for _ in range(4):
        w = H.heartbeat(H.tick(w, 4), "alice", a)
    assert H.courier(w).bindings[a]["live"]
    w = H.courier(H.tick(w, 6))                                                           # silence
    assert w.bindings[a]["how"] == "lapsed" and check(w) == []


def test_h1_a_restart_takes_its_own_place_under_a_new_generation():
    w = declared()
    w, a = H.take(w, "alice", "assistant", "alice")
    old = H.token(w, w.bindings[a])
    w, again = H.take(w, "alice", "assistant", "alice")
    assert again == a and H.token(w, w.bindings[a]) > old and check(w) == []


def test_h1_a_stranger_is_refused_and_an_offer_lets_one_in():
    w = declared()
    refused(lambda: H.take(w, "mallory", "assistant", "alice"), "not_eligible")
    w2, b = H.take(w, "bob", "assistant", "alice", offered=True)
    assert w2.bindings[b]["live"] and check(w2) == []


def test_h1_an_engine_attends_every_key_and_a_session_cannot_take_one():
    w = declared()
    w, e = H.take(w, "ops", "engine", "desk")                                             # one hold, by prefix
    refused(lambda: H.take(w, "ops", "engine", "desk/D-1"), "full")
    assert check(w) == []


def test_h1_an_exclusive_claim_an_advisory_one_and_a_term():
    w = seated(declared(), 2)
    w, c1 = H.take(w, "p1", "edit", "/a", as_seat=K1)
    refused(lambda: H.take(w, "p2", "edit", "/a/b", as_seat=K2), "full")
    w, c2 = H.take(w, "p2", "edit", "/c", as_seat=K2)
    w, n1 = H.take(w, "p1", "note", "/a", as_seat=K1)
    w, n2 = H.take(w, "p2", "note", "/a/b", as_seat=K2)                                   # advisory: both land
    assert ("crossing", n2) in w.heads[K1] and ("crossing", n1) in w.heads[K2]            # and both holders are told
    for _ in range(6):                                                                    # kept alive, and still ended by its term
        w = H.heartbeat(H.tick(w, 4), "p1", c1)
    w = H.courier(w)
    assert w.bindings[c1]["how"] == "expired" and check(w) == []


def test_h1_five_of_twenty_units():
    w = seated(declared())
    w, _ = H.take(w, "p1", "gpu", "pool", units=15, as_seat=K1)
    w, _ = H.take(w, "p2", "gpu", "pool", units=5, as_seat=K2)
    refused(lambda: H.take(w, "p3", "gpu", "pool", units=1, as_seat=K3), "full")
    assert check(w) == []


def test_h1_a_slot_within_a_room():
    w = seated(declared())
    w, _ = H.take(w, "p1", "room", ("A", 10, 12), as_seat=K1)
    w, _ = H.take(w, "p2", "room", ("B", 10, 12), as_seat=K2)                             # another room, the same hour
    w, _ = H.take(w, "p3", "room", ("A", 12, 13), as_seat=K3)                             # the same room, the next hour
    refused(lambda: H.take(w, "p3", "room", ("A", 11, 13), as_seat=K3), "full")
    assert check(w) == []


def test_h1_two_places_a_third_taker_and_a_role_that_only_work_renews():
    w = seated(declared())
    w, r1 = H.take(w, "p1", "reviewer", "space", as_seat=K1)
    w, r2 = H.take(w, "p2", "reviewer", "space", as_seat=K2)
    refused(lambda: H.take(w, "p3", "reviewer", "space", as_seat=K3), "full")
    w = H.heartbeat(H.tick(w, 4), "p1", r1)                                               # a bare heartbeat does not renew a role
    w = H.courier(H.tick(w, 2))
    assert w.bindings[r1]["how"] == "lapsed"
    w, r3 = H.take(w, "p3", "reviewer", "space", as_seat=K3)
    assert check(w) == []


def test_h1_a_standby_role_does_not_lapse():
    w = seated(declared(), 1)
    w, o = H.take(w, "p1", "oncall", "space", as_seat=K1)
    assert H.courier(H.tick(w, 10_000)).bindings[o]["live"]


def test_h1_a_removal_bites_at_its_entry_and_what_was_in_hand_returns_to_the_seat():
    w = declared()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    for p, k in (("p1", "k1"), ("p2", "k2"), ("p3", "k3")):
        w, _ = H.take(w, p, "agent", k)
    w, r1 = H.take(w, "p1", "reviewer", "space", as_seat=K1)
    w, tid = T.send(w, "p3", K3, ("reviewer", "space"), "please review")                  # owed to the seat
    w = T.take_on(T.take_task(w, "p1", tid, via="agent"), "p1", tid)
    w = H.revoke(w, "owner", r1, "silent")
    assert not w.bindings[r1]["live"]
    refused(lambda: T.send(w, "p1", K1, K3, "as reviewer", capacity=r1), "capacity_ended")
    assert w.tasks[tid]["open"] and w.tasks[tid]["custody"][0]["outcome"] == "returned"   # back at the seat
    w, r2 = H.take(w, "p2", "reviewer", "space", as_seat=K2)
    w = T.take_task(w, "p2", tid, via="agent")                                            # the next holder takes it
    assert check(w) == []


def test_h1_a_principal_holds_an_agents_seats_and_nothing_else():
    w = seated(declared(), 1)
    refused(lambda: H.take(w, "p1", "edit", "/a"), "not_eligible")                       # a claim, by the principal
    refused(lambda: H.take(w, "p1", "reviewer", "space"), "not_eligible")                 # a role, by the principal
    w, c = H.take(w, "p1", "edit", "/a", as_seat=K1)                                      # by the agent's seat it attends
    assert w.bindings[c]["holder"] == K1 and check(w) == []


def test_h1_an_agents_seat_is_held_by_a_principal_and_never_by_a_seat():
    w = seated(declared(), 1)
    refused(lambda: H.take(w, "p1", "agent", "k9", as_seat=K1), "not_eligible")          # a seat taking an agent's seat
    w, r = H.take(w, "p1", "agent", "k9")                                                 # the principal registers it
    assert w.bindings[r]["holder"] == "p1" and check(w) == []


def test_h1_the_holding_code_asks_of_a_role_only_whether_its_seats_are_keys():
    import inspect
    src = inspect.getsource(H)
    for word in ("agent", "claim", "registration", "assistant", "reviewer"):
        assert word not in src.replace("An agent, a kind of claim and a role", "").replace("agent's", ""), word
    assert src.count('["scope"]') == 1 and '["scope"]' in inspect.getsource(H._holder_by_scope)


# ======================= H2: the message as a kind of fact, and joining =======================
def fleet(message_kind=True, n=6):
    w = World(message_kind=message_kind)
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    for i in range(1, n + 1):
        w, _ = H.take(w, "p%d" % i, "agent", "k%d" % i)
    return w, len(w.entries)


def facts(w):
    return len(w.messages) + len(w.tasks) + len(w.evidence) + len(w.sets)


def attended(w, principal, t):
    """The plane hands the task at its runtime's door (a door opened the first time), which takes it; the runtime's
    turn fetches it, shows it and is attended (§4.6, §8.4)."""
    reg = next(b for b, x in w.bindings.items() if x["live"] and x["holder"] == principal)
    if reg not in getattr(w, "doors", {}):
        w = S.door(w, principal, reg)
    w = S.reply(S.courier(w), reg, t, "taken")
    return attend_turn(w, principal, t)


def counts(message_kind):
    out = {}
    w, e0 = fleet(message_kind)
    w, t = T.send(w, "p1", K1, K2, "CI is green")
    w = attended(w, "p2", t)
    assert (w.tasks[t]["ending"], w.tasks[t]["by"]) == ("completed", "attention")
    out["a tell that is attended"] = (facts(w), len(w.entries) - e0, len(w.tasks))

    w, e0 = fleet(message_kind)
    w, t = T.send(w, "p1", K1, K2, "is it safe?")
    w = (lambda _w: S.answer(_w, "p2", t, as_seat=seat_of(_w, "p2", t)))(T.show(T.take_task(w, "p2", t), "p2", t))
    out["a question and its answer"] = (facts(w), len(w.entries) - e0, len(w.tasks))

    # one piece of work: a request, 28 remarks back and forth, and the answer
    w, e0 = fleet(message_kind)
    w, t = T.send(w, "p1", K1, K2, "look at the retry bug")
    w = T.show(T.take_task(w, "p2", t), "p2", t)
    for i in range(28):
        who, seat, other, to = (("p2", K2, "p1", K1), ("p1", K1, "p2", K2))[i % 2]
        w, ref = T.send(w, who, seat, to, "remark %d" % i, about=t)
        if ref in w.tasks:                                # the null: every remark is a task that must be shown and ended
            w = attended(w, other, ref)
    w = (lambda _w: S.answer(_w, "p2", t, as_seat=seat_of(_w, "p2", t)))(w)
    out["thirty turns on one piece of work"] = (facts(w), len(w.entries) - e0, len(w.tasks))

    w, e0 = fleet(message_kind)
    w, ts = T.send_each(w, "p1", K1, [("agent", "k%d" % i) for i in range(2, 7)], "to five")
    out["a send to five"] = (facts(w), len(w.entries) - e0, len(w.tasks))

    w, e0 = fleet(message_kind)
    w, p = T.post(w, "p1", K1, ["p2", "p3", "p4", "p5", "p6"], "to an audience")
    out["a post read by five"] = (facts(w), len(w.entries) - e0, len(w.tasks))
    assert check(w) == []
    return out


def test_h2_the_cost_of_a_message_kind_and_of_joining(capsys):
    on, off = counts(True), counts(False)
    with capsys.disabled():
        print("\n  H2                                   a message kind, with joining      no message kind")
        for k in on:
            print("    %-34s %3d facts %4d entries %3d tasks    %3d facts %4d entries %3d tasks" % ((k,) + on[k] + off[k]))
    for k in ("a tell that is attended", "a question and its answer", "a send to five", "a post read by five"):
        assert on[k][1] == off[k][1]                                                      # never one entry more
    assert on["a tell that is attended"][0] == off["a tell that is attended"][0] + 1      # one fact more for a plain send
    assert on["a send to five"][0] == off["a send to five"][0] + 1                        # one more, and not five
    assert on["thirty turns on one piece of work"][2] == 1 and off["thirty turns on one piece of work"][2] == 29
    assert on["thirty turns on one piece of work"][1] * 4 < off["thirty turns on one piece of work"][1]


@pytest.mark.parametrize("message_kind", [True, False])
def test_h2_one_record_for_what_is_owed(message_kind):
    """A send makes one record of what is owed, its task, and its message owes nothing (§4.1)."""
    w, _ = fleet(message_kind)
    w, t = T.send(w, "p1", K1, K2, "hello")
    sends = [e for e in w.entries if e["act"] == "send"]
    assert len(sends) == 1 and len(w.tasks) == 1                                          # one send, one task
    if message_kind:
        m = w.messages[w.tasks[t]["message"]]
        assert "content" not in w.tasks[t] and not {"custody", "deadline", "ending", "open"} & set(m)   # no message is a debt
    else:
        assert not w.messages and "content" in w.tasks[t]


def test_h2_a_joined_message_lays_the_debt_and_a_question_stops_the_clock():
    w, _ = fleet()
    w, t = T.send(w, "p1", K1, K2, "review this by tomorrow", deadline=48)
    w = T.show(T.take_task(w, "p2", t), "p2", t)
    w = H.tick(w, 2)
    w, q = T.send(w, "p2", K2, K1, "which repository?", about=t, reply_by=w.now + 10)    # a question back
    assert q in w.messages and len(w.tasks) == 1 and w.tasks[t]["custody"][0]["taken_on"]
    assert ("joined", q) in w.heads[K1] and w.tasks[t]["paused"]
    w = H.tick(w, 6)
    w, a = T.send(w, "p1", K1, K2, "the billing one", about=t)                           # the sender's reply ends the pause
    assert w.tasks[t]["paused"] is None and w.tasks[t]["deadline"] == 54                 # the six hours were the sender's
    w = attend_turn(w, "p2", t)                                                            # attention no longer completes it
    assert w.tasks[t]["open"] and check(w) == []


def test_h2_a_question_nobody_answers_stops_the_clock_only_until_its_own_deadline():
    w, _ = fleet()
    w, t = T.send(w, "p1", K1, K2, "do this", deadline=20)
    w = T.take_task(w, "p2", t)
    w, q = T.send(w, "p2", K2, K1, "with which budget?", about=t, reply_by=5)
    w = H.courier(H.tick(w, 30))
    assert w.tasks[t]["ending"] == "expired" and w.tasks[t]["closes"] == 1 and check(w) == []


def test_h2_what_was_said_about_open_work_reaches_a_successor():
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "desk", places=1)
    for p, k in (("p1", "k1"), ("p2", "k2"), ("p3", "k3")):
        w, _ = H.take(w, p, "agent", k)
    w, d = H.take(w, "p2", "desk", "D-1", as_seat=K2)
    w, t = T.send(w, "p1", K1, ("desk", "D-1"), "deploy at 14:00")
    w = T.take_on(T.take_task(w, "p2", t, via="agent"), "p2", t)                        # a holder's own act (§4.4)
    w = (lambda _w: S.release(_w, "p2", d, as_seat=hold_seat(_w, d)))(w)                                                             # the holder leaves
    w, m = T.send(w, "p1", K1, ("desk", "D-1"), "the window moved to 16:00", about=t)     # said while nobody holds it
    assert m in w.messages and len(w.tasks) == 1                                          # it joined, and waits at the seat
    w, _ = H.take(w, "p3", "desk", "D-1", as_seat=K3)
    w = R.brief(w, "p3", ("desk", "D-1"))
    assert ("joined", m) in w.seen[("desk", "D-1")] and check(w) == []


# ======================= H3: copies, and a line =======================
def team(n=5, **sw):
    w = World(**sw)
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "review", places=n)
    for i in range(1, n + 1):
        w, _ = H.take(w, "p%d" % i, "agent", "k%d" % i)
        w, _ = H.take(w, "p%d" % i, "review", "space", as_seat=("agent", "k%d" % i))    # a party holds the seat
    w, _ = H.take(w, "asker", "agent", "asker")
    return w


SEAT, ASKER = ("review", "space"), ("agent", "asker")


def endings_told(w):
    return [it[1] for it in w.heads.get(ASKER, []) if it[0] == "ending"]


def test_h3_a_send_to_a_seat_is_a_plain_send_taken_by_a_holders_own_act():
    w = team()
    w, t = T.send(w, "asker", ASKER, SEAT, "one of you, please")
    refused(lambda: T.take_task(w, "p2", t), "own_act_only")                              # never at a door
    w = T.take_task(w, "p2", t, via="agent")
    refused(lambda: T.take_task(w, "p1", t, via="agent"), "taken")
    assert w.tasks[t]["custody"][0]["taken_on"]                                           # that act lays the debt
    w = (lambda _w: S.answer(_w, "p2", t, as_seat=seat_of(_w, "p2", t)))(w)
    assert (w.tasks[t]["ending"], w.tasks[t]["by"]) == ("completed", "answer") and check(w) == []


def test_h3_the_gap_in_custody_is_not_debt_at_a_seat_with_several_holders():
    w = team(own_act_only=False)                                                          # the rule off, as an earlier design left it
    w, t = T.send(w, "asker", ASKER, SEAT, "one of you, please")
    w = attend_turn(T.show(T.take_task(w, "p2", t), "p2", t), "p2", t)                     # one holder's runtime takes it at its door
    assert (w.tasks[t]["ending"], w.tasks[t]["by"]) == ("completed", "attention")         # and it is over for the four who never saw it


def test_h3_two_reviews_from_a_team_of_five():
    w = team()
    w, ts = T.send(w, "asker", ASKER, SEAT, "two reviews, please", copies=2)
    assert len(ts) == 2 and len(w.messages) == 1                                          # one message, two copies
    w = T.take_task(w, "p1", ts[0], via="agent")
    refused(lambda: T.take_task(w, "p1", ts[1], via="agent"), "one_copy_each")            # one principal, one copy
    w = T.take_task(w, "p2", ts[1], via="agent")
    refused(lambda: T.take_task(w, "p3", ts[1], via="agent"), "taken")                    # two are asked, and no more
    w = T.release_task(w, "p2", ts[1])                                                    # one gives its copy back
    w = T.take_task(w, "p3", ts[1], via="agent")
    w = (lambda _w: S.answer(_w, "p3", ts[1], as_seat=seat_of(_w, "p3", ts[1])))((lambda _w: S.answer(_w, "p1", ts[0], as_seat=seat_of(_w, "p1", ts[0])))(w))
    assert sorted(endings_told(w)) == sorted(ts) and check(w) == []                       # no line: each ending is told


def test_h3_copies_and_a_line_the_first_fix_wins_and_the_rest_are_cancelled():
    w = team()
    w, s = T.send(w, "asker", ASKER, SEAT, "fix the flaky test", copies=3, line={"n": 1}, deadline=50)
    ts = w.sets[s]["copies"]
    for p, t in zip(("p1", "p2", "p3"), ts):
        w = T.take_on(T.take_task(w, p, t, via="agent"), p, t)
    w = T.complete(w, "p2", ts[1])                                                        # the first completion crosses the line
    assert w.sets[s]["ending"] == "completed" and w.sets[s]["closes"] == 1
    assert [w.tasks[t]["ending"] for t in ts] == ["canceled", "completed", "canceled"]
    w = T.complete(w, "p1", ts[0])                                                        # late: recorded, counts for nothing
    assert w.sets[s]["counted_at_close"] == {"p2": "report"}
    assert endings_told(w) == [s] and check(w) == []                                      # one ending is told: the set's


def test_h3_a_line_over_a_single_copy_and_more_copies_than_places_are_refused():
    w = team()
    refused(lambda: T.send(w, "asker", ASKER, SEAT, "x", copies=1, line={"n": 1}), "line_over_one_copy")
    refused(lambda: T.send(w, "asker", ASKER, K1, "y", copies=2), "more_copies_than_places")


def test_h3_a_send_to_each_of_three_with_a_line():
    w = team()
    w, s = T.send_each(w, "asker", ASKER, [K1, K2, K3], "quote, please", line={"n": 2}, deadline=50)
    ts = w.sets[s]["copies"]
    w = (lambda _w: S.answer(_w, "p1", ts[0], as_seat=seat_of(_w, "p1", ts[0])))(T.show(T.take_task(w, "p1", ts[0]), "p1", ts[0]))
    assert w.sets[s]["open"]
    w = (lambda _w: S.answer(_w, "p3", ts[2], as_seat=seat_of(_w, "p3", ts[2])))(T.show(T.take_task(w, "p3", ts[2]), "p3", ts[2]))
    assert w.sets[s]["ending"] == "completed" and w.tasks[ts[1]]["ending"] == "canceled" and check(w) == []


def test_h3_a_copy_that_detaches_reaches_an_ending_of_its_own():
    w = team()
    w, s = T.send(w, "asker", ASKER, SEAT, "try it", copies=2, line={"n": 1}, rest="detach", deadline=50)
    ts = w.sets[s]["copies"]
    w = T.take_on(T.take_task(w, "p1", ts[0], via="agent"), "p1", ts[0])
    w = T.take_on(T.take_task(w, "p2", ts[1], via="agent"), "p2", ts[1])
    w = T.complete(w, "p1", ts[0])
    assert not w.sets[s]["open"] and w.tasks[ts[1]]["open"]                               # the other copy runs on
    w = T.complete(w, "p2", ts[1])
    assert w.tasks[ts[1]]["ending"] == "completed" and check(w) == []


MEMBERS = (("agent", "k1"), ("agent", "k2"), ("agent", "k3"))
AS = {"p%d" % i: ("agent", "k%d" % i) for i in range(1, 6)}


def test_h3_an_ask_keeps_its_cheap_record():
    w = team()
    e0 = len(w.entries)
    w, s = T.ask(w, "asker", ASKER, SEAT, "your answer?", MEMBERS, {"n": "all"}, deadline=10)
    for p in ("p1", "p2", "p3"):
        w = (lambda _w: S.answer(_w, p, s, as_seat=AS[p]))(w)
    assert len(w.tasks) == 0 and len(w.entries) - e0 == 1 + 3 + 1 and check(w) == []      # the ask, three answers, the close


def test_h3_an_ask_the_first_answer_a_late_one_a_replaced_one_a_silent_member_and_a_stranger():
    w = team()
    w, s = T.ask(w, "asker", ASKER, SEAT, "first answer wins", MEMBERS, {"n": 1}, deadline=10)
    w = (lambda _w: S.answer(_w, "p2", s, as_seat=AS["p2"]))(w)
    assert not w.sets[s]["open"]
    w = (lambda _w: S.answer(_w, "p1", s, as_seat=AS["p1"]))(w)                                                              # late: recorded, counts for nothing
    assert w.sets[s]["late"] == ["p1"] and list(w.sets[s]["answers"]) == ["p2"]
    w, s2 = T.ask(w, "asker", ASKER, SEAT, "everyone", MEMBERS, {"n": "all"}, deadline=w.now + 10, default="stop")
    refused(lambda: (lambda _w: S.answer(_w, "p4", s2, as_seat=AS["p4"]))(w), "not_asked")
    w = (lambda _w: S.answer(_w, "p1", s2, as_seat=AS["p1"], kind="confirm"))((lambda _w: S.answer(_w, "p1", s2, as_seat=AS["p1"], kind="reject"))(w))                    # replaced before the close
    w = (lambda _w: S.answer(_w, "p2", s2, as_seat=AS["p2"], kind="confirm"))(w)
    w = H.courier(H.tick(w, 10))                                                          # p3 never answers
    assert (w.sets[s2]["ending"], w.sets[s2]["by"]) == ("expired", "stop")
    assert w.sets[s2]["answers"] == {"p1": "confirm", "p2": "confirm"} and check(w) == []


def test_h3_a_cancel_of_the_set_ends_every_copy():
    w = team()
    w, s = T.send(w, "asker", ASKER, SEAT, "fix it", copies=3, line={"n": 2}, deadline=50)
    ts = w.sets[s]["copies"]
    w = T.take_on(T.take_task(w, "p1", ts[0], via="agent"), "p1", ts[0])
    w = T.cancel(w, "asker", s)
    assert w.sets[s]["ending"] == "canceled" and all(w.tasks[t]["ending"] == "canceled" for t in ts) and check(w) == []


def test_h3_a_random_walk_keeps_every_property():
    def events(w):
        out = [("tick", lambda w: H.tick(w, 3)), ("courier", H.courier)]
        for p in ("p1", "p2", "p3"):
            for t in list(w.tasks):
                out += [("take %s %s" % (p, t), lambda w, p=p, t=t: T.take_task(w, p, t, via="agent")),
                        ("show %s %s" % (p, t), lambda w, p=p, t=t: T.show(w, p, t)),
                        ("turn %s %s" % (p, t), lambda w, p=p, t=t: attend_turn(w, p, t)),
                        ("answer %s %s" % (p, t), lambda w, p=p, t=t: (lambda _w: S.answer(_w, p, t, as_seat=seat_of(_w, p, t)))(w)),
                        ("release %s %s" % (p, t), lambda w, p=p, t=t: T.release_task(w, p, t)),
                        ("report %s %s" % (p, t), lambda w, p=p, t=t: T.complete(w, p, t)),
                        ("remark %s %s" % (p, t), lambda w, p=p, t=t: T.send(w, p, ("agent", "k" + p[1]), ASKER, "remark %d" % w.rev, about=t))]
            for s in list(w.sets):
                out.append(("answer %s %s" % (p, s), lambda w, p=p, s=s: (lambda _w: S.answer(_w, p, s, as_seat=AS[p]))(w)))
            out.append(("leave " + p, lambda w, p=p: (lambda _w: S.release(_w, p, [b["id"] for b in w.bindings.values() if b["live"] and b["principal"] == p and b["role"] == "review"][0], as_seat=hold_seat(_w, [b["id"] for b in w.bindings.values() if b["live"] and b["principal"] == p and b["role"] == "review"][0])))(w)))
            out.append(("join " + p, lambda w, p=p: H.take(w, p, "review", "space", as_seat=("agent", "k" + p[1]))))
        if len(w.tasks) < 5 and len(w.sets) < 3:
            n = w.rev
            out += [("send", lambda w: T.send(w, "asker", ASKER, SEAT, "plain %d" % n, deadline=w.now + 20)),
                    ("send 2", lambda w: T.send(w, "asker", ASKER, SEAT, "two %d" % n, copies=2, deadline=w.now + 20)),
                    ("send 3 line 1", lambda w: T.send(w, "asker", ASKER, SEAT, "hedge %d" % n, copies=3, line={"n": 1}, deadline=w.now + 20)),
                    ("ask", lambda w: T.ask(w, "asker", ASKER, SEAT, "ask %d" % n, MEMBERS, {"n": 2}, deadline=w.now + 20))]
        for ref in list(w.tasks) + list(w.sets):
            out.append(("cancel " + ref, lambda w, ref=ref: T.cancel(w, "asker", ref)))
        return out

    def safe(fn):
        def run(w):
            try:
                return fn(w)
            except (IndexError, KeyError):
                raise Refused("not_applicable")
        return run

    for seed in range(300):
        r = walk(team(), lambda w: [(label, safe(fn)) for label, fn in events(w)], check, steps=70, seed=seed)
        assert r["violations"] == [], r


# ======================= H1, three points on holding =======================
def test_h1_two_terminals_of_one_principal_settle():
    w = declared()
    w, a = H.take(w, "alice", "assistant", "alice")
    first = w.bindings[a]["gen"]
    w, _ = H.take(w, "alice", "assistant", "alice")                                       # a second terminal: it supersedes
    refused(lambda: H.take(w, "alice", "assistant", "alice", presenting=first), "superseded")   # the first may not take it back by itself
    assert check(w) == []


def test_h1_a_standby_role_lapses_with_its_holders_presence_and_not_for_want_of_work():
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any", lease=5)
    w = S.rule(w, "owner", "role", "oncall", by_presence=True, term=1000)
    w, reg = H.take(w, "p1", "agent", "k1")
    w, o = H.take(w, "p1", "oncall", "space", as_seat=K1)
    for _ in range(20):                                                                   # a quiet week: no work in the role
        w = H.courier(H.heartbeat(H.tick(w, 4), "p1", reg))
    assert w.bindings[o]["live"]
    w = H.courier(H.tick(w, 10))                                                          # the laptop shuts
    assert not w.bindings[reg]["live"] and w.bindings[o]["how"] == "lapsed" and check(w) == []


def test_h1_a_claim_confers_nothing_and_a_role_confers_what_it_carries():
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "charting", places=None)                                        # an advisory claim on a patient
    w = S.rule(w, "owner", "role", "care-team", places=3, carries_party=True)                      # a role that carries membership
    for p, k in (("p1", "k1"), ("p2", "k2")):
        w, _ = H.take(w, p, "agent", k)
    w, _ = H.take(w, "p1", "care-team", "patient:P", as_seat=K1)
    w, _ = H.take(w, "p2", "charting", "patient:P", as_seat=K2)                           # needs no power
    assert H.party_of(w, "patient:P") == {K1}                                             # the claim widened nobody's reading


# ---- §3.2: an agent's eligible, by default, is the principal that declared it and whom it or the owner offers ----
def test_an_agent_declared_with_no_eligible_admits_its_declarer_and_an_offered_principal_and_no_other():
    w = S.space()
    w, _ = S.take(w, "alice", "agent", "alice")                         # the first take declares the agent (§3.2)
    with pytest.raises(Refused) as r:
        S.take(w, "bob", "agent", "bob")
    assert r.value.code == "not_eligible"
    w = S.assign(w, "alice", "agent", "bob", "bob", as_seat=("agent", "alice"))   # its declarer's offer
    w, _ = S.take(w, "bob", "agent", "bob")
    assert check(w) == []


# ---- §3.2, §7: the principal that declared an agent, or the owner, assigns its seat; that is the offer ----
def test_an_agents_declarer_assigns_a_seat_of_its_pool_and_the_principal_may_then_take_it():
    w = S.space()
    w, _ = S.take(w, "alice", "agent", "pool")                          # the first take declares the agent (§3.2)
    w = S.rule(w, "alice", "role", "agent", places=2, as_seat=("agent", "pool"))
    with pytest.raises(Refused) as r:
        S.take(w, "bob", "agent", "pool")
    assert r.value.code == "not_eligible"
    w = S.assign(w, "alice", "agent", "carol", "carol", as_seat=("agent", "pool"))
    w, _ = S.take(w, "carol", "agent", "carol")                         # carol attends a seat, and has no power
    with pytest.raises(Refused) as r:
        S.assign(w, "carol", "agent", "pool", "bob", as_seat=("agent", "carol"))
    assert r.value.code == "no_power"
    w = S.assign(w, "alice", "agent", "pool", "bob", as_seat=("agent", "pool"))
    w, _ = S.take(w, "bob", "agent", "pool")
    assert check(w) == []
