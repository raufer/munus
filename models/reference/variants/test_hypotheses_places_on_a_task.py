# SPDX-License-Identifier: Apache-2.0
"""The three hypotheses of the specification's §12, as evidence and not as opinion."""
import pytest

from kernel import holds as H, rules as R, tasks as T
from kernel.explore import walk
from kernel.props import check
from kernel.world import Refused, World

K1, K2, K3 = ("agent", "k1"), ("agent", "k2"), ("agent", "k3")


def refused(fn, code):
    with pytest.raises(Refused) as r:
        fn()
    assert r.value.code == code, r.value.code


# ======================= H1: one declared hold =======================
def declared():
    w = World()
    H.declare(w, "assistant", "alice", eligible="registrant", lease=5)                    # an agent: a session at a key
    H.declare(w, "engine", "ops", match="prefix", eligible="registrant")                  # an agent whose engine attends every key
    H.declare(w, "edit", "owner", match="prefix", places=1, lease=5, term=20)             # an exclusive claim, with a term
    H.declare(w, "note", "owner", match="prefix", places=None)                            # an advisory claim
    H.declare(w, "gpu", "owner", capacity=20)                                             # a counted resource
    H.declare(w, "room", "owner", match="interval")                                       # a slot within a room
    H.declare(w, "reviewer", "owner", places=2, lease=5, keepalive=False)                 # a role with two places
    H.declare(w, "oncall", "owner", lease=None)                                           # a standby role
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
    w = declared()
    w, c1 = H.take(w, "p1", "edit", "/a")
    refused(lambda: H.take(w, "p2", "edit", "/a/b"), "full")
    w, c2 = H.take(w, "p2", "edit", "/c")
    w, n1 = H.take(w, "p1", "note", "/a")
    w, n2 = H.take(w, "p2", "note", "/a/b")                                               # advisory: both land
    assert ("crossing", n2) in w.heads["p1"] and ("crossing", n1) in w.heads["p2"]        # and both are told
    for _ in range(6):                                                                    # kept alive, and still ended by its term
        w = H.heartbeat(H.tick(w, 4), "p1", c1)
    w = H.courier(w)
    assert w.bindings[c1]["how"] == "expired" and check(w) == []


def test_h1_five_of_twenty_units():
    w = declared()
    w, _ = H.take(w, "p1", "gpu", "pool", units=15)
    w, _ = H.take(w, "p2", "gpu", "pool", units=5)
    refused(lambda: H.take(w, "p3", "gpu", "pool", units=1), "full")
    assert check(w) == []


def test_h1_a_slot_within_a_room():
    w = declared()
    w, _ = H.take(w, "p1", "room", ("A", 10, 12))
    w, _ = H.take(w, "p2", "room", ("B", 10, 12))                                         # another room, the same hour
    w, _ = H.take(w, "p3", "room", ("A", 12, 13))                                         # the same room, the next hour
    refused(lambda: H.take(w, "p3", "room", ("A", 11, 13)), "full")
    assert check(w) == []


def test_h1_two_places_a_third_taker_and_a_role_that_only_work_renews():
    w = declared()
    w, r1 = H.take(w, "p1", "reviewer", "space")
    w, r2 = H.take(w, "p2", "reviewer", "space")
    refused(lambda: H.take(w, "p3", "reviewer", "space"), "full")
    w = H.heartbeat(H.tick(w, 4), "p1", r1)                                               # a bare heartbeat does not renew a role
    w = H.courier(H.tick(w, 2))
    assert w.bindings[r1]["how"] == "lapsed"
    w, r3 = H.take(w, "p3", "reviewer", "space")
    assert check(w) == []


def test_h1_a_standby_role_does_not_lapse():
    w = declared()
    w, o = H.take(w, "p1", "oncall", "space")
    assert H.courier(H.tick(w, 10_000)).bindings[o]["live"]


def test_h1_a_removal_bites_at_its_entry_and_what_was_in_hand_returns_to_the_seat():
    w = declared()
    H.declare(w, "agent", "owner")
    for p, k in (("p1", "k1"), ("p2", "k2"), ("p3", "k3")):
        w, _ = H.take(w, p, "agent", k)
    w, r1 = H.take(w, "p1", "reviewer", "space")
    w, tid = T.send(w, "p3", K3, ("reviewer", "space"), "please review")                  # owed to the seat
    w = T.take_on(T.take_task(w, "p1", tid, via="agent"), "p1", tid)
    w = H.revoke(w, "owner", r1, "silent")
    assert not w.bindings[r1]["live"]
    refused(lambda: T.send(w, "p1", K1, K3, "as reviewer", capacity=r1), "capacity_ended")
    assert w.tasks[tid]["open"] and w.tasks[tid]["custody"][0]["outcome"] == "returned"   # back at the seat
    w, r2 = H.take(w, "p2", "reviewer", "space")
    w = T.take_task(w, "p2", tid, via="agent")                                            # the next holder takes it
    assert check(w) == []


def test_h1_the_holding_code_never_asks_what_a_seat_is_for():
    import inspect
    src = inspect.getsource(H)
    for word in ("agent", "claim", "registration", "assistant", "reviewer"):
        assert word not in src.replace("An agent, a kind of claim and a role", "").replace("agent's", ""), word


# ======================= H2: the message as a kind of fact =======================
def counts(message_kind):
    out = {}

    def fresh():
        w = World(message_kind=message_kind)
        H.declare(w, "agent", "owner")
        for i in range(1, 7):
            w, _ = H.take(w, "p%d" % i, "agent", "k%d" % i)
        return w, len(w.entries)

    def facts(w):
        return len(w.messages) + len(w.tasks) + len(w.evidence)

    w, e0 = fresh()
    w, t = T.send(w, "p1", K1, K2, "CI is green")
    w = T.end_turn(T.show(T.take_task(w, "p2", t), "p2", t), "p2", t)
    assert w.tasks[t]["ending"] == "completed" and w.tasks[t]["by"] == "attention"
    out["a tell that is attended"] = (facts(w), len(w.entries) - e0)

    w, e0 = fresh()
    w, t = T.send(w, "p1", K1, K2, "is it safe?")
    w = T.answer(T.show(T.take_task(w, "p2", t), "p2", t), "p2", t)
    out["a question and its answer"] = (facts(w), len(w.entries) - e0)

    w, e0 = fresh()
    for i in range(15):
        a = (("p1", K1, "p2", K2), ("p2", K2, "p1", K1))[i % 2]
        w, t = T.send(w, a[0], a[1], a[3], "turn %d" % i)
        w = T.answer(T.show(T.take_task(w, a[2], t), a[2], t), a[2], t)
    out["thirty turns between two"] = (facts(w), len(w.entries) - e0)

    w, e0 = fresh()
    w, ts = T.send_each(w, "p1", K1, [("agent", "k%d" % i) for i in range(2, 7)], "to five")
    out["a send to five"] = (facts(w), len(w.entries) - e0)

    w, e0 = fresh()
    w, p = T.post(w, "p1", K1, ["p2", "p3", "p4", "p5", "p6"], "to an audience")
    out["a post read by five"] = (facts(w), len(w.entries) - e0)
    assert check(w) == []
    return out


def test_h2_the_cost_of_a_message_kind(capsys):
    on, off = counts(True), counts(False)
    with capsys.disabled():
        print("\n  H2: facts and entries             message kind      no message kind")
        for k in on:
            print("    %-28s %2d facts %3d entries   %2d facts %3d entries" % (k, on[k][0], on[k][1], off[k][0], off[k][1]))
    for k in on:
        assert on[k][1] == off[k][1]                                                      # never one entry more
    assert on["a tell that is attended"][0] == off["a tell that is attended"][0] + 1      # one fact more for a plain send
    assert on["a send to five"][0] == off["a send to five"][0] + 1                        # and one, not five, for a send to five


@pytest.mark.parametrize("message_kind", [True, False])
def test_h2_one_record_for_what_is_owed(message_kind):
    w = World(message_kind=message_kind)
    H.declare(w, "agent", "owner")
    for i in (1, 2):
        w, _ = H.take(w, "p%d" % i, "agent", "k%d" % i)
    w, t = T.send(w, "p1", K1, K2, "hello")
    sends = [e for e in w.entries if e["act"][0] == "send"]
    assert len(sends) == 1 and len(w.tasks) == 1                                          # one send, one task
    if message_kind:
        assert "content" not in w.tasks[t] and "custody" not in w.messages[w.tasks[t]["message"]]   # no message is a debt
    else:
        assert not w.messages and "content" in w.tasks[t]


# ======================= H3: places and a closing line =======================
def team(n=3, **sw):
    w = World(**sw)
    H.declare(w, "agent", "owner")
    H.declare(w, "review", "owner", places=n)
    for i in range(1, n + 1):
        w, _ = H.take(w, "p%d" % i, "agent", "k%d" % i)
        w, _ = H.take(w, "p%d" % i, "review", "space")
    w, _ = H.take(w, "asker", "agent", "asker")
    return w


SEAT, ASKER = ("review", "space"), ("agent", "asker")


def test_h3_one_place_the_first_holder_to_take_it_has_it():
    w = team()
    w, t = T.send(w, "asker", ASKER, SEAT, "one of you, please")
    w = T.take_task(w, "p2", t)
    refused(lambda: T.take_task(w, "p1", t), "taken")
    w = T.end_turn(T.show(w, "p2", t), "p2", t)
    assert (w.tasks[t]["ending"], w.tasks[t]["by"]) == ("completed", "attention") and check(w) == []


def test_h3_two_of_the_team_and_no_more():
    w = team()
    w, t = T.send(w, "asker", ASKER, SEAT, "two reviews", takers=2)
    w = T.take_task(T.take_task(w, "p1", t, via="agent"), "p2", t, via="agent")
    refused(lambda: T.take_task(w, "p3", t), "taken")                                     # an ask for two reviews invites two
    w = T.release_task(w, "p2", t)                                                        # one gives its place back
    w = T.take_task(w, "p3", t, via="agent")                                              # and the third may take it
    w = T.answer(T.answer(w, "p1", t), "p3", t)
    assert (w.tasks[t]["ending"], w.tasks[t]["by"]) == ("completed", "answer") and check(w) == []


def ask(w, n, deadline=10, members=("p1", "p2", "p3")):
    return T.send(w, "asker", ASKER, SEAT, "your answer?", takers=len(members), expected=list(members),
                  line={"kind": "answers", "n": n}, deadline=deadline, default="stop")


def test_h3_all_may_answer_and_the_first_answer_closes():
    w = team()
    w, t = ask(w, 1)
    w = T.answer(w, "p2", t)
    assert not w.tasks[t]["open"] and w.tasks[t]["closes"] == 1
    w = T.answer(w, "p1", t)                                                              # late: recorded, counts for nothing
    assert w.tasks[t]["late"] == ["p1"] and list(w.tasks[t]["answers"]) == ["p2"] and check(w) == []


def test_h3_all_answers_a_replaced_answer_a_silent_member_and_the_default():
    w = team()
    w, t = ask(w, "all")
    w = T.answer(T.answer(w, "p1", t, "reject"), "p1", t, "confirm")                      # replaced before the close
    w = T.answer(w, "p2", t, "confirm")
    assert w.tasks[t]["open"] and w.tasks[t]["answers"] == {"p1": "confirm", "p2": "confirm"}
    w = H.courier(H.tick(w, 10))                                                          # p3 never answers
    assert (w.tasks[t]["ending"], w.tasks[t]["by"]) == ("expired", "stop") and check(w) == []


def test_h3_five_members_two_answers_and_a_stranger():
    w = team(5)
    w, t = ask(w, 2, members=("p1", "p2", "p3", "p4", "p5"))
    refused(lambda: T.answer(w, "asker", t), "not_asked")
    w = T.answer(T.answer(w, "p4", t), "p1", t)
    assert (w.tasks[t]["ending"], w.tasks[t]["by"]) == ("completed", "answers") and check(w) == []


def test_h3_a_cancel_in_the_middle_ends_every_place():
    w = team()
    w, t = ask(w, "all")
    w = T.take_on(T.take_task(w, "p1", t, via="agent"), "p1", t)                          # one member is working on it
    w = T.answer(w, "p2", t)
    w = T.cancel(w, "asker", t)
    assert w.tasks[t]["ending"] == "canceled" and all(c["outcome"] for c in w.tasks[t]["custody"]) and check(w) == []


def test_h3_a_random_walk_keeps_every_property():
    def events(w):
        out = [("tick", lambda w: H.tick(w, 3)), ("courier", H.courier)]
        for p in ("p1", "p2", "p3"):
            for t in list(w.tasks):
                out += [("take %s %s" % (p, t), lambda w, p=p, t=t: T.take_task(w, p, t, via="agent")),
                        ("show %s %s" % (p, t), lambda w, p=p, t=t: T.show(w, p, t)),
                        ("turn %s %s" % (p, t), lambda w, p=p, t=t: T.end_turn(w, p, t)),
                        ("answer %s %s" % (p, t), lambda w, p=p, t=t: T.answer(w, p, t)),
                        ("release %s %s" % (p, t), lambda w, p=p, t=t: T.release_task(w, p, t)),
                        ("on %s %s" % (p, t), lambda w, p=p, t=t: T.take_on(w, p, t))]
            out.append(("leave " + p, lambda w, p=p: H.release(w, p, [b["id"] for b in w.bindings.values() if b["live"] and b["principal"] == p and b["role"] == "review"][0])))
            out.append(("join " + p, lambda w, p=p: H.take(w, p, "review", "space")))
        if len(w.tasks) < 3:
            out += [("send 1", lambda w: T.send(w, "asker", ASKER, SEAT, "plain %d" % len(w.tasks), deadline=w.now + 20)),
                    ("send 2", lambda w: T.send(w, "asker", ASKER, SEAT, "two %d" % len(w.tasks), takers=2, deadline=w.now + 20)),
                    ("ask", lambda w: ask(w, 2, deadline=w.now + 20))]
        for t in list(w.tasks):
            out.append(("cancel " + t, lambda w, t=t: T.cancel(w, "asker", t)))
        return out

    def safe(fn):
        def run(w):
            try:
                return fn(w)
            except (IndexError, KeyError):
                raise Refused("not_applicable")
        return run

    for seed in range(300):
        r = walk(team(), lambda w: [(label, safe(fn)) for label, fn in events(w)], check, steps=60, seed=seed)
        assert r["violations"] == [], r
