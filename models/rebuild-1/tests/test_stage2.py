# SPDX-License-Identifier: Apache-2.0
"""Stage 2: saying and owing (§4, §8.4)."""
from kernel import Cfg, act, step
from kernel import scenarios as S
from kernel.fair import l1
from kernel.props import check
from kernel.tasks import position
from kernel.worlds import run

K1, K2 = S.K1, S.K2


def walk(s, *evs):
    for ev in evs:
        t = step(s, ev)
        assert check(s, ev, t) == [], (ev, check(s, ev, t))
        s = t
    return s


def told(c=None):
    s = S.two_desks(c or Cfg())
    s = walk(s, S.send("p1", K1, K2, "s1", by=30), ("courier",))
    return s, max(s.tasks)


def test_a_send_records_a_message_and_opens_one_task():
    s, tid = told()
    task = s.tasks[tid]
    assert s.facts[task.msg].kind == "message" and position(s, task) == "waiting"
    assert [e.act for e in s.entries[-2:]] == ["send", "hand"]      # handed before the call


def test_the_take_moves_custody_and_lays_no_duty():
    s, tid = told()
    s = walk(s, ("door", "p2", K2, "taken"))
    assert position(s, s.tasks[tid]) == "taken" and not s.tasks[tid].taken_on


def test_a_turn_that_showed_the_task_and_ended_has_attended_it():
    s, tid = told()
    s = walk(s, ("door", "p2", K2, "taken"), ("show", "p2"), ("endturn", "p2"))
    assert s.tasks[tid].ending[:2] == ("completed", ("by", "attention"))
    s = walk(s, ("pull", "p1", K1), ("show", "p1"), ("endturn", "p1"))
    assert (K1, ("ending", tid, "completed")) in s.g_shown and s.shown[K1] == 1


def test_a_report_takes_the_task_on_and_attention_no_longer_completes_it():
    s, tid = told()
    s = walk(s, ("door", "p2", K2, "taken"), ("show", "p2"), ("tact", "p2", tid, "report"),
             ("endturn", "p2"))
    assert position(s, s.tasks[tid]) == "working" and s.tasks[tid].ending is None
    s = walk(s, ("act", act("p2", "report", "fin", as_seat=K2, task=tid, final=True)))
    assert s.tasks[tid].ending[:2] == ("completed", ("by", "report"))


def test_an_answer_ends_the_task_and_travels_with_the_ending():
    s, tid = told()
    s = walk(s, ("door", "p2", K2, "taken"), ("show", "p2"), ("tact", "p2", tid, "answer"))
    assert s.tasks[tid].ending[:2] == ("completed", ("by", "answer"))
    assert s.served[K1][-1][:3] == ("ending", tid, "completed") and s.served[K1][-1][3]


def test_refuse_cancel_and_expiry_each_end_it_once():
    s, tid = told()
    r = walk(s, ("door", "p2", K2, "refused"))
    assert r.tasks[tid].ending[:2] == ("refused", ("reason", "declined"))
    c = walk(s, ("act", act("p1", "cancel", "c", as_seat=K1, task=tid)))
    assert c.tasks[tid].ending[0] == "canceled"
    assert step(c, ("act", act("p1", "cancel", "c2", as_seat=K1, task=tid))).last[:2] == ("refused", "closed")
    e = walk(s, ("outage", 31), ("courier",))
    assert e.tasks[tid].ending[0] == "expired" and e.entries[-1].due == 30


def test_any_act_by_the_holder_on_a_handed_task_lands_the_take_in_the_same_step():
    s, tid = told()
    s = walk(s, ("door", "p2", K2, "lost"))            # the reply was lost: outcome unknown
    assert position(s, s.tasks[tid]) == "waiting" and s.handed[(K2, "p2")] == (tid, "unknown")
    n = len(s.entries)
    s = walk(s, ("show", "p2"), ("endturn", "p2"))
    assert s.tasks[tid].ending[0] == "completed" and len(s.entries) == n + 2   # attend, close


def test_a_hand_is_repeated_only_if_the_card_says_it_is_safe():
    for safe, hands in ((False, 1), (True, 2)):
        s = S.world(Cfg(), desk=S.DESK)
        s = run(s, S.take("p1", "desk", "K1", door="d1"), S.take("p2", "desk", "K2", door="d2", safe=safe))
        s = walk(s, S.send("p1", K1, K2, "s1", by=30), ("courier",), ("door", "p2", K2, "none"),
                 ("courier",) if safe else ("tick", 0))
        assert s.handed[("n", max(s.tasks), "p2")] == hands


def test_when_the_binding_ends_the_task_returns_to_the_seat_and_the_next_holder_gets_a_brief():
    s, tid = told()
    s = walk(s, ("door", "p2", K2, "taken"), ("crash", "p2"), ("tick", 7), ("courier",))
    assert position(s, s.tasks[tid]) == "waiting"       # the custody ended with its source
    s = walk(s, S.take("p3", "desk", "K2", door="d3"))
    assert s.last[2][7][0] == (tid,)                    # the brief: what is open there
    s = walk(s, ("show", "p3"), ("endturn", "p3"))
    assert s.tasks[tid].ending[:2] == ("completed", ("by", "attention"))


def test_a_question_to_the_sender_takes_the_task_on_and_pauses_its_deadline():
    s, tid = told()
    s = walk(s, ("door", "p2", K2, "taken"), ("show", "p2"), ("tact", "p2", tid, "ask"),
             ("endturn", "p2"))
    q = max(s.tasks)
    assert s.tasks[tid].taken_on and s.tasks[tid].questions == (q,) and s.tasks[tid].paused_at == 0
    s = walk(s, ("outage", 19), ("courier",))           # the question's own deadline is 20
    assert s.tasks[tid].ending is None
    s = walk(s, ("tick", 1), ("courier",))
    assert s.tasks[q].ending[0] == "expired" and s.tasks[tid].deadline == 50
    assert s.tasks[tid].ending is None


def test_a_task_is_set_aside_after_it_was_handed_three_times_with_no_turn_that_finished():
    s, tid = told()
    for _ in range(3):
        s = walk(s, ("door", "p2", K2, "taken"), ("show", "p2"), ("tact", "p2", tid, "release"),
                 ("endturn", "p2"), ("courier",))
    assert s.tasks[tid].set_aside and s.entries[-1].act == "setaside"
    s = walk(s, ("outage", 31), ("courier",))
    assert s.tasks[tid].ending[0] == "expired"


def test_l1_under_a_fair_courier_and_fair_runtimes():
    s, tid = told()
    assert l1(s, {K1: "p1", K2: "p2"}) is None


def test_an_unanswered_hand_blocks_a_door_that_is_not_repeat_safe():
    """A21. §8.4 rules 2 and 4 read literally: one hand is outstanding for each door,
    and a hand is repeated only if the card says so. The second task waits behind the
    first until the first ends, and the first is never set aside."""
    from kernel.courier import due
    s = S.two_desks(Cfg())
    s = walk(s, S.send("p1", K1, K2, "s1", by=30), S.send("p1", K1, K2, "s2", by=30),
             ("courier",), ("door", "p2", K2, "none"))
    first, second = sorted(s.tasks)
    for _ in range(4):
        s = walk(s, ("beat", "p2", K2), ("tick", 5))
        assert not [r for r in due(s) if r[0] in ("hand", "setaside")]
    assert ("n", second, "p2") not in s.handed and s.tasks[second].ending is None
