# SPDX-License-Identifier: Apache-2.0
"""Teeth, stage 2: P2, P4, P11, P12, the cap, L1."""
from kernel import Cfg, act, scenarios as S, step
from kernel.props import check
from kernel.worlds import run

from helpers import caught

K1, K2 = S.K1, S.K2


def mut(*names, **kw):
    return Cfg(mutate=frozenset(names), **kw)


def first_bad(s, *evs):
    for ev in evs:
        t = step(s, ev)
        bad = [n for n, _ in check(s, ev, t)]
        if bad:
            return bad
        s = t
    return []


def handed(c):
    s = S.two_desks(c)
    return run(s, S.send("p1", K1, K2, "s1", by=30), ("courier",), ("door", "p2", K2, "taken"),
               ("show", "p2"))


def test_p2_a_task_dropped_when_it_is_given_back():
    s = handed(mut("lose_task"))
    assert first_bad(s, ("tact", "p2", max(s.tasks), "release")) == ["P2"]


def test_p4_a_closed_task_that_is_ended_again():
    s = handed(mut("end_twice"))
    tid = max(s.tasks)
    bad = first_bad(s, ("act", act("p1", "cancel", "c1", as_seat=K1, task=tid)),
                    ("act", act("p1", "cancel", "c2", as_seat=K1, task=tid)))
    assert "P4" in bad


def test_p11_a_take_that_lays_a_duty():
    s = S.two_desks(mut("take_is_debt"))
    assert first_bad(s, S.send("p1", K1, K2, "s1"), ("courier",), ("door", "p2", K2, "taken")) == ["P11"]


def test_p12_a_send_that_opens_two_tasks_and_a_post_that_is_a_debt():
    assert first_bad(S.two_desks(mut("send_two_tasks")), S.send("p1", K1, K2, "s1")) == ["P12"]
    post = ("act", act("p1", "post", "po", as_seat=K1, audience=(K2,)))
    assert first_bad(S.two_desks(mut("message_debt")), post) == ["P12"]


def test_the_cap_and_l1_are_caught_by_their_switches():
    caught(S.c1_cap(False), "CAP")
    caught(S.c6(False), "L")
